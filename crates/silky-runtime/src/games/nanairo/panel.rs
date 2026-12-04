//! The window settings of なないろリンカネーション's window menu.
//!
//! The program opens a dialog of its own here, with a page for the full
//! screen mode (how full screen is made, its resolution and scaling) and
//! a page for the window size (a slider from MIN to MAX and the current
//! size). Here a small panel drawn over the game takes its place: the
//! display mode (windowed or full screen) and the window size, with the
//! dialog's buttons to keep the change, leave it, or go back to the
//! default size. Its words are the program's: the dialog's caption and
//! button texts, the slider's ends and the size label from the window
//! size page, and the menu's names of the two display modes. The game
//! goes on behind it.

use super::menu::{command, Display, Request};
use super::program::Program;
use crate::render::Canvas;
use crate::session::Session;
use crate::text::TextRenderer;

/// The program's dialogs and controls whose texts the panel shows.
const DIALOG: u16 = 111;
const SIZE_PAGE: u16 = 114;
const OK: u16 = 1;
const CANCEL: u16 = 2;
const DEFAULT: u16 = 1011;
const MIN: u16 = 1016;
const MAX: u16 = 1017;
/// The size label has no control id of its own: it is the second
/// unnumbered text of the window size page.
const UNNUMBERED: u16 = 0xffff;

/// The smallest window and the step between sizes (16:9).
const SMALLEST: (u32, u32) = (640, 360);
const STEP: (u32, u32) = (64, 36);
/// The window's own size.
pub const DEFAULT_SIZE: (u32, u32) = (1280, 720);

/// The panel's place and its parts on the screen.
const PANEL: (i32, i32, u32, u32) = (340, 190, 600, 330);
const MODE_ROWS: [i32; 2] = [262, 294];
const ROW_LEFT: i32 = 372;
const TRACK: (i32, i32, i32) = (380, 900, 378);
const BUTTONS: [(Part, i32, u32); 3] = [
    (Part::Default, 360, 140),
    (Part::Ok, 680, 120),
    (Part::Cancel, 810, 120),
];
const BUTTON_Y: i32 = 468;
const BUTTON_H: u32 = 32;

/// A part of the panel the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Mode(Display),
    Track,
    Ok,
    Cancel,
    Default,
}

/// The open panel: the choices as they stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub mode: Display,
    /// The window sizes the slider steps through, and the one chosen.
    pub sizes: Vec<(u32, u32)>,
    pub step: usize,
    /// What the panel opened with.
    opened: (Display, usize),
    dragging: bool,
    hover: Option<Part>,
    pressed: Option<Part>,
}

/// The 16:9 window sizes from the smallest to the largest the screen
/// takes.
pub fn sizes(largest: (u32, u32)) -> Vec<(u32, u32)> {
    let largest = if largest.0 == 0 || largest.1 == 0 {
        (1920, 1080)
    } else {
        largest
    };
    let mut out = Vec::new();
    let mut s = SMALLEST;
    while s.0 <= largest.0.max(SMALLEST.0) && s.1 <= largest.1.max(SMALLEST.1) {
        out.push(s);
        s = (s.0 + STEP.0, s.1 + STEP.1);
    }
    out
}

/// The step nearest to a size.
fn nearest(sizes: &[(u32, u32)], size: (u32, u32)) -> usize {
    (0..sizes.len())
        .min_by_key(|&i| sizes[i].0.abs_diff(size.0))
        .unwrap_or(0)
}

impl Panel {
    pub fn new(mode: Display, size: (u32, u32), largest: (u32, u32)) -> Self {
        let sizes = sizes(largest);
        let size = if size.0 == 0 { DEFAULT_SIZE } else { size };
        let step = nearest(&sizes, size);
        let mode = if mode == Display::FullScreen {
            mode
        } else {
            Display::Windowed
        };
        Self {
            mode,
            sizes,
            step,
            opened: (mode, step),
            dragging: false,
            hover: None,
            pressed: None,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.sizes[self.step]
    }

    /// The part under a point.
    pub fn part_at(&self, x: i32, y: i32) -> Option<Part> {
        let inside = |l: i32, t: i32, w: u32, h: u32| {
            x >= l && x < l + w as i32 && y >= t && y < t + h as i32
        };
        for (i, &row) in MODE_ROWS.iter().enumerate() {
            if inside(ROW_LEFT - 4, row - 4, 400, 26) {
                return Some(Part::Mode(if i == 0 {
                    Display::Windowed
                } else {
                    Display::FullScreen
                }));
            }
        }
        let (l, r, ty) = TRACK;
        if inside(l - 10, ty - 14, (r - l + 20) as u32, 30) {
            return Some(Part::Track);
        }
        BUTTONS
            .iter()
            .find(|&&(_, bx, w)| inside(bx, BUTTON_Y, w, BUTTON_H))
            .map(|&(p, _, _)| p)
    }

    /// The slider's step at a point across the track.
    fn step_at(&self, x: i32) -> usize {
        let (l, r, _) = TRACK;
        let n = self.sizes.len().saturating_sub(1).max(1) as i32;
        let t = (x.clamp(l, r) - l) * n * 2 / (r - l);
        ((t + 1) / 2).clamp(0, n) as usize
    }

    fn knob_x(&self) -> i32 {
        let (l, r, _) = TRACK;
        let n = self.sizes.len().saturating_sub(1).max(1) as i32;
        l + (r - l) * self.step as i32 / n
    }

    /// The primary button went down on the panel.
    pub fn down(&mut self, x: i32, y: i32) {
        match self.part_at(x, y) {
            Some(Part::Mode(m)) => self.mode = m,
            Some(Part::Track) => {
                self.dragging = true;
                self.step = self.step_at(x);
            }
            p => self.pressed = p,
        }
    }

    pub fn moved(&mut self, x: i32, y: i32) {
        if self.dragging {
            self.step = self.step_at(x);
        }
        self.hover = self.part_at(x, y);
    }

    /// The primary button came up: the button it went down on, if it is
    /// still under the pointer.
    pub fn up(&mut self, x: i32, y: i32) -> Option<Part> {
        self.dragging = false;
        let pressed = self.pressed.take()?;
        (self.part_at(x, y) == Some(pressed)).then_some(pressed)
    }

    /// Back to the window's own size, windowed.
    fn reset(&mut self) {
        self.mode = Display::Windowed;
        self.step = nearest(&self.sizes, DEFAULT_SIZE);
    }

    /// What keeping the choices asks of the player.
    pub fn requests(&self) -> Vec<Request> {
        let mut out = Vec::new();
        if self.step != self.opened.1
            || (self.mode == Display::Windowed && self.opened.0 != self.mode)
        {
            let (w, h) = self.size();
            out.push(Request::WindowSize(w, h));
        }
        if self.mode != self.opened.0 {
            out.push(Request::Display(self.mode));
        }
        out
    }

    /// Draws the panel. Its words are a dialog's, set at the font's own
    /// advances: the cells of the message window would put every Latin
    /// letter half a cell apart, and a narrow letter after a wide one (the
    /// slider's end label) would land on it.
    pub fn draw(
        &self,
        canvas: &mut Canvas,
        program: Option<&Program>,
        text: Option<&TextRenderer>,
    ) {
        match text {
            Some(tr) => tr.with_own_advance(|tr| self.draw_with(canvas, program, Some(tr))),
            None => self.draw_with(canvas, program, None),
        }
    }

    fn draw_with(
        &self,
        canvas: &mut Canvas,
        program: Option<&Program>,
        text: Option<&TextRenderer>,
    ) {
        const BACK: [u8; 4] = [18, 32, 60, 236];
        const EDGE: [u8; 4] = [150, 180, 220, 255];
        const BOX: [u8; 4] = [40, 70, 120, 255];
        const LIT: [u8; 4] = [70, 110, 170, 255];
        const MARK: [u8; 4] = [235, 240, 250, 255];
        let (px, py, pw, ph) = PANEL;
        canvas.fill(0, 0, canvas.width, canvas.height, [0, 0, 0, 96]);
        canvas.fill(px - 1, py - 1, pw + 2, ph + 2, EDGE);
        canvas.fill(px, py, pw, ph, BACK);
        let label = |s: Option<&str>| s.unwrap_or("").to_string();
        let write = |canvas: &mut Canvas, s: &str, x: i32, base: i32, size: f32| {
            if let Some(tr) = text {
                tr.draw_line(canvas, s, x as f32, base as f32, size, [255; 4]);
            }
        };
        // Caption.
        let caption = label(program.and_then(|p| p.dialog_caption(DIALOG)));
        write(canvas, &caption, px + 20, py + 34, 20.0);
        canvas.fill(px + 16, py + 46, pw - 32, 1, EDGE);
        // The two display modes, by their menu names.
        for (i, &row) in MODE_ROWS.iter().enumerate() {
            let (mode, cmd) = if i == 0 {
                (Display::Windowed, command::WINDOWED)
            } else {
                (Display::FullScreen, command::FULL_SCREEN)
            };
            let lit = self.hover == Some(Part::Mode(mode));
            canvas.fill(ROW_LEFT, row, 16, 16, EDGE);
            canvas.fill(ROW_LEFT + 1, row + 1, 14, 14, if lit { LIT } else { BOX });
            if self.mode == mode {
                canvas.fill(ROW_LEFT + 4, row + 4, 8, 8, MARK);
            }
            write(
                canvas,
                &label(program.and_then(|p| p.label(cmd))),
                ROW_LEFT + 26,
                row + 15,
                18.0,
            );
        }
        // The size slider, its ends and the size.
        let (l, r, ty) = TRACK;
        let texts = |id: u16| program.and_then(|p| p.dialog_text(SIZE_PAGE, id));
        write(canvas, &label(texts(MIN)), l - 8, ty - 18, 16.0);
        let max = label(texts(MAX));
        let max_w = text.map_or(0.0, |t| t.width(&max, 16.0)) as i32;
        write(canvas, &max, r + 8 - max_w, ty - 18, 16.0);
        canvas.fill(l, ty - 2, (r - l) as u32, 4, BOX);
        let k = self.knob_x();
        let lit = self.dragging || self.hover == Some(Part::Track);
        canvas.fill(k - 6, ty - 11, 12, 22, EDGE);
        canvas.fill(k - 5, ty - 10, 10, 20, if lit { LIT } else { MARK });
        let size_label = program
            .and_then(|p| {
                p.dialog_texts_of(SIZE_PAGE)
                    .filter(|t| t.0 == UNNUMBERED)
                    .nth(1)
            })
            .map_or(String::new(), |t| t.1.to_string());
        let (w, h) = self.size();
        write(
            canvas,
            &format!("{size_label} {w} x {h}"),
            l - 8,
            ty + 46,
            18.0,
        );
        // The buttons.
        for &(part, bx, bw) in &BUTTONS {
            let lit = self.hover == Some(part);
            canvas.fill(bx, BUTTON_Y, bw, BUTTON_H, EDGE);
            canvas.fill(
                bx + 1,
                BUTTON_Y + 1,
                bw - 2,
                BUTTON_H - 2,
                if lit { LIT } else { BOX },
            );
            let id = match part {
                Part::Ok => OK,
                Part::Cancel => CANCEL,
                _ => DEFAULT,
            };
            let s = label(program.and_then(|p| p.dialog_text(DIALOG, id)));
            let sw = text.map_or(0.0, |t| t.width(&s, 18.0)) as i32;
            write(canvas, &s, bx + (bw as i32 - sw) / 2, BUTTON_Y + 23, 18.0);
        }
    }
}

impl Session {
    /// Opens the window settings.
    pub(crate) fn nanairo_open_panel(&mut self) {
        let m = &self.ui.nanairo.menu;
        let panel = Panel::new(m.display, m.window_size, m.largest);
        self.ui.nanairo.panel = Some(panel);
        self.ui.hover = None;
        self.frame = None;
    }

    pub(crate) fn nanairo_panel_down(&mut self, x: i32, y: i32) {
        if let Some(p) = &mut self.ui.nanairo.panel {
            p.down(x, y);
            self.frame = None;
        }
    }

    pub(crate) fn nanairo_panel_move(&mut self, x: i32, y: i32) {
        if let Some(p) = &mut self.ui.nanairo.panel {
            let before = p.clone();
            p.moved(x, y);
            if *p != before {
                self.frame = None;
            }
        }
    }

    pub(crate) fn nanairo_panel_up(&mut self, x: i32, y: i32) {
        let Some(p) = &mut self.ui.nanairo.panel else {
            return;
        };
        self.frame = None;
        match p.up(x, y) {
            Some(Part::Ok) => {
                let requests = p.requests();
                self.ui.nanairo.menu.display = p.mode;
                self.ui.nanairo.panel = None;
                for r in requests {
                    self.nanairo_push_request(r);
                }
            }
            Some(Part::Cancel) => self.ui.nanairo.panel = None,
            Some(Part::Default) => p.reset(),
            _ => {}
        }
    }

    /// Escape or a right click closes the panel as its cancel button does.
    /// Returns whether it was open.
    pub(crate) fn nanairo_close_panel(&mut self) -> bool {
        let open = self.ui.nanairo.panel.take().is_some();
        if open {
            self.frame = None;
        }
        open
    }

    /// Draws the panel over the frame, if it is open.
    pub(crate) fn nanairo_draw_panel(&self, frame: &mut Canvas) {
        if let Some(p) = &self.ui.nanairo.panel {
            p.draw(frame, self.nanairo_program(), self.renderer.text());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_step_through_16_9() {
        let s = sizes((1920, 1080));
        assert_eq!(s.first(), Some(&(640, 360)));
        assert_eq!(s.last(), Some(&(1920, 1080)));
        assert!(s.contains(&(1280, 720)));
        assert!(s.iter().all(|&(w, h)| w * 9 == h * 16));
        // A small screen still has the smallest size.
        assert_eq!(sizes((500, 300)), vec![(640, 360)]);
    }

    #[test]
    fn slider_ok_and_cancel() {
        let mut p = Panel::new(Display::Windowed, (1280, 720), (1920, 1080));
        assert_eq!(p.size(), (1280, 720));
        assert!(p.requests().is_empty());
        // Drag the knob to the right end.
        let (_, r, ty) = TRACK;
        p.down(r - 1, ty);
        p.moved(r + 50, ty);
        p.up(r + 50, ty);
        assert_eq!(p.size(), (1920, 1080));
        assert_eq!(p.requests(), vec![Request::WindowSize(1920, 1080)]);
        // Full screen.
        p.down(ROW_LEFT + 30, MODE_ROWS[1] + 5);
        assert_eq!(p.mode, Display::FullScreen);
        assert!(p
            .requests()
            .contains(&Request::Display(Display::FullScreen)));
        // The default button goes back to the window's own size.
        let (_, bx, _) = BUTTONS[0];
        p.down(bx + 5, BUTTON_Y + 5);
        assert_eq!(p.up(bx + 5, BUTTON_Y + 5), Some(Part::Default));
        p.reset();
        assert_eq!((p.mode, p.size()), (Display::Windowed, (1280, 720)));
        // A press that leaves the button does nothing.
        let (_, ox, _) = BUTTONS[1];
        p.down(ox + 5, BUTTON_Y + 5);
        assert_eq!(p.up(10, 10), None);
    }

    /// The panel's words keep the font's own advances while the renderer
    /// sets the message window's text in cells, so a narrow letter after
    /// a wide one (the I of the slider's end label) is not drawn over it.
    #[test]
    fn labels_ignore_the_message_cells() {
        use crate::assets::Language;
        use crate::render::TextLayout;
        use silky_format::game::Title;
        let Ok(font) = std::fs::read("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc") else {
            return;
        };
        let program = Program {
            dialog_texts: vec![
                (SIZE_PAGE, MIN, "WIDE".into()),
                (SIZE_PAGE, MAX, "MILL".into()),
                (DIALOG, OK, "Wil".into()),
            ],
            ..Program::default()
        };
        let p = Panel::new(Display::Windowed, DEFAULT_SIZE, (1920, 1080));
        let draw = |tr: &TextRenderer| {
            let mut c = Canvas::new(1280, 720);
            p.draw(&mut c, Some(&program), Some(tr));
            c.rgba
        };
        let plain = TextRenderer::new(std::slice::from_ref(&font)).unwrap();
        let mut cells = TextRenderer::new(&[font]).unwrap();
        let layout = TextLayout::for_title(Title::Nanairo, Language::SimplifiedChinese);
        assert!(layout.cells);
        cells.set_wide_advance(Some(layout.wide_advance));
        cells.set_half_cells(true);
        // The cells do space these words otherwise.
        assert_ne!(plain.width("WIDE", 16.0), cells.width("WIDE", 16.0));
        assert!(draw(&plain) == draw(&cells));
        // And the renderer keeps its cells after the panel.
        assert_eq!(
            cells.width("WIDE", 16.0),
            4.0 * 16.0 * layout.wide_advance / 2.0
        );
    }
}

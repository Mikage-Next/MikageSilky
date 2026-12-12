//! The search select screen of バタフライシーカー (`Game.20`): a question
//! in a black bar, up to six options the script registered itself, and
//! the buttons 確定 (OK), 解決 and skip. The player picks as many options
//! as the answer key holds; the answer goes back to the script as 1 (right),
//! 0 (wrong) or 2 (skip). See `docs/games/butterflyseeker.md`.

use silky_format::area::Area;

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::text::TextRenderer;

/// Sheet with the bubbles, the buttons and the question bar.
pub const SHEET: &str = "reasona_p.akb";
/// Effect channel of the screen's sounds.
pub const SOUND_CHANNEL: i32 = 4;
/// Sound of a right answer, of 解決 and of skip.
pub const SOUND_RIGHT: &str = "ses_007.wav";
/// Sound of a wrong answer.
pub const SOUND_WRONG: &str = "ses_008.wav";

/// Hit area ids: rows are 0.., the buttons these.
pub const OK_AREA: i32 = 0x200;
pub const SOLVE_AREA: i32 = 0x300;
pub const SKIP_AREA: i32 = 0x400;

/// Options and answer key slots: the key is in bytes 0 to 5.
const SLOTS: usize = 6;
/// Largest option count the evaluation walks (the bytes 10+i and 20+i
/// must not run into each other).
const MAX_COUNT: usize = 10;
/// The player's picks that were right are written to bytes 10+i, the ones
/// that were wrong to bytes 20+i.
const RIGHT_AT: usize = 10;
const WRONG_AT: usize = 20;

const OK_RECT: (i32, i32, u32, u32) = (1110, 647, 150, 62);
const OK_SRC: (u32, u32) = (558, 624);
const SOLVE_RECT: (i32, i32, u32, u32) = (942, 679, 72, 30);
const SOLVE_SRC: (u32, u32) = (708, 624);
const SKIP_RECT: (i32, i32, u32, u32) = (1026, 679, 72, 30);
const SKIP_SRC: (u32, u32) = (780, 624);
/// The question bar: source (400 wide, 48 high), caps of 24 pixels.
const BAR_SRC: (u32, u32, u32, u32) = (1113, 567, 400, 48);
const BAR_CAP: u32 = 24;
const QUESTION_SIZE: f32 = 32.0;
const OPTION_SIZE: f32 = 18.0;

/// Bubble sheet columns by size class: (source x, width). The three
/// looks (normal, hover, selected) lie below each other.
const BUBBLES: [(u32, u32); 3] = [(0, 540), (550, 560), (1130, 490)];
/// Rows between the looks in the sheet, and the height taken for a look
/// (the first column's is higher; the button art lies below the others);
/// approximate.
const BUBBLE_STEP: u32 = 215;
const BUBBLE_HEIGHT: [u32; 3] = [215, 190, 190];
/// Provisional layout, not measured: two columns of three bubbles.
const COLUMN_X: [i32; 2] = [60, 690];
const ROW_Y: i32 = 110;
const ROW_STEP: i32 = 180;
/// Where the text sits in a bubble cell, and how wide it may run.
const TEXT_TOP: i32 = 70;
const TEXT_WIDTH: f32 = 380.0;

/// One option the script registered.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SearchOption {
    /// The number pushed before the `option` opcode; selections are kept
    /// by it.
    pub number: i32,
    pub label: String,
}

/// What a press that ends the screen leaves behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finish {
    /// 1 right, 0 wrong, 2 skip.
    pub result: i32,
    pub sound: &'static str,
    /// Byte variables to write: (index, value).
    pub writes: Vec<(usize, u8)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SearchSelect {
    pub question: String,
    pub options: Vec<SearchOption>,
    /// Answer key, bytes 0 to 5: 1 marks a right pick.
    pub key: [u8; SLOTS],
    /// How many picks the key holds.
    pub required: usize,
    /// Option numbers picked.
    pub selected: Vec<i32>,
    /// Option count the evaluation walks.
    pub count: usize,
    /// Whether skip works. The flag byte that gates it is not known, so
    /// the screen never sets it (not checked in the original).
    pub skip_enabled: bool,
    pub shown: bool,
    /// Area under the pointer: a row index or a button id.
    #[serde(skip)]
    pub hover: Option<i32>,
}

impl SearchSelect {
    /// Opens the screen. `bytes` reads byte variables; `g2` and `g3` are
    /// the globals of the count protocol: with `g2 == 0` the count of
    /// options is kept in G[3] (the second value returned), else G[3] is
    /// the count the first call stored.
    pub fn open(
        question: &str,
        options: Vec<SearchOption>,
        bytes: impl Fn(usize) -> u8,
        g2: i32,
        g3: i32,
    ) -> (Self, Option<i32>) {
        let (count, store) = if g2 == 0 {
            (options.len(), Some(options.len() as i32))
        } else {
            (g3.max(0) as usize, None)
        };
        let mut key = [0u8; SLOTS];
        for (i, k) in key.iter_mut().enumerate() {
            *k = bytes(i);
        }
        let required = key.iter().filter(|&&k| k == 1).count();
        // Picks the script keeps from the last try.
        let selected = options
            .iter()
            .map(|o| o.number)
            .filter(|&n| (0..SLOTS as i32).contains(&n) && bytes(RIGHT_AT + n as usize) == 1)
            .collect();
        let s = Self {
            question: question.to_string(),
            options,
            key,
            required,
            selected,
            count: count.min(MAX_COUNT),
            skip_enabled: false,
            shown: true,
            hover: None,
        };
        (s, store)
    }

    pub fn is_selected(&self, number: i32) -> bool {
        self.selected.contains(&number)
    }

    /// OK works when exactly as many options are picked as the key holds.
    pub fn ok_enabled(&self) -> bool {
        self.selected.len() == self.required
    }

    /// Picks or drops an option; a pick past the key's count is ignored.
    pub fn toggle(&mut self, number: i32) {
        if let Some(at) = self.selected.iter().position(|&n| n == number) {
            self.selected.remove(at);
        } else if self.selected.len() != self.required {
            self.selected.push(number);
        }
    }

    /// The evaluation: the bytes it writes and whether the picks are the
    /// key.
    pub fn evaluate(&self) -> (bool, Vec<(usize, u8)>) {
        let (mut required, mut hits) = (0, 0);
        let mut writes = Vec::new();
        for i in 0..self.count {
            let picked = self.is_selected(i as i32);
            let key = self.key.get(i).copied().unwrap_or(0);
            let mut right = 0;
            if key == 1 {
                required += 1;
                if picked {
                    right = 1;
                    hits += 1;
                }
            } else if picked {
                writes.push((WRONG_AT + i, 1));
            }
            writes.push((RIGHT_AT + i, right));
        }
        (required == hits, writes)
    }

    /// Presses the area `id`: the finish when that ends the screen.
    pub fn click(&mut self, id: i32) -> Option<Finish> {
        match id {
            OK_AREA if self.ok_enabled() => {
                let (right, writes) = self.evaluate();
                Some(Finish {
                    result: right as i32,
                    sound: if right { SOUND_RIGHT } else { SOUND_WRONG },
                    writes,
                })
            }
            // Works at once, without a check.
            SOLVE_AREA => Some(Finish {
                result: 1,
                sound: SOUND_RIGHT,
                writes: Vec::new(),
            }),
            SKIP_AREA if self.skip_enabled => Some(Finish {
                result: 2,
                sound: SOUND_RIGHT,
                writes: Vec::new(),
            }),
            0.. if (id as usize) < self.options.len() => {
                let n = self.options[id as usize].number;
                self.toggle(n);
                None
            }
            _ => None,
        }
    }

    /// Hit areas: one per row, then the three buttons. (The six system
    /// buttons of the screen are not modeled.)
    pub fn areas(&self) -> Vec<Area> {
        let mut v: Vec<Area> = self
            .options
            .iter()
            .enumerate()
            .map(|(k, o)| {
                let (x, y, w) = row_place(k, o);
                Area {
                    id: k as i32,
                    left: x + 30,
                    top: y + 30,
                    right: x + w as i32 - 30,
                    bottom: y + 170,
                }
            })
            .collect();
        for (id, r) in [
            (OK_AREA, OK_RECT),
            (SOLVE_AREA, SOLVE_RECT),
            (SKIP_AREA, SKIP_RECT),
        ] {
            v.push(Area {
                id,
                left: r.0,
                top: r.1,
                right: r.0 + r.2 as i32,
                bottom: r.1 + r.3 as i32,
            });
        }
        v
    }

    fn area_at(&self, x: i32, y: i32) -> Option<i32> {
        self.areas().iter().find(|a| a.contains(x, y)).map(|a| a.id)
    }

    /// Moves the pointer: whether the area under it changed.
    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        let id = self.area_at(x, y);
        std::mem::replace(&mut self.hover, id) != id
    }

    /// Left click at (`x`, `y`).
    pub fn click_at(&mut self, x: i32, y: i32) -> Option<Finish> {
        let id = self.area_at(x, y)?;
        self.click(id)
    }

    /// Enter: clicks the area under the pointer.
    pub fn click_hover(&mut self) -> Option<Finish> {
        let id = self.hover?;
        self.click(id)
    }

    /// A player who knows the answer: picks the options the key marks and
    /// presses OK. With a key the options cannot fill (a right option is
    /// not listed) it presses 解決, which returns 1 too.
    pub fn answer_known(&mut self) -> Finish {
        let right: Vec<i32> = self
            .options
            .iter()
            .map(|o| o.number)
            .filter(|&n| usize::try_from(n).is_ok_and(|n| self.key.get(n) == Some(&1)))
            .collect();
        self.selected = right;
        self.click(OK_AREA)
            .or_else(|| self.click(SOLVE_AREA))
            .expect("solve always finishes")
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        text: Option<&TextRenderer>,
    ) -> crate::Result<()> {
        if !self.shown {
            return Ok(());
        }
        let sheet = assets.image(SHEET)?;
        // The fade-in over 15 frames is not drawn.
        // The question in its bar, wide enough for the characters.
        let chars = self.question.chars().count() as i32;
        let width = (chars * 32 + 142).clamp(2 * BAR_CAP as i32, 1240);
        let (sx, sy, sw, sh) = BAR_SRC;
        let left = (1280 - width) / 2;
        let top = 20;
        canvas.draw_part(&sheet, (sx, sy, BAR_CAP, sh), left, top, false, 255);
        for dx in 0..(width - 2 * BAR_CAP as i32) {
            let src = (sx + BAR_CAP, sy, 1, sh);
            canvas.draw_part(&sheet, src, left + BAR_CAP as i32 + dx, top, false, 255);
        }
        let src = (sx + sw - BAR_CAP, sy, BAR_CAP, sh);
        canvas.draw_part(&sheet, src, left + width - BAR_CAP as i32, top, false, 255);
        if let Some(t) = text {
            let w = t.width(&self.question, QUESTION_SIZE);
            let x = (1280.0 - w) / 2.0;
            t.draw_plain(
                canvas,
                &self.question,
                x,
                top as f32 + 34.0,
                QUESTION_SIZE,
                [255, 255, 255, 255],
            );
        }
        for (k, o) in self.options.iter().enumerate() {
            let state = if self.is_selected(o.number) {
                2
            } else if self.hover == Some(k as i32) {
                1
            } else {
                0
            };
            let (x, y, w) = row_place(k, o);
            let (bx, _) = BUBBLES[bubble_class(o)];
            let src = (bx, BUBBLE_STEP * state, w, BUBBLE_HEIGHT[bubble_class(o)]);
            canvas.draw_part(&sheet, src, x, y, false, 255);
            if let Some(t) = text {
                let color = if state == 0 {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                };
                let lines = t.wrap(&o.label, OPTION_SIZE, TEXT_WIDTH);
                let block = lines.len() as i32 * 24;
                let mut ly = y + TEXT_TOP + (60 - block / 2).max(0) + 18;
                for line in lines {
                    let lw = t.width(&line, OPTION_SIZE);
                    let lx = x as f32 + (w as f32 - lw) / 2.0;
                    t.draw_plain(canvas, &line, lx, ly as f32, OPTION_SIZE, color);
                    ly += 24;
                }
            }
        }
        // Button looks: 0 normal, 1 hover, 3 disabled (2, pressed, is not
        // kept).
        let look = |id: i32, on: bool| match (on, self.hover == Some(id)) {
            (false, _) => 3,
            (true, true) => 1,
            _ => 0,
        };
        for (id, rect, src, on) in [
            (OK_AREA, OK_RECT, OK_SRC, self.ok_enabled()),
            (SOLVE_AREA, SOLVE_RECT, SOLVE_SRC, true),
            (SKIP_AREA, SKIP_RECT, SKIP_SRC, self.skip_enabled),
        ] {
            let st = look(id, on);
            let src = (src.0, src.1 + rect.3 * st, rect.2, rect.3);
            canvas.draw_part(&sheet, src, rect.0, rect.1, false, 255);
        }
        Ok(())
    }
}

/// Bubble size class by the text's length.
fn bubble_class(o: &SearchOption) -> usize {
    match o.label.chars().count() {
        0..=19 => 0,
        20..=39 => 1,
        _ => 2,
    }
}

/// Position and width of row `k`'s bubble. Not measured: two columns of
/// three.
fn row_place(k: usize, o: &SearchOption) -> (i32, i32, u32) {
    let (_, w) = BUBBLES[bubble_class(o)];
    (COLUMN_X[(k / 3) % 2], ROW_Y + ROW_STEP * (k % 3) as i32, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(n: i32) -> Vec<SearchOption> {
        (0..n)
            .map(|i| SearchOption {
                number: i,
                label: format!("option {i}"),
            })
            .collect()
    }

    fn bytes(set: &[(usize, u8)]) -> impl Fn(usize) -> u8 + '_ {
        move |i| set.iter().find(|s| s.0 == i).map_or(0, |s| s.1)
    }

    fn open(set: &[(usize, u8)], n: i32) -> SearchSelect {
        SearchSelect::open("q", opts(n), bytes(set), 0, 0).0
    }

    #[test]
    fn counts_the_key_and_limits_picks() {
        let mut s = open(&[(1, 1), (3, 1)], 5);
        assert_eq!(s.required, 2);
        s.toggle(0);
        s.toggle(1);
        s.toggle(2);
        assert_eq!(s.selected, vec![0, 1]);
        assert!(s.ok_enabled());
        s.toggle(0);
        assert!(!s.ok_enabled());
        assert_eq!(s.click(OK_AREA), None);
    }

    #[test]
    fn right_picks_return_one_and_write_bytes() {
        let mut s = open(&[(1, 1), (3, 1)], 5);
        s.toggle(1);
        s.toggle(3);
        let f = s.click(OK_AREA).unwrap();
        assert_eq!(f.result, 1);
        assert_eq!(f.sound, SOUND_RIGHT);
        assert!(f.writes.contains(&(11, 1)) && f.writes.contains(&(13, 1)));
        assert!(f.writes.contains(&(10, 0)) && f.writes.contains(&(14, 0)));
        assert!(!f.writes.iter().any(|w| w.0 >= 20));
    }

    #[test]
    fn wrong_picks_return_zero_and_mark_the_wrong_ones() {
        let mut s = open(&[(1, 1), (3, 1)], 5);
        s.toggle(1);
        s.toggle(2);
        let f = s.click(OK_AREA).unwrap();
        assert_eq!(f.result, 0);
        assert_eq!(f.sound, SOUND_WRONG);
        assert!(f.writes.contains(&(11, 1)));
        assert!(f.writes.contains(&(13, 0)));
        assert!(f.writes.contains(&(22, 1)));
    }

    #[test]
    fn preselection_comes_from_bytes_10_on() {
        let s = open(&[(1, 1), (3, 1), (13, 1)], 5);
        assert_eq!(s.selected, vec![3]);
        // An option that is not listed is not picked.
        let s = open(&[(1, 1), (4, 1), (14, 1)], 3);
        assert!(s.selected.is_empty());
    }

    #[test]
    fn count_protocol_uses_g2_and_g3() {
        let (s, store) = SearchSelect::open("q", opts(4), bytes(&[(0, 1)]), 0, 9);
        assert_eq!((s.count, store), (4, Some(4)));
        // Later tries read the first count back, though fewer are listed.
        let (s, store) = SearchSelect::open("q", opts(2), bytes(&[(0, 1)]), 1, 4);
        assert_eq!((s.count, store), (4, None));
        let mut s = s;
        s.toggle(0);
        let f = s.click(OK_AREA).unwrap();
        assert_eq!(f.result, 1);
        // The loop walked four options.
        assert!(f.writes.contains(&(13, 0)));
        assert!(!f.writes.contains(&(14, 0)));
    }

    #[test]
    fn solve_returns_one_and_skip_is_off() {
        let mut s = open(&[(0, 1)], 3);
        assert_eq!(s.click(SKIP_AREA), None);
        let f = s.click(SOLVE_AREA).unwrap();
        assert_eq!((f.result, f.writes.len()), (1, 0));
        s.skip_enabled = true;
        assert_eq!(s.click(SKIP_AREA).unwrap().result, 2);
    }

    #[test]
    fn known_answer_picks_the_key() {
        let mut s = open(&[(2, 1), (4, 1)], 6);
        let f = s.answer_known();
        assert_eq!(f.result, 1);
        assert_eq!(s.selected, vec![2, 4]);
        // A right option missing from the list: falls back to solve.
        let mut s = SearchSelect::open("q", opts(2), bytes(&[(0, 1), (4, 1)]), 0, 0).0;
        assert_eq!(s.answer_known().result, 1);
    }

    #[test]
    fn mouse_picks_rows_and_buttons() {
        let mut s = open(&[(0, 1)], 3);
        let a = s.areas();
        let row = a[0];
        assert!(s.hover_at(row.left + 5, row.top + 5));
        assert_eq!(s.click_hover(), None);
        assert_eq!(s.selected, vec![0]);
        assert_eq!(s.click_at(1150, 660).unwrap().result, 1);
        assert_eq!(s.click_at(5, 5), None);
    }
}

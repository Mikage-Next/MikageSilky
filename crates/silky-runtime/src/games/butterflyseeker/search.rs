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
/// The question bar: caps of 71 pixels, a one pixel column in between,
/// 100 high, at the top of the screen.
const QUESTION_SRC_Y: u32 = 693;
const QUESTION_H: u32 = 100;
const QUESTION_CAP: i32 = 71;
const QUESTION_CELL: i32 = 32;
const QUESTION_BASE: f32 = 62.0;
const QUESTION_SIZE: f32 = 32.0;
const OPTION_SIZE: f32 = 18.0;
/// Glyph size of the option text inside its 18 pixel cells.
const OPTION_GLYPH: f32 = 14.0;

/// The three bubble classes by the label's length: (source x, width,
/// height, text top). The three looks (normal, hover, picked) lie below
/// each other, one height apart.
const CLASSES: [(u32, i32, i32, i32); 3] =
    [(1113, 526, 189, 85), (558, 555, 208, 86), (0, 558, 231, 88)];
/// Labels of 20 full-width cells or more take the middle class, of 40 or
/// more the big one; text is 18 pixels, in a box 360 wide.
const CLASS_CELLS: [usize; 2] = [20, 40];
const TEXT_BOX: i32 = 360;
const OPTION_ASCENT: i32 = 14;
/// Where the bubbles go: by how many options the screen was opened with
/// (3 to 6), the top left of the bubble of option number N.
const PLACES: [&[(i32, i32)]; 4] = [
    &[(39, 115), (633, 184), (134, 424)],
    &[(116, 63), (710, 114), (77, 327), (659, 376)],
    &[(121, 60), (707, 112), (67, 229), (662, 363), (89, 424)],
    &[
        (26, 60),
        (600, 72),
        (84, 252),
        (694, 233),
        (0, 431),
        (581, 431),
    ],
];
/// The layers fade in over 15 frames, and the screen takes no input
/// meanwhile.
pub const FADE_MS: u64 = 250;
/// The click sound of the bubbles and the system buttons: the OK sound,
/// on the same effect channel.
pub const SOUND_CLICK: &str = "ses_001.wav";
/// The six system buttons along the bottom left, and the tip line.
const SYSTEM_SHEET: &str = "system_button.akb";
const TIP_AT: (i32, i32) = (501, 687);
const TIP_SIZE: f32 = 16.0;
const SYSTEM_TIPS: [&str; 6] = [
    "環境設定を開きます",
    "サウンド設定を開きます",
    "履歴画面を開きます",
    "セーブ画面を開きます",
    "ロード画面を開きます",
    "捜査手帳を開きます",
];
/// Area ids of the system buttons.
const SYSTEM_AREA: i32 = 0xf00;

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
    /// 1 right, 0 wrong, 2 skip; see [`SearchSelect::each_pick`].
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
    /// The fan disc's kind: a pick ends the screen and goes to the script
    /// as the option's number, 確定 and 解決 give 6 and skip 7.
    pub each_pick: bool,
    /// Option numbers picked.
    pub selected: Vec<i32>,
    /// Option count the evaluation walks.
    pub count: usize,
    /// Whether skip works: the script set the skip flag byte (see
    /// [`super::SKIP_FLAG_AT`]) before the screen opened.
    pub skip_enabled: bool,
    pub shown: bool,
    /// The notebook button works: byte 800 is not zero.
    pub notebook_on: bool,
    /// Milliseconds since the screen came up.
    #[serde(skip)]
    pub age: u64,
    /// A sound the last click made that is not the end's.
    #[serde(skip)]
    pub pending_sound: Option<&'static str>,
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
            each_pick: false,
            selected,
            count: count.min(MAX_COUNT),
            skip_enabled: false,
            shown: true,
            notebook_on: bytes(800) != 0,
            age: 0,
            pending_sound: None,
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
    pub fn toggle(&mut self, number: i32) -> bool {
        if let Some(at) = self.selected.iter().position(|&n| n == number) {
            self.selected.remove(at);
            true
        } else if self.selected.len() != self.required {
            self.selected.push(number);
            true
        } else {
            false
        }
    }

    /// Steps the clock of the fade-in.
    pub fn advance(&mut self, ms: u64) {
        self.age = self.age.saturating_add(ms);
    }

    /// The layers have faded in and the screen takes input.
    pub fn ready(&self) -> bool {
        self.age >= FADE_MS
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

    /// What a right answer gives the script.
    fn solved(&self) -> i32 {
        if self.each_pick {
            6
        } else {
            1
        }
    }

    /// Presses the area `id`: the finish when that ends the screen.
    pub fn click(&mut self, id: i32) -> Option<Finish> {
        match id {
            OK_AREA if self.ok_enabled() => {
                let (right, writes) = self.evaluate();
                Some(Finish {
                    result: if right { self.solved() } else { 0 },
                    sound: if right { SOUND_RIGHT } else { SOUND_WRONG },
                    writes,
                })
            }
            // Works at once, without a check.
            SOLVE_AREA => Some(Finish {
                result: self.solved(),
                sound: SOUND_RIGHT,
                writes: Vec::new(),
            }),
            SKIP_AREA if self.skip_enabled => Some(Finish {
                result: if self.each_pick { 7 } else { 2 },
                sound: SOUND_RIGHT,
                writes: Vec::new(),
            }),
            0.. if (id as usize) < self.options.len() => {
                let n = self.options[id as usize].number;
                if !self.toggle(n) {
                    return None;
                }
                if self.each_pick && self.is_selected(n) {
                    return Some(Finish {
                        result: n,
                        sound: SOUND_CLICK,
                        writes: Vec::new(),
                    });
                }
                self.pending_sound = Some(SOUND_CLICK);
                None
            }
            _ => None,
        }
    }

    /// Hit areas: one per row, the three buttons, the six system buttons.
    pub fn areas(&self) -> Vec<Area> {
        let mut v: Vec<Area> = self
            .options
            .iter()
            .enumerate()
            .map(|(k, o)| {
                let (x, y) = self.place(o);
                let (_, w, h, _) = CLASSES[bubble_class(o)];
                Area {
                    id: k as i32,
                    left: x + 30,
                    top: y + 30,
                    right: x + w - 30,
                    bottom: y + h - 30,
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
        for i in 0..6 {
            let (x, y, w, h) = system_rect(i);
            v.push(Area {
                id: SYSTEM_AREA + i as i32,
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            });
        }
        v
    }

    fn area_at(&self, x: i32, y: i32) -> Option<i32> {
        if !self.ready() {
            return None;
        }
        self.areas().iter().find(|a| a.contains(x, y)).map(|a| a.id)
    }

    /// Top left of the bubble of option `o`: from the table of the count
    /// the screen was opened with, by the option's number. Counts the
    /// tables do not cover (no script has them) use two columns.
    fn place(&self, o: &SearchOption) -> (i32, i32) {
        let table = self.count.checked_sub(3).and_then(|i| PLACES.get(i));
        match (table, usize::try_from(o.number)) {
            (Some(t), Ok(n)) if n < t.len() => t[n],
            _ => {
                let k = self
                    .options
                    .iter()
                    .position(|x| x.number == o.number)
                    .unwrap_or(0);
                (60 + 600 * (k as i32 / 3 % 2), 60 + 200 * (k as i32 % 3))
            }
        }
    }

    /// The line at the bottom for the area under the pointer.
    fn tip(&self) -> Option<String> {
        let id = self.hover?;
        Some(match id {
            OK_AREA => "推理を確定します".to_string(),
            SOLVE_AREA => "この推理を解決します".to_string(),
            SKIP_AREA => "今回の推理パートをクリア済みの場合スキップします".to_string(),
            SYSTEM_AREA..=0xf05 => SYSTEM_TIPS[(id - SYSTEM_AREA) as usize].to_string(),
            _ => format!("{}個選択してください", self.required),
        })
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
        if self.each_pick {
            // One pick of the key at a time, as the script asks again.
            let next = self
                .options
                .iter()
                .position(|o| right.contains(&o.number) && !self.is_selected(o.number));
            if let Some(f) = next.and_then(|k| self.click(k as i32)) {
                return f;
            }
        }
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
        // Every layer fades in together, over 15 frames.
        let a = (self.age.min(FADE_MS) * 255 / FADE_MS) as u8;
        // The scene is dimmed under everything.
        canvas.fill(0, 0, 1280, 720, [0, 0, 0, (127 * a as u32 / 255) as u8]);
        super::fillblank::draw_panel(canvas, assets, &sheet, a)?;
        let white = [255, 255, 255, a];
        // The question in the glowing bar, a cell of 32 pixels a
        // character, the bar 142 wider than the text, centred.
        let cells = label_cells(&self.question) as i32;
        let left = (1280 - (cells * QUESTION_CELL + 2 * QUESTION_CAP)) / 2;
        let cap = QUESTION_CAP;
        let mut bar = |x: u32, w: u32, at: i32| {
            canvas.draw_part(&sheet, (x, QUESTION_SRC_Y, w, QUESTION_H), at, 0, false, a)
        };
        bar(103, cap as u32, left);
        for dx in 0..cells * QUESTION_CELL {
            bar(174, 1, left + cap + dx);
        }
        bar(195, cap as u32, left + cap + cells * QUESTION_CELL);
        if let Some(t) = text {
            super::fillblank::draw_cells(
                canvas,
                t,
                &self.question,
                (left + cap) as f32,
                QUESTION_BASE,
                QUESTION_SIZE,
                white,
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
            let (x, y) = self.place(o);
            let class = bubble_class(o);
            let (bx, w, h, text_top) = CLASSES[class];
            canvas.draw_part(
                &sheet,
                (bx, h as u32 * state, w as u32, h as u32),
                x,
                y,
                false,
                a,
            );
            if let Some(t) = text {
                let cells = label_cells(&o.label);
                // One line is centred by its length; longer text wraps in
                // a box 360 wide, the box centred in the bubble.
                let (left, lines) = if class == 0 {
                    (
                        (w - OPTION_SIZE as i32 * cells as i32) / 2,
                        vec![o.label.clone()],
                    )
                } else {
                    (
                        (w - TEXT_BOX) / 2,
                        wrap_cells(&o.label, TEXT_BOX / OPTION_SIZE as i32),
                    )
                };
                for (row, line) in lines.iter().enumerate() {
                    let base = y + text_top + row as i32 * OPTION_SIZE as i32 + OPTION_ASCENT;
                    t.with_fixed_cells(OPTION_SIZE / OPTION_GLYPH, |t| {
                        t.draw_bold_edged(
                            canvas,
                            line,
                            (x + left) as f32,
                            base as f32,
                            OPTION_GLYPH,
                            white,
                            [0, 0, 0, a],
                        )
                    });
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
            canvas.draw_part(&sheet, src, rect.0, rect.1, false, a);
        }
        let system = assets.image(SYSTEM_SHEET)?;
        for i in 0..6 {
            let on = i != 5 || self.notebook_on;
            let st = look(SYSTEM_AREA + i as i32, on);
            let sx = if i == 5 { 440 } else { 55 * i as u32 };
            let (x, y, w, h) = system_rect(i);
            canvas.draw_part(
                &system,
                (sx, h as u32 * st, w as u32, h as u32),
                x,
                y,
                false,
                a,
            );
        }
        if let (Some(t), Some(tip)) = (text, self.tip()) {
            t.draw_plain(
                canvas,
                &tip,
                TIP_AT.0 as f32,
                (TIP_AT.1 + 14) as f32,
                TIP_SIZE,
                white,
            );
        }
        Ok(())
    }
}

/// A system button: left, top, width, height.
fn system_rect(i: usize) -> (i32, i32, i32, i32) {
    (60 * i as i32 + 22, 661, 55, 48)
}

/// Full-width cells a label takes: the executable counts bytes in the
/// game's code page and halves them.
fn label_cells(label: &str) -> usize {
    label
        .chars()
        .map(|c| if (c as u32) < 0x100 { 1 } else { 2 })
        .sum::<usize>()
        / 2
}

/// Bubble size class by the label's length.
fn bubble_class(o: &SearchOption) -> usize {
    let n = label_cells(&o.label);
    CLASS_CELLS.iter().filter(|&&c| n >= c).count()
}

/// Breaks text into lines of at most `cells` full-width cells.
fn wrap_cells(label: &str, cells: i32) -> Vec<String> {
    let (mut lines, mut line, mut used) = (Vec::new(), String::new(), 0);
    for c in label.chars() {
        let w = if (c as u32) < 0x100 { 1 } else { 2 };
        if used + w > cells * 2 {
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        line.push(c);
        used += w;
    }
    lines.push(line);
    lines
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
        let mut s = SearchSelect::open("q", opts(n), bytes(set), 0, 0).0;
        s.age = FADE_MS;
        s
    }

    #[test]
    fn bubbles_sit_by_count_and_number_and_size_by_length() {
        let s = open(&[(1, 1)], 6);
        assert_eq!(s.place(&s.options[0]), (26, 60));
        assert_eq!(s.place(&s.options[5]), (581, 431));
        let s = open(&[(1, 1)], 4);
        assert_eq!(s.place(&s.options[2]), (77, 327));
        let o = |n: usize| SearchOption {
            number: 0,
            label: "あ".repeat(n),
        };
        assert_eq!(bubble_class(&o(19)), 0);
        assert_eq!(bubble_class(&o(20)), 1);
        assert_eq!(bubble_class(&o(40)), 2);
        assert_eq!(
            wrap_cells(&"あ".repeat(21), 20),
            vec!["あ".repeat(20), "あ".to_string()]
        );
    }

    #[test]
    fn input_waits_for_the_fade() {
        let mut s = open(&[(0, 1)], 3);
        s.age = 0;
        assert!(!s.hover_at(100, 100));
        assert_eq!(s.click_at(1150, 660), None);
        s.advance(FADE_MS);
        assert!(s.ready());
    }

    #[test]
    fn a_pick_leaves_the_click_sound() {
        let mut s = open(&[(0, 1)], 3);
        s.click(0);
        assert_eq!(s.pending_sound.take(), Some(SOUND_CLICK));
        s.click(1);
        // A second pick past the key's count makes no sound.
        assert_eq!(s.pending_sound.take(), None);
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

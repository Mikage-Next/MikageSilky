//! The case allocation of バタフライシーカー (`Game.23`): eight pictures
//! of crime scenes to sort between two culprits. The cards come one at a
//! time; the player drags each to the left (日下部) or the right (透子)
//! half and presses 確定 when all eight lie on a side. It returns 1 when
//! every card is on the right side, 0 when not, 2 for skip. See
//! `docs/games/butterflyseeker.md`.

use std::sync::Arc;

use silky_format::akb::Image;

use super::fillblank::{
    draw_cells, system_rect, Outcome, Rect, OK_RECT, OK_SRC, SKIP_RECT, SKIP_SRC, SOLVE_RECT,
    SOLVE_SRC, SYSTEM_COUNT, SYSTEM_SIZE, TIP_POS, TIP_SIZE,
};
use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::text::TextRenderer;

pub const SHEET: &str = "reasona_p.akb";
pub const SYSTEM_SHEET: &str = "system_button.akb";
pub const SIDE_LEFT: &str = "allocation_bg_m1.akb";
pub const SIDE_RIGHT: &str = "allocation_bg_m2.akb";
pub const SOUND_CHANNEL: i32 = 4;
pub const SOUND_RIGHT: &str = "ses_007.wav";
pub const SOUND_WRONG: &str = "ses_008.wav";

/// The cards' pictures, in the order of the answer key bytes 0 to 7.
pub const CARDS: [&str; 8] = [
    "cipbg_04.akb",
    "cipbg_05.akb",
    "cipbg_07.akb",
    "cipbg_09.akb",
    "cipbg_11.akb",
    "cipbg_12.akb",
    "cipbg_13.akb",
    "cipbg_14.akb",
];
pub const COUNT: usize = 8;
/// Byte 10 + i: 0 not placed, 1 on the left, 2 on the right.
const STATE_AT: usize = 10;

/// Where a card waits, top left, by slot. Only the cards not up next lie
/// there, at a quarter size, and only for show.
const SLOTS: [(i32, i32); 8] = [
    (444, 153),
    (599, 95),
    (769, 177),
    (575, 320),
    (731, 339),
    (463, 452),
    (697, 463),
    (517, 580),
];
/// The look rows of the card overlay in the sheet: none, hover frame,
/// held frame; each 512 x 360 at this left edge.
const LOOK_X: u32 = 1639;
const LOOK_H: u32 = 360;
/// A held card is half opaque.
const HELD_ALPHA: u32 = 128;
/// Seed of the slot draw. The original seeds from the clock; the draw
/// itself (each card in turn takes a random one of the slots left) is the
/// same.
const SLOT_SEED: u32 = 0x0b70_a7c3;

/// Each card in turn takes a random slot of those left.
fn draw_slots(mut seed: u32) -> [usize; 8] {
    let mut left: Vec<usize> = (0..8).collect();
    let mut out = [0; 8];
    for o in &mut out {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        *o = left.remove(seed as usize % left.len());
    }
    out
}

/// The card picture with a look row of the sheet laid over it and its
/// opacity set to `alpha` of 255.
fn card_look(card: &Image, sheet: &Image, look: u32, alpha: u32) -> Arc<Image> {
    let mut out = card.clone();
    let (w, h) = (out.width.min(512), out.height.min(LOOK_H));
    for y in 0..h {
        for x in 0..w {
            let sx = LOOK_X + x;
            let sy = look * LOOK_H + y;
            if sx >= sheet.width || sy >= sheet.height {
                continue;
            }
            let s = ((sy * sheet.width + sx) * 4) as usize;
            let d = ((y * out.width + x) * 4) as usize;
            let a = sheet.rgba[s + 3] as u32;
            for c in 0..3 {
                out.rgba[d + c] = ((sheet.rgba[s + c] as u32 * a
                    + out.rgba[d + c] as u32 * (255 - a))
                    / 255) as u8;
            }
        }
    }
    for px in out.rgba.chunks_exact_mut(4) {
        px[3] = (px[3] as u32 * alpha / 255) as u8;
    }
    Arc::new(out)
}
/// A waiting card at a quarter of its size, a placed one at a tenth.
const THUMB_TABLE_SCALE: f32 = 0.25;
/// The card up next (and any held card) at full size, 512 x 360, with its
/// top left here; it is the area the pointer takes it up from.
const CURRENT_RECT: Rect = (384, 180, 512, 360);
const CARD_W: i32 = 512;
const THUMB_W: i32 = 51;
const THUMB_H: i32 = 36;
/// Left edge of the stacks, top of the first, step.
const STACK_X: [i32; 2] = [50, 1120];
const STACK_Y: i32 = 120;
const STACK_STEP: i32 = 40;
/// The cards go to the right side when their middle is right of this.
const MIDDLE: i32 = 639;

pub const PROMPT: &str = "残り犯行を透子のものと日下部のものに振り分けよう。";
const HINT: &str = "日下部側か透子側へドラッグしてください";
const BAR_H: u32 = 100;
const BAR_CAP: u32 = 71;
const BAR_SRC_Y: u32 = 693;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Card(usize),
    Ok,
    Solve,
    Skip,
    System(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drag {
    pub card: usize,
    pub x: i32,
    pub y: i32,
    /// The card's left and top came from the pointer by this offset.
    pub off: (i32, i32),
    /// Picked up from a stack, not from the table.
    pub from_stack: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CaseAllocation {
    /// The answer key, bytes 0 to 7: 0 left, 1 right.
    pub key: [u8; COUNT],
    /// Where each card lies now: 0 on the table, 1 left, 2 right.
    pub state: [u8; COUNT],
    /// The cards on each side in the order they lie in the stack.
    pub stacks: [Vec<usize>; 2],
    /// Whether skip works: the script set the skip flag byte (see
    /// [`super::SKIP_FLAG_AT`]) before the screen opened.
    pub skip_enabled: bool,
    pub shown: bool,
    /// The slot each card waits in.
    pub slot_of: [usize; 8],
    #[serde(skip)]
    pub drag: Option<Drag>,
    #[serde(skip)]
    pub hover: Option<Target>,
}

impl CaseAllocation {
    /// Sets it up: the key from bytes 0 to 7, the cards already placed
    /// from bytes 10 to 17.
    pub fn open(bytes: impl Fn(usize) -> u8) -> Self {
        let mut s = Self {
            shown: true,
            slot_of: draw_slots(SLOT_SEED),
            ..Self::default()
        };
        for i in 0..COUNT {
            s.key[i] = bytes(i);
            let st = bytes(STATE_AT + i);
            if st == 1 || st == 2 {
                s.state[i] = st;
                s.stacks[usize::from(st - 1)].push(i);
            }
        }
        s
    }

    /// The card that waits on the table: the first not placed.
    pub fn current(&self) -> Option<usize> {
        self.state.iter().position(|&s| s == 0)
    }

    pub fn all_placed(&self) -> bool {
        self.current().is_none()
    }

    pub fn ok_enabled(&self) -> bool {
        self.all_placed()
    }

    /// Where a card lies when it is up next: large in the middle.
    fn table_rect(&self, _card: usize) -> Rect {
        CURRENT_RECT
    }

    /// The small copy of a card waiting on the table.
    fn slot_pos(&self, card: usize) -> (i32, i32) {
        SLOTS[self.slot_of[card]]
    }

    /// The thumbnail of a placed card.
    fn stack_rect(&self, card: usize) -> Option<Rect> {
        let side = usize::from(self.state[card].checked_sub(1)?);
        let n = self.stacks[side].iter().position(|&c| c == card)?;
        Some((
            STACK_X[side],
            STACK_Y + STACK_STEP * n as i32,
            THUMB_W,
            THUMB_H,
        ))
    }

    fn inside(r: Rect, x: i32, y: i32) -> bool {
        x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
    }

    pub fn target_at(&self, x: i32, y: i32) -> Option<Target> {
        if self.drag.is_some() {
            return None;
        }
        for (t, r, on) in [
            (Target::Ok, OK_RECT, true),
            (Target::Solve, SOLVE_RECT, true),
            (Target::Skip, SKIP_RECT, true),
        ] {
            if on && Self::inside(r, x, y) {
                return Some(t);
            }
        }
        for i in 0..SYSTEM_COUNT {
            if Self::inside(system_rect(i), x, y) {
                return Some(Target::System(i));
            }
        }
        if let Some(c) = self.current() {
            if Self::inside(self.table_rect(c), x, y) {
                return Some(Target::Card(c));
            }
        }
        (0..COUNT)
            .find(|&c| self.stack_rect(c).is_some_and(|r| Self::inside(r, x, y)))
            .map(Target::Card)
    }

    /// Moves the pointer: whether the look changed.
    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        if let Some(d) = &mut self.drag {
            (d.x, d.y) = (x, y);
            return true;
        }
        let t = self.target_at(x, y);
        std::mem::replace(&mut self.hover, t) != t
    }

    /// Left button down: picks a card up or presses a button.
    pub fn press_at(&mut self, x: i32, y: i32) -> Option<Outcome> {
        match self.target_at(x, y)? {
            Target::Card(c) => {
                let from_stack = self.state[c] != 0;
                // From the table the card keeps its place under the
                // pointer; from a stack it grows to full size and is held
                // with the pointer in its middle, (256, 180) from the top
                // left.
                let off = if from_stack {
                    (256, 180)
                } else {
                    let r = self.table_rect(c);
                    (x - r.0, y - r.1)
                };
                self.drag = Some(Drag {
                    card: c,
                    x,
                    y,
                    off,
                    from_stack,
                });
                None
            }
            t => self.click(t),
        }
    }

    /// Which side a drag at its present place would drop on: 0 left,
    /// 1 right. The test is on the middle of a 512 x 360 card at the
    /// pointer less the offset.
    pub fn side_of(d: &Drag) -> usize {
        let left = (d.x - d.off.0).clamp(-100, 1180);
        usize::from(left + CARD_W / 2 > MIDDLE)
    }

    /// Left button up: drops the held card.
    pub fn release_at(&mut self, x: i32, y: i32) -> Option<Outcome> {
        let mut d = self.drag.take()?;
        (d.x, d.y) = (x, y);
        Some(self.place(d.card, Self::side_of(&d)))
    }

    /// Puts a card on a side (from the table or the other stack).
    pub fn place(&mut self, card: usize, side: usize) -> Outcome {
        let mut out = Outcome::default();
        let old = usize::from(self.state[card].saturating_sub(1));
        if self.state[card] != 0 && old == side {
            // Back where it was.
            return out;
        }
        if self.state[card] != 0 {
            self.stacks[old].retain(|&c| c != card);
        }
        self.state[card] = side as u8 + 1;
        self.stacks[side].push(card);
        out.writes.push((STATE_AT + card, side as u8 + 1));
        out
    }

    pub fn click_hover(&mut self) -> Option<Outcome> {
        let t = self.hover?;
        self.click(t)
    }

    pub fn click(&mut self, t: Target) -> Option<Outcome> {
        match t {
            Target::Ok if self.ok_enabled() => Some(self.confirm()),
            Target::Solve => Some(Outcome {
                sound: Some(SOUND_RIGHT),
                result: Some(1),
                ..Outcome::default()
            }),
            Target::Skip if self.skip_enabled => Some(Outcome {
                sound: Some(SOUND_RIGHT),
                result: Some(2),
                ..Outcome::default()
            }),
            _ => None,
        }
    }

    /// 確定: wrong cards go back to the table; right when none did.
    pub fn confirm(&mut self) -> Outcome {
        let mut out = Outcome::default();
        let mut right = true;
        for side in 0..2 {
            let wrong: Vec<usize> = self.stacks[side]
                .iter()
                .copied()
                .filter(|&c| usize::from(self.key[c] != 0) != side)
                .collect();
            for c in wrong {
                right = false;
                self.stacks[side].retain(|&x| x != c);
                self.state[c] = 0;
                out.writes.push((STATE_AT + c, 0));
            }
        }
        out.sound = Some(if right { SOUND_RIGHT } else { SOUND_WRONG });
        out.result = Some(i32::from(right));
        out
    }

    /// A player who knows the answer: lays each card on its side and
    /// presses 確定.
    pub fn answer_known(&mut self) -> Outcome {
        let mut out = Outcome::default();
        self.lay_out(&mut out);
        let fin = self.confirm();
        out.writes.extend(fin.writes);
        out.sound = fin.sound;
        out.result = fin.result;
        out
    }

    fn lay_out(&mut self, out: &mut Outcome) {
        for c in 0..COUNT {
            let side = usize::from(self.key[c] != 0);
            if self.state[c] != side as u8 + 1 {
                let o = self.place(c, side);
                out.writes.extend(o.writes);
            }
        }
    }

    /// For a picture of the sorted state, without finishing.
    pub fn show_answer(&mut self) {
        let mut out = Outcome::default();
        self.lay_out(&mut out);
    }

    fn tip(&self) -> Option<&'static str> {
        Some(match self.hover? {
            Target::Card(_) => HINT,
            Target::Ok => "解答を確定し、正否を判定します",
            Target::Solve => "この推理を解決します",
            Target::Skip => "今回の推理パートをクリア済みの場合スキップします",
            Target::System(i) => [
                "環境設定を開きます",
                "サウンド設定を開きます",
                "履歴画面を開きます",
                "セーブ画面を開きます",
                "ロード画面を開きます",
                "捜査手帳を開きます",
            ][i],
        })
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
        super::fillblank::draw_panel(canvas, assets, &sheet, 255)?;
        // The side the held card is over shows lighter.
        if let Some(d) = &self.drag {
            let name = if Self::side_of(d) == 0 {
                SIDE_LEFT
            } else {
                SIDE_RIGHT
            };
            if let Ok(img) = assets.image(name) {
                canvas.draw(&img, 0, 0, false);
            }
        }
        // The title in its bar.
        let n = PROMPT.chars().count() as i32;
        let left = (1138 - n * 32) / 2;
        let cap = BAR_CAP as i32;
        canvas.fill(0, 0, 1280, BAR_H, [0, 0, 0, 127]);
        canvas.draw_part(
            &sheet,
            (103, BAR_SRC_Y, BAR_CAP, BAR_H),
            left,
            0,
            false,
            255,
        );
        for dx in 0..n * 32 {
            canvas.draw_part(
                &sheet,
                (174, BAR_SRC_Y, 1, BAR_H),
                left + cap + dx,
                0,
                false,
                255,
            );
        }
        canvas.draw_part(
            &sheet,
            (195, BAR_SRC_Y, BAR_CAP, BAR_H),
            left + cap + n * 32,
            0,
            false,
            255,
        );
        let white = [255, 255, 255, 255];
        if let Some(t) = text {
            draw_cells(canvas, t, PROMPT, (left + cap) as f32, 62.0, 32.0, white);
        }
        // The cards waiting on the table, the stacks, then the card up
        // next, then the held one. A card under the pointer shows its
        // hover frame; a placed one grows to the small table size while
        // it does.
        let hovered = match self.hover {
            Some(Target::Card(c)) if self.drag.is_none() => Some(c),
            _ => None,
        };
        let mut grown = None;
        let current = self.current();
        for c in 0..COUNT {
            if self.state[c] == 0 && Some(c) != current {
                if let Ok(img) = assets.image(CARDS[c]) {
                    let (x, y) = self.slot_pos(c);
                    let img = card_look(&img, &sheet, 0, 255);
                    canvas.draw_scaled(&img, x as f32, y as f32, THUMB_TABLE_SCALE);
                }
            }
        }
        for side in 0..2 {
            for (n, &c) in self.stacks[side].iter().enumerate() {
                if self.drag.is_some_and(|d| d.card == c) {
                    continue;
                }
                let (x, y) = (STACK_X[side], STACK_Y + STACK_STEP * n as i32);
                if hovered == Some(c) {
                    grown = Some((c, x, y));
                } else if let Ok(img) = assets.image(CARDS[c]) {
                    let img = card_look(&img, &sheet, 0, 255);
                    canvas.draw_scaled(&img, x as f32, y as f32, 0.1);
                }
            }
        }
        if let Some((c, x, y)) = grown {
            if let Ok(img) = assets.image(CARDS[c]) {
                let img = card_look(&img, &sheet, 1, 255);
                canvas.draw_scaled(&img, x as f32, y as f32, THUMB_TABLE_SCALE);
            }
        }
        if let Some(c) = current {
            if self.drag.is_none_or(|d| d.card != c) {
                if let Ok(img) = assets.image(CARDS[c]) {
                    let (x, y, _, _) = self.table_rect(c);
                    let img = card_look(&img, &sheet, u32::from(hovered == Some(c)), 255);
                    canvas.draw_scaled(&img, x as f32, y as f32, 1.0);
                }
            }
        }
        if let Some(d) = &self.drag {
            if let Ok(img) = assets.image(CARDS[d.card]) {
                // Held from the table the card shows the hover frame, held
                // from a stack the held one; both at full size and half
                // opaque.
                let img = card_look(&img, &sheet, if d.from_stack { 2 } else { 1 }, HELD_ALPHA);
                let x = (d.x - d.off.0).clamp(-100, 1180);
                let y = (d.y - d.off.1).clamp(-100, 620);
                canvas.draw_scaled(&img, x as f32, y as f32, 1.0);
            }
        }
        self.draw_buttons(canvas, &sheet, assets, text)
    }

    fn draw_buttons(
        &self,
        canvas: &mut Canvas,
        sheet: &Arc<Image>,
        assets: &mut Assets,
        text: Option<&TextRenderer>,
    ) -> crate::Result<()> {
        let look = |t: Target, on: bool| match (on, self.hover == Some(t)) {
            (false, _) => 3,
            (true, true) => 1,
            _ => 0,
        };
        for (t, rect, src, on) in [
            (Target::Solve, SOLVE_RECT, SOLVE_SRC, true),
            (Target::Skip, SKIP_RECT, SKIP_SRC, self.skip_enabled),
            (Target::Ok, OK_RECT, OK_SRC, self.ok_enabled()),
        ] {
            let src = (
                src.0,
                src.1 + rect.3 as u32 * look(t, on),
                rect.2 as u32,
                rect.3 as u32,
            );
            canvas.draw_part(sheet, src, rect.0, rect.1, false, 255);
        }
        let system = assets.image(SYSTEM_SHEET)?;
        for i in 0..SYSTEM_COUNT {
            let l = u32::from(self.hover == Some(Target::System(i)));
            let sx = if i == 5 { 440 } else { 55 * i as u32 };
            let src = (sx, SYSTEM_SIZE.1 * l, SYSTEM_SIZE.0, SYSTEM_SIZE.1);
            let r = system_rect(i);
            canvas.draw_part(&system, src, r.0, r.1, false, 255);
        }
        if let (Some(t), Some(tip)) = (text, self.tip()) {
            draw_cells(
                canvas,
                t,
                tip,
                TIP_POS.0 as f32,
                (TIP_POS.1 + 14) as f32,
                TIP_SIZE,
                [255, 255, 255, 255],
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(set: &[usize]) -> impl Fn(usize) -> u8 + '_ {
        move |i| u8::from(i < COUNT && set.contains(&i))
    }

    #[test]
    fn cards_come_one_at_a_time() {
        let mut s = CaseAllocation::open(key(&[1, 5, 6]));
        assert_eq!(s.current(), Some(0));
        s.place(0, 0);
        assert_eq!(s.current(), Some(1));
        assert!(!s.ok_enabled());
        for c in 1..COUNT {
            s.place(c, 0);
        }
        assert!(s.ok_enabled());
    }

    #[test]
    fn the_drop_side_is_the_middle_of_the_card() {
        let d = |x, off| Drag {
            card: 0,
            x,
            y: 300,
            off,
            from_stack: false,
        };
        assert_eq!(CaseAllocation::side_of(&d(300, (256, 180))), 0);
        assert_eq!(CaseAllocation::side_of(&d(900, (256, 180))), 1);
        // Middle at 639 is still left, at 640 right.
        assert_eq!(CaseAllocation::side_of(&d(639, (256, 180))), 0);
        assert_eq!(CaseAllocation::side_of(&d(640, (256, 180))), 1);
    }

    #[test]
    fn dragging_places_and_writes_the_state() {
        let mut s = CaseAllocation::open(key(&[1]));
        let r = s.table_rect(0);
        assert!(s.press_at(r.0 + 10, r.1 + 10).is_none());
        assert!(s.drag.is_some());
        let out = s.release_at(1000, 300).unwrap();
        assert_eq!(out.writes, vec![(10, 2)]);
        assert_eq!(s.stacks[1], vec![0]);
        // The next card is up; the placed one can be picked up again and
        // moved across.
        assert_eq!(s.current(), Some(1));
        let t = s.stack_rect(0).unwrap();
        s.press_at(t.0 + 5, t.1 + 5);
        assert!(s.drag.unwrap().from_stack);
        // Dropped on the far left: the middle is left of the line.
        let out = s.release_at(300, 300).unwrap();
        assert_eq!(out.writes, vec![(10, 1)]);
        assert_eq!(s.stacks, [vec![0], vec![]]);
    }

    #[test]
    fn confirming_sorts_the_wrong_cards_back() {
        let mut s = CaseAllocation::open(key(&[1, 5, 6]));
        for c in 0..COUNT {
            // Everything on the left: 1, 5 and 6 are wrong.
            s.place(c, 0);
        }
        let out = s.click(Target::Ok).unwrap();
        assert_eq!(out.result, Some(0));
        assert_eq!(out.sound, Some(SOUND_WRONG));
        assert_eq!(out.writes, vec![(11, 0), (15, 0), (16, 0)]);
        assert_eq!(s.state, [1, 0, 1, 1, 1, 0, 0, 1]);
        assert_eq!(s.current(), Some(1));
    }

    #[test]
    fn right_sort_returns_one() {
        let mut s = CaseAllocation::open(key(&[1, 5, 6]));
        let out = s.answer_known();
        assert_eq!(out.result, Some(1));
        assert_eq!(out.sound, Some(SOUND_RIGHT));
        assert_eq!(s.stacks[0], vec![0, 2, 3, 4, 7]);
        assert_eq!(s.stacks[1], vec![1, 5, 6]);
    }

    #[test]
    fn ok_waits_for_all_cards_and_solve_always_works() {
        let mut s = CaseAllocation::open(key(&[1]));
        assert_eq!(s.click(Target::Ok), None);
        assert_eq!(s.click(Target::Skip), None);
        assert_eq!(s.click(Target::Solve).unwrap().result, Some(1));
        s.skip_enabled = true;
        assert_eq!(s.click(Target::Skip).unwrap().result, Some(2));
    }

    #[test]
    fn placed_cards_come_back_from_the_bytes() {
        let bytes = |i: usize| match i {
            1 => 1,
            10 => 1,
            11 => 2,
            _ => 0,
        };
        let s = CaseAllocation::open(bytes);
        assert_eq!(s.stacks, [vec![0], vec![1]]);
        assert_eq!(s.current(), Some(2));
    }

    #[test]
    fn every_card_gets_its_own_slot() {
        let mut slots = draw_slots(SLOT_SEED).to_vec();
        slots.sort();
        assert_eq!(slots, (0..8).collect::<Vec<_>>());
        assert_ne!(draw_slots(1), draw_slots(2));
    }
}

//! The notebook 捜査手帳 of バタフライシーカー (`Game.22`): a book of
//! pictured pages, opened modally. Chapters 0 to 4 are the cases, each
//! with an overview, one page per victim and a notes page; the player
//! turns the pages, picks the tab or the chapter, opens the pictures the
//! story has unlocked and closes the book. It returns nothing. The page
//! art is in the game's sheets; the story flags (bytes 800 and up) say
//! which parts show. See `docs/games/butterflyseeker.md`.

use silky_format::area::Area;

use super::notebook_data::{
    self as data, BoxArea, PageDef, Rect, Seg, BIG_BOX, CH4_THUMBS, GALLERY,
};
use crate::assets::Assets;
use crate::canvas::Canvas;

pub const SHEET: &str = "memo_p.akb";
pub const BACKGROUND: &str = "memo_bg.akb";
pub const LIST: &str = "memo_list.akb";
/// Effect channel of the screen's sounds.
pub const SOUND_CHANNEL: i32 = 4;
/// Played when the book opens, and (assumed) when it closes.
pub const SOUND_OPEN: &str = "ses_005.wav";
pub const SOUND_CLOSE: &str = "ses_006.wav";
/// A click on a tab, an arrow, a chapter or a picture: the config's OK
/// sound; closing the opened picture: the Cancel sound.
pub const SOUND_OK: &str = "ses_001.wav";
pub const SOUND_CANCEL: &str = "ses_002.wav";

/// Byte variables the book reads: the first and how many.
const FLAG_BASE: usize = 800;
const FLAG_LEN: usize = 140;
/// The book is allowed on at all.
const FLAG_BOOK: u16 = 800;
/// 1 + chapter: the chapter is unlocked.
const FLAG_CHAPTER: u16 = 801;
/// The chapter the story is in.
const FLAG_STORY_CHAPTER: u16 = 899;
/// The notes tab of chapter 0 opens with this.
const FLAG_NOTES_0: u16 = 890;
/// The rest of chapter 0's gallery shows with this.
const FLAG_GALLERY: u16 = 891;
/// A second notes page of chapter 4 exists with this.
const FLAG_NOTES_4: u16 = 867;

pub const TAB_COUNT: usize = 3;
pub const CHAPTERS: usize = 5;

pub const ID_ARROW: i32 = 0x100;
pub const ID_CHAPTER: i32 = 0x200;
pub const ID_CLOSE: i32 = 0x300;
pub const ID_CHIP: i32 = 0x500;

const TAB_RECT: (i32, i32, i32, i32) = (44, 0, 33, 140);
const ARROW_X: [i32; 2] = [96, 796];
const ARROW_SIZE: (i32, i32) = (79, 64);
const ARROW_Y: i32 = 632;
const CHAPTER_X: i32 = 896;
const CHAPTER_Y: i32 = 148;
const CHAPTER_SIZE: (i32, i32) = (384, 50);
const CLOSE_RECT: Rect = (1168, 617, 97, 97);
const PAGE_X: i32 = 100;
const PAGE_Y: i32 = 140;
const PAGE_W: u32 = 793;
const CHIP_SIZE: (i32, i32) = (54, 24);

/// What a press or key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Nothing happened.
    None,
    /// The picture changed.
    Changed,
    /// The book is closed.
    Close,
}

/// How a hot area looks when the pointer is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Chip,
    Box,
    Thumb,
    Thumb4,
}

/// A picture button of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Hot {
    id: i32,
    /// Left, top, width, height.
    rect: Rect,
    pic: &'static str,
    kind: Kind,
    /// Drawn at rest too.
    at_rest: bool,
}

/// What the page is made of right now.
#[derive(Debug, Clone, Default)]
struct View {
    sheet: Option<&'static str>,
    segs: Vec<Seg>,
    /// Parts of the background put back over the page: screen rects.
    covers: Vec<Rect>,
    /// Blank tiles taken from the page sheet over its own pictures:
    /// (sheet x, sheet y, w, h, screen x, screen y).
    tiles: Vec<(u32, u32, u32, u32, i32, i32)>,
    hots: Vec<Hot>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Notebook {
    pub chapter: usize,
    /// 0 overview, 1 victims, 2 notes.
    pub mode: usize,
    pub page: usize,
    /// Bytes 800 and up, as they were when the book opened (the book
    /// is modal: nothing changes them while it is up).
    pub flags: Vec<u8>,
    /// The picture opened over the book.
    pub viewer: Option<String>,
    pub shown: bool,
    #[serde(skip)]
    pub hover: Option<i32>,
    /// The click sound the last press asked for.
    #[serde(skip)]
    pub sound: Option<&'static str>,
}

impl Notebook {
    /// Opens the book. `chapter` is the script's third value (-1 takes
    /// the story's chapter), `mode` the second, `page` the first.
    pub fn open(chapter: i32, mode: i32, page: i32, bytes: impl Fn(usize) -> u8) -> Self {
        let flags: Vec<u8> = (0..FLAG_LEN).map(|i| bytes(FLAG_BASE + i)).collect();
        let mut nb = Self {
            flags,
            shown: true,
            ..Self::default()
        };
        nb.chapter = match chapter {
            -1 => usize::from(nb.byte(FLAG_STORY_CHAPTER)),
            // A special form: chapter 1.
            -2 => 1,
            c => c.max(0) as usize,
        }
        .min(CHAPTERS - 1);
        nb.mode = mode.clamp(0, 2) as usize;
        nb.page = page.max(0) as usize;
        nb
    }

    fn byte(&self, flag: u16) -> u8 {
        usize::from(flag)
            .checked_sub(FLAG_BASE)
            .and_then(|i| self.flags.get(i))
            .copied()
            .unwrap_or(0)
    }

    fn flag(&self, flag: u16) -> bool {
        self.byte(flag) == 1
    }

    /// Whether the book is allowed at all (the message window's button).
    pub fn book_enabled(&self) -> bool {
        self.byte(FLAG_BOOK) != 0
    }

    pub fn chapter_open(&self, c: usize) -> bool {
        self.byte(FLAG_CHAPTER + c as u16) != 0
    }

    pub fn tab_enabled(&self, k: usize) -> bool {
        !(self.chapter == 0 && k == 2 && !self.flag(FLAG_NOTES_0))
    }

    /// How many pages the current mode has.
    pub fn pages(&self) -> usize {
        match self.mode {
            1 => {
                let (first, n) = data::victim_flags(self.chapter);
                (first..first + n).filter(|&f| self.flag(f)).count()
            }
            2 if self.chapter == 4 => 1 + usize::from(self.flag(FLAG_NOTES_4)),
            _ => 1,
        }
    }

    fn def(&self) -> Option<PageDef> {
        match self.mode {
            0 => Some(data::overview_page(self.chapter)),
            1 => data::victim_page(self.chapter, self.page),
            _ if self.chapter == 0 => Some(PageDef {
                sheet: "case00_16.akb",
                segs: &[Seg {
                    flag: None,
                    y: PAGE_Y,
                    h: 480,
                    src_y: 0,
                }],
                chip: None,
                boxes: None,
            }),
            _ => data::notes_page(self.chapter, self.page),
        }
    }

    fn view(&self) -> View {
        let mut v = View::default();
        let Some(def) = self.def() else {
            return v;
        };
        v.sheet = Some(def.sheet);
        v.segs = def
            .segs
            .iter()
            .filter(|s| s.flag.is_none_or(|f| self.flag(f)))
            .copied()
            .collect();
        if let Some(c) = def.chip.filter(|c| c.flag.is_none_or(|f| self.flag(f))) {
            v.hots.push(Hot {
                id: ID_CHIP,
                rect: (c.x, c.y, CHIP_SIZE.0, CHIP_SIZE.1),
                pic: c.pic,
                kind: Kind::Chip,
                at_rest: true,
            });
        }
        if let Some(b) = def.boxes {
            if !self.flag(b.cover_flag) {
                v.covers.push(b.cover);
            }
            if self.flag(b.area_flag) {
                for a in b.areas {
                    let BoxArea { id, rect, pic } = *a;
                    v.hots.push(Hot {
                        id,
                        rect,
                        pic,
                        kind: Kind::Box,
                        at_rest: b.frame_at_rest,
                    });
                }
            }
        }
        if self.mode == 2 && self.chapter == 0 {
            self.gallery(&mut v);
        }
        if self.mode == 2 && self.chapter == 4 && self.page == 1 {
            for k in 0..9 {
                let (x, y) = if k < 5 {
                    (
                        (((k + 1) % 2) * 170 + 147) as i32,
                        (((k + 1) / 2) * 120 + 236) as i32,
                    )
                } else {
                    let j = k - 5;
                    (((j % 2) * 170 + 511) as i32, ((j / 2) * 120 + 356) as i32)
                };
                v.hots.push(Hot {
                    id: ID_CHIP + k as i32,
                    rect: (x, y, 154, 108),
                    pic: CH4_THUMBS[k],
                    kind: Kind::Thumb4,
                    at_rest: false,
                });
            }
        }
        v
    }

    /// Chapter 0's notes page: 15 thumbnails, the later ones blanked
    /// until the case allocation is done.
    fn gallery(&self, v: &mut View) {
        let all = self.flag(FLAG_GALLERY);
        let left = |i: usize| ((i % 3) as i32 * 120 + 118, (i / 3) as i32 * 90 + 279);
        let right = |j: usize| ((j % 3) as i32 * 120 + 508, (j / 3) as i32 * 90 + 279);
        let (lefts, rights): (Vec<usize>, Vec<usize>) = if all {
            ((0..7).collect(), (0..8).collect())
        } else {
            ((0..2).collect(), (0..5).collect())
        };
        for i in lefts {
            let (x, y) = left(i);
            v.hots.push(Hot {
                id: ID_CHIP + i as i32,
                rect: (x, y, 117, 83),
                pic: GALLERY[i],
                kind: Kind::Thumb,
                at_rest: false,
            });
        }
        for j in rights {
            let (x, y) = right(j);
            v.hots.push(Hot {
                id: ID_CHIP + 7 + j as i32,
                rect: (x, y, 117, 83),
                pic: GALLERY[7 + j],
                kind: Kind::Thumb,
                at_rest: false,
            });
        }
        if !all {
            for i in 2..7 {
                let (x, y) = left(i);
                v.tiles.push((258, 319, 117, 83, x, y));
            }
            for j in 5..8 {
                let (x, y) = right(j);
                v.tiles.push((648, 319, 117, 83, x, y));
            }
        }
    }

    /// Every hit area now.
    pub fn areas(&self) -> Vec<Area> {
        let rect = |id: i32, (x, y, w, h): Rect| Area {
            id,
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let mut v = Vec::new();
        for k in 0..TAB_COUNT {
            let r = TAB_RECT;
            v.push(rect(k as i32, (r.0, r.3 * k as i32, r.2, r.3)));
        }
        if self.pages() >= 2 {
            for (k, x) in ARROW_X.iter().enumerate() {
                v.push(rect(
                    ID_ARROW + k as i32,
                    (*x, ARROW_Y, ARROW_SIZE.0, ARROW_SIZE.1),
                ));
            }
        }
        for k in 0..CHAPTERS {
            if self.chapter_open(k) {
                let y = CHAPTER_Y + CHAPTER_SIZE.1 * k as i32;
                v.push(rect(
                    ID_CHAPTER + k as i32,
                    (CHAPTER_X, y, CHAPTER_SIZE.0, CHAPTER_SIZE.1),
                ));
            }
        }
        v.push(rect(ID_CLOSE, CLOSE_RECT));
        for h in self.view().hots {
            v.push(rect(h.id, h.rect));
        }
        v
    }

    fn area_at(&self, x: i32, y: i32) -> Option<i32> {
        self.areas().iter().find(|a| a.contains(x, y)).map(|a| a.id)
    }

    /// Moves the pointer: whether the look changed.
    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        if self.viewer.is_some() {
            return false;
        }
        let id = self.area_at(x, y);
        std::mem::replace(&mut self.hover, id) != id
    }

    /// Left click at (`x`, `y`).
    pub fn click_at(&mut self, x: i32, y: i32) -> Event {
        if self.viewer.is_some() {
            return self.click(-1);
        }
        match self.area_at(x, y) {
            Some(id) => self.click(id),
            None => Event::None,
        }
    }

    /// Enter: clicks the area under the pointer.
    pub fn click_hover(&mut self) -> Event {
        match self.hover {
            Some(id) => self.click(id),
            None => self.click(-1),
        }
    }

    /// Escape and the right button: close the picture, else the book.
    pub fn cancel(&mut self) -> Event {
        if self.viewer.take().is_some() {
            self.sound = Some(SOUND_CANCEL);
            return Event::Changed;
        }
        Event::Close
    }

    pub fn click(&mut self, id: i32) -> Event {
        // Any click closes an opened picture.
        if self.viewer.take().is_some() {
            self.sound = Some(SOUND_CANCEL);
            return Event::Changed;
        }
        let e = self.click_area(id);
        if e == Event::Changed {
            self.sound = Some(SOUND_OK);
        }
        e
    }

    fn click_area(&mut self, id: i32) -> Event {
        match id {
            0..=2 => {
                let k = id as usize;
                if self.tab_enabled(k) && k != self.mode {
                    self.mode = k;
                    self.page = 0;
                    return Event::Changed;
                }
            }
            ID_ARROW => {
                if self.pages() >= 2 && self.page > 0 {
                    self.page -= 1;
                    return Event::Changed;
                }
            }
            0x101 => {
                if self.pages() >= 2 && self.page + 1 < self.pages() {
                    self.page += 1;
                    return Event::Changed;
                }
            }
            0x200..=0x204 => {
                let k = (id - ID_CHAPTER) as usize;
                if k != self.chapter && self.chapter_open(k) {
                    self.chapter = k;
                    self.mode = 0;
                    self.page = 0;
                    return Event::Changed;
                }
            }
            ID_CLOSE => return Event::Close,
            0x400.. => {
                if let Some(h) = self.view().hots.into_iter().find(|h| h.id == id) {
                    self.viewer = Some(h.pic.to_string());
                    return Event::Changed;
                }
            }
            _ => {}
        }
        Event::None
    }

    /// A player who looks at the book and closes it (headless).
    pub fn close_at_once(&mut self) -> Event {
        Event::Close
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets) -> crate::Result<()> {
        if !self.shown {
            return Ok(());
        }
        let sheet = assets.image(SHEET)?;
        let bg = assets.image(BACKGROUND)?;
        let list = assets.image(LIST)?;
        canvas.draw_part(&bg, (0, 0, 1280, 720), 0, 0, false, 255);
        let banner = (479, data::banner_y(self.chapter) as u32, PAGE_W, 140);
        canvas.draw_part(&sheet, banner, PAGE_X, 0, false, 255);
        let view = self.view();
        let page = view.sheet.and_then(|n| assets.image(n).ok());
        if let Some(p) = &page {
            for s in &view.segs {
                let part = (0, s.src_y as u32, PAGE_W, s.h as u32);
                canvas.draw_part(p, part, PAGE_X, s.y, false, 255);
            }
            for &(sx, sy, w, h, x, y) in &view.tiles {
                canvas.draw_part(p, (sx, sy, w, h), x, y, false, 255);
            }
        }
        for &(x, y, w, h) in &view.covers {
            canvas.draw_part(
                &bg,
                (x as u32, y as u32, w as u32, h as u32),
                x,
                y,
                false,
                255,
            );
        }
        // Tabs.
        for k in 0..TAB_COUNT {
            let look = if !self.tab_enabled(k) {
                3
            } else if k == self.mode {
                2
            } else {
                u32::from(self.hover == Some(k as i32))
            };
            let src = (56 * k as u32, 140 * look, 56, 140);
            canvas.draw_part(&sheet, src, 44, 140 * k as i32, false, 255);
        }
        // Arrows.
        if self.pages() >= 2 {
            for (k, x) in ARROW_X.iter().enumerate() {
                let end = if k == 0 {
                    self.page == 0
                } else {
                    self.page + 1 >= self.pages()
                };
                let look = if end {
                    3
                } else {
                    u32::from(self.hover == Some(ID_ARROW + k as i32))
                };
                let src = (224 + 79 * k as u32, 64 * look, 79, 64);
                canvas.draw_part(&sheet, src, *x, ARROW_Y, false, 255);
            }
        }
        // Chapter list.
        for k in 0..CHAPTERS {
            if !self.chapter_open(k) {
                continue;
            }
            let look = if k == self.chapter {
                2
            } else {
                u32::from(self.hover == Some(ID_CHAPTER + k as i32))
            };
            let src = (
                (k % 3) as u32 * 384,
                (look + 4 * (k / 3) as u32) * 50,
                384,
                50,
            );
            canvas.draw_part(&list, src, CHAPTER_X, CHAPTER_Y + 50 * k as i32, false, 255);
        }
        let look = u32::from(self.hover == Some(ID_CLOSE));
        canvas.draw_part(&sheet, (382, 97 * look, 97, 97), 1168, 617, false, 255);
        // The pager: page / pages.
        self.draw_pager(canvas, &sheet);
        for h in &view.hots {
            self.draw_hot(canvas, &sheet, h);
        }
        if let Some(name) = &self.viewer {
            canvas.fill(0, 0, 1280, 720, [0, 0, 0, 200]);
            if let Ok(img) = assets.image(name) {
                let x = (1280 - img.width as i32) / 2;
                canvas.draw(&img, x, 180, false);
            }
        }
        Ok(())
    }

    fn draw_pager(&self, canvas: &mut Canvas, sheet: &std::sync::Arc<silky_format::akb::Image>) {
        let digit = |canvas: &mut Canvas, x: i32, d: usize| {
            canvas.draw_part(
                sheet,
                (228 + 14 * d as u32, 256, 14, 22),
                x,
                652,
                false,
                255,
            );
        };
        let cur = self.page + 1;
        if cur > 9 {
            digit(canvas, 430, cur / 10);
        }
        digit(canvas, 444, cur % 10);
        // The slash.
        canvas.draw_part(sheet, (368, 256, 14, 22), 458, 652, false, 255);
        let total = self.pages();
        if total > 9 {
            digit(canvas, 472, total / 10);
            digit(canvas, 486, total % 10);
        } else {
            digit(canvas, 472, total);
        }
    }

    fn draw_hot(
        &self,
        canvas: &mut Canvas,
        sheet: &std::sync::Arc<silky_format::akb::Image>,
        h: &Hot,
    ) {
        let on = self.hover == Some(h.id);
        let look = u32::from(on);
        let (x, y, w, hh) = h.rect;
        match h.kind {
            Kind::Chip => {
                canvas.draw_part(sheet, (224, 278 + 24 * look, 54, 24), x, y, false, 255);
            }
            _ if !on && !h.at_rest => {}
            Kind::Box if w == 192 => {
                canvas.draw_part(sheet, (287, 388 + 108 * look, 192, 108), x, y, false, 255);
            }
            Kind::Box => {
                let (bw, bh) = (BIG_BOX.2 as u32 - 2, BIG_BOX.3 as u32);
                canvas.draw_part(sheet, (1272, 180 * look, bw, bh), x, y, false, 255);
            }
            Kind::Thumb => {
                canvas.draw_part(sheet, (1272, 540 + 83 * look, 117, 83), x, y, false, 255);
            }
            Kind::Thumb4 => {
                let _ = hh;
                canvas.draw_part(sheet, (1389, 108 * (5 + look), 154, 108), x, y, false, 255);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(set: &[(usize, u8)]) -> impl Fn(usize) -> u8 + '_ {
        move |i| set.iter().find(|s| s.0 == i).map_or(0, |s| s.1)
    }

    /// Chapters 0 and 2 open, chapter 2 with two victims known.
    fn book(chapter: i32, mode: i32, page: i32) -> Notebook {
        let set = [
            (801, 1),
            (803, 1),
            (825, 1),
            (826, 1),
            (870, 1),
            (871, 1),
            (872, 1),
        ];
        Notebook::open(chapter, mode, page, bytes(&set))
    }

    #[test]
    fn pages_count_the_set_flags() {
        assert_eq!(book(2, 1, 0).pages(), 2);
        assert_eq!(book(0, 1, 0).pages(), 3);
        assert_eq!(book(2, 0, 0).pages(), 1);
        assert_eq!(book(4, 2, 0).pages(), 1);
        let nb = Notebook::open(4, 2, 0, bytes(&[(867, 1)]));
        assert_eq!(nb.pages(), 2);
    }

    #[test]
    fn the_story_chapter_is_read_for_minus_one() {
        let nb = Notebook::open(-1, 0, 0, bytes(&[(899, 3)]));
        assert_eq!(nb.chapter, 3);
        // Out of range stays in the book.
        let nb = Notebook::open(9, 0, 0, bytes(&[]));
        assert_eq!(nb.chapter, 4);
    }

    #[test]
    fn tabs_arrows_and_chapters_turn_the_page() {
        let mut nb = book(2, 0, 0);
        // The arrows need two pages.
        assert_eq!(nb.click(0x101), Event::None);
        assert_eq!(nb.click(1), Event::Changed);
        assert_eq!((nb.mode, nb.page), (1, 0));
        assert_eq!(nb.click(0x101), Event::Changed);
        assert_eq!(nb.page, 1);
        // The end of the run.
        assert_eq!(nb.click(0x101), Event::None);
        assert_eq!(nb.click(ID_ARROW), Event::Changed);
        assert_eq!(nb.page, 0);
        assert_eq!(nb.click(ID_ARROW), Event::None);
        // A locked chapter does not open, an open one does.
        assert_eq!(nb.click(ID_CHAPTER + 1), Event::None);
        assert_eq!(nb.click(ID_CHAPTER), Event::Changed);
        assert_eq!((nb.chapter, nb.mode, nb.page), (0, 0, 0));
        // The current tab and chapter do nothing.
        assert_eq!(nb.click(0), Event::None);
        assert_eq!(nb.click(ID_CHAPTER), Event::None);
    }

    #[test]
    fn the_notes_tab_of_chapter_zero_waits_for_its_flag() {
        let mut nb = book(0, 0, 0);
        assert!(!nb.tab_enabled(2));
        assert_eq!(nb.click(2), Event::None);
        let mut nb = Notebook::open(0, 0, 0, bytes(&[(890, 1)]));
        assert_eq!(nb.click(2), Event::Changed);
        assert_eq!(nb.mode, 2);
        // Other chapters have it always.
        assert!(book(2, 0, 0).tab_enabled(2));
    }

    #[test]
    fn pictures_open_and_close_with_any_click() {
        let mut nb = book(0, 1, 0);
        let areas = nb.areas();
        let chip = areas.iter().find(|a| a.id == ID_CHIP).unwrap();
        assert_eq!(nb.click_at(chip.left + 2, chip.top + 2), Event::Changed);
        assert_eq!(nb.viewer.as_deref(), Some("cipbg_01.akb"));
        // The book underneath does not react while the picture is up.
        assert!(!nb.hover_at(1200, 650));
        assert_eq!(nb.click_at(1200, 650), Event::Changed);
        assert_eq!(nb.viewer, None);
        // Escape closes the picture first, then the book.
        nb.click(ID_CHIP);
        assert_eq!(nb.cancel(), Event::Changed);
        assert_eq!(nb.cancel(), Event::Close);
    }

    #[test]
    fn picture_boxes_need_their_flags() {
        let nb = Notebook::open(0, 1, 2, bytes(&[(870, 1), (871, 1), (872, 1)]));
        assert!(nb.view().covers.len() == 1);
        assert!(!nb.areas().iter().any(|a| a.id == 0x400));
        let nb = Notebook::open(0, 1, 2, bytes(&[(870, 1), (871, 1), (872, 1), (922, 1)]));
        assert!(nb.view().covers.is_empty());
        assert!(nb.areas().iter().any(|a| a.id == 0x400));
    }

    #[test]
    fn the_gallery_grows_with_its_flag() {
        let nb = Notebook::open(0, 2, 0, bytes(&[(890, 1)]));
        let v = nb.view();
        assert_eq!(v.hots.len(), 7);
        assert_eq!(v.tiles.len(), 8);
        let nb = Notebook::open(0, 2, 0, bytes(&[(890, 1), (891, 1)]));
        let v = nb.view();
        assert_eq!(v.hots.len(), 15);
        assert!(v.tiles.is_empty());
        let mut nb = nb;
        nb.click(ID_CHIP + 7);
        assert_eq!(nb.viewer.as_deref(), Some("cipbg_03.akb"));
    }

    #[test]
    fn close_button_and_escape_end_the_book() {
        let mut nb = book(1, 0, 0);
        assert_eq!(nb.click_at(1200, 650), Event::Close);
        assert_eq!(nb.cancel(), Event::Close);
        assert_eq!(nb.close_at_once(), Event::Close);
    }

    #[test]
    fn page_parts_follow_flags() {
        // Chapter 2, first victim: the lower part shows with byte 829.
        let nb = Notebook::open(2, 1, 0, bytes(&[(825, 1)]));
        assert_eq!(nb.view().segs.len(), 1);
        let nb = Notebook::open(2, 1, 0, bytes(&[(825, 1), (829, 1)]));
        assert_eq!(nb.view().segs.len(), 2);
        assert!(nb.areas().iter().any(|a| a.id == 0x400));
    }
}

//! The mail forward screen of 景の海のアペイリア (`Game.1016`): a modal
//! list of the mails the player may send back, over the DNA PC
//! background. See `docs/games/apeiria.md`.

use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::Assets;
use crate::canvas::Canvas;

/// Sheet with the rows, check boxes and forward button.
pub const SHEET: &str = "dnapc_mailparts.akb";
/// Hit areas: ids 0 to 10 are the row slots, 20 the forward button.
pub const AREAS: &str = "mailselect.area";
pub const FORWARD_AREA: i32 = 20;

/// Byte variable that makes candidate `k` available.
pub const CANDIDATES: [usize; 11] = [
    1001, 1002, 1003, 1100, 1100, 1101, 1101, 1102, 1102, 1102, 1102,
];
/// Mode 1 offers only the first candidates.
const MODE1_COUNT: usize = 3;

const ROW_AT: (i32, i32) = (353, 95);
const ROW_SIZE: (u32, u32) = (501, 32);
const ROW_STEP: i32 = 32;
/// The sheet's look of a row under the pointer sits right of the plain one.
const ROW_HOVER_X: u32 = 501;
const BOX_AT: (i32, i32) = (860, 100);
const BOX_SRC: (u32, u32) = (1062, 0);
const BOX_SIZE: (u32, u32) = (24, 19);
const BUTTON_AT: (i32, i32) = (929, 389);
const BUTTON_SRC: (u32, u32) = (1002, 0);
const BUTTON_OFF_SRC: (u32, u32) = (1002, 180);
/// The active button under the pointer.
const BUTTON_HOVER_SRC: (u32, u32) = (1002, 60);
const BUTTON_SIZE: u32 = 60;

/// State of the screen, kept with the scene so saves keep it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct MailSelect {
    /// Set up by sub 0: 0 offers every mail, 1 the first three.
    pub mode: i32,
    /// The screen is up.
    pub shown: bool,
    /// Candidate indexes listed, top down.
    pub rows: Vec<usize>,
    /// Candidate checked.
    pub checked: Option<usize>,
    /// Place in the list of the row last clicked. The list drawn into the
    /// background later checks the candidate of this number.
    pub picked: Option<usize>,
    /// The forward button is active.
    pub forward: bool,
    /// Bytes 1 and 2: the mails whose click only checks the row.
    pub pair: [u8; 2],
    /// Area under the pointer: a row slot or [`FORWARD_AREA`].
    #[serde(skip)]
    pub hover: Option<i32>,
}

impl MailSelect {
    /// Opens the screen over the byte variables `bytes` (byte `i`).
    pub fn open(&mut self, bytes: impl Fn(usize) -> u8) {
        self.rows = self.listed(&bytes);
        self.picked = Some(bytes(0) as usize).filter(|&b| b != 255);
        self.checked = match bytes(0) {
            255 => None,
            b => self.rows.iter().copied().find(|&k| k == b as usize),
        };
        self.forward = self.checked.is_some();
        self.pair = [bytes(1), bytes(2)];
        self.hover = None;
        self.shown = true;
    }

    /// The candidates whose byte is set.
    fn listed(&self, bytes: &impl Fn(usize) -> u8) -> Vec<usize> {
        let n = if self.mode == 1 {
            MODE1_COUNT
        } else {
            CANDIDATES.len()
        };
        (0..n).filter(|&k| bytes(CANDIDATES[k]) != 0).collect()
    }

    /// What [`draw_list`] draws: the rows listed now and the candidate
    /// checked.
    pub fn list(&self, bytes: impl Fn(usize) -> u8) -> (Vec<usize>, Option<usize>) {
        (self.listed(&bytes), self.picked)
    }

    /// Clicks listed row `v`: the result when that ends the screen.
    pub fn click_row(&mut self, v: usize) -> Option<i32> {
        let k = *self.rows.get(v)?;
        if self.checked == Some(k) {
            self.checked = None;
            self.forward = false;
            self.picked = None;
            return None;
        }
        self.picked = Some(v);
        let n = (k + 1) as u8;
        if self.mode == 1 || self.pair.contains(&n) {
            self.checked = Some(k);
            self.forward = true;
            None
        } else {
            Some(k as i32 + 1)
        }
    }

    /// Presses the forward button: the result when it ends the screen.
    pub fn click_forward(&mut self) -> Option<i32> {
        self.checked.filter(|_| self.forward).map(|k| k as i32 + 1)
    }

    /// Left click at (`x`, `y`) against the screen's areas: a row slot
    /// clicks the listed row it stands for (slots past the listed rows do
    /// nothing), the forward button presses forward while it is active.
    /// The result when the click ends the screen.
    pub fn click_at(&mut self, areas: &[silky_format::area::Area], x: i32, y: i32) -> Option<i32> {
        let id = areas.iter().find(|a| a.contains(x, y))?.id;
        if id == FORWARD_AREA {
            self.click_forward()
        } else {
            self.click_row(usize::try_from(id).ok()?)
        }
    }

    /// Moves the pointer to (`x`, `y`): whether the area under it changed.
    /// Slots past the listed rows and the forward button while it is off
    /// have no look of their own, but still count as the area.
    pub fn hover_at(&mut self, areas: &[silky_format::area::Area], x: i32, y: i32) -> bool {
        let id = areas.iter().find(|a| a.contains(x, y)).map(|a| a.id);
        std::mem::replace(&mut self.hover, id) != id
    }

    /// Clicks listed row `v`, then forward if it became active; what a
    /// selection answer stands for.
    pub fn answer(&mut self, v: usize) -> i32 {
        self.click_row(v)
            .or_else(|| self.click_forward())
            .unwrap_or(-1)
    }

    /// Labels of the listed rows for a selection.
    pub fn labels(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|&k| CANDIDATES[k].to_string())
            .collect()
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets) -> crate::Result<()> {
        if !self.shown {
            return Ok(());
        }
        let sheet = assets.image(SHEET)?;
        let hover = self.hover.and_then(|h| usize::try_from(h).ok());
        draw_rows(canvas, &sheet, &self.rows, self.checked, hover);
        let (sx, sy) = if self.forward && self.hover == Some(FORWARD_AREA) {
            BUTTON_HOVER_SRC
        } else if self.forward {
            BUTTON_SRC
        } else {
            BUTTON_OFF_SRC
        };
        let src = (sx, sy, BUTTON_SIZE, BUTTON_SIZE);
        canvas.draw_part(&sheet, src, BUTTON_AT.0, BUTTON_AT.1, false, 255);
        Ok(())
    }
}

/// Draws the listed rows and their check boxes, `hover` the row under the
/// pointer.
fn draw_rows(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    rows: &[usize],
    checked: Option<usize>,
    hover: Option<usize>,
) {
    for (v, &k) in rows.iter().enumerate() {
        let y = ROW_STEP * v as i32;
        let x = if hover == Some(v) { ROW_HOVER_X } else { 0 };
        let src = (x, ROW_STEP as u32 * k as u32, ROW_SIZE.0, ROW_SIZE.1);
        canvas.draw_part(sheet, src, ROW_AT.0, ROW_AT.1 + y, false, 255);
        let (bx, by) = BOX_SRC;
        let on = if checked == Some(k) { BOX_SIZE.1 } else { 0 };
        let src = (bx, by + on, BOX_SIZE.0, BOX_SIZE.1);
        canvas.draw_part(sheet, src, BOX_AT.0, BOX_AT.1 + y, false, 255);
    }
}

/// The rows and the forward button, off, as drawn into the background.
pub fn draw_list(
    canvas: &mut Canvas,
    assets: &mut Assets,
    rows: &[usize],
    checked: Option<usize>,
) -> crate::Result<()> {
    let sheet = assets.image(SHEET)?;
    draw_rows(canvas, &sheet, rows, checked, None);
    let (sx, sy) = BUTTON_OFF_SRC;
    let src = (sx, sy, BUTTON_SIZE, BUTTON_SIZE);
    canvas.draw_part(&sheet, src, BUTTON_AT.0, BUTTON_AT.1, false, 255);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use silky_format::area::Area;

    fn areas() -> Vec<Area> {
        let mut v: Vec<Area> = (0..11)
            .map(|k| Area {
                id: k,
                left: 353,
                top: 95 + 32 * k,
                right: 854,
                bottom: 127 + 32 * k,
            })
            .collect();
        v.push(Area {
            id: FORWARD_AREA,
            left: 929,
            top: 389,
            right: 989,
            bottom: 449,
        });
        v
    }

    #[test]
    fn hit_test_maps_slots_to_listed_rows() {
        let b = [(0, 255), (1, 3), (2, 4), (1003, 1), (1100, 1)];
        let mut m = MailSelect::default();
        m.open(bytes(&b));
        assert_eq!(m.rows, vec![2, 3, 4]);
        // slot 1 (y 127..159) is the second listed row, a pair mail.
        assert_eq!(m.click_at(&areas(), 400, 130), None);
        assert_eq!(m.checked, Some(3));
        assert!(m.forward);
    }

    #[test]
    fn hit_test_ignores_slots_past_rows_and_inactive_forward() {
        let b = [(0, 255), (1, 3), (1003, 1)];
        let mut m = MailSelect::default();
        m.open(bytes(&b));
        assert_eq!(m.click_at(&areas(), 400, 130), None);
        assert_eq!(m.checked, None);
        assert_eq!(m.click_at(&areas(), 950, 400), None);
        assert_eq!(m.click_at(&areas(), 10, 10), None);
        // active forward ends it.
        m.click_at(&areas(), 400, 100);
        assert_eq!(m.click_at(&areas(), 950, 400), Some(3));
    }

    #[test]
    fn hover_tracks_the_area_under_the_pointer() {
        let mut m = MailSelect::default();
        assert!(m.hover_at(&areas(), 400, 130));
        assert_eq!(m.hover, Some(1));
        assert!(!m.hover_at(&areas(), 410, 140));
        assert!(m.hover_at(&areas(), 950, 400));
        assert_eq!(m.hover, Some(FORWARD_AREA));
        assert!(m.hover_at(&areas(), 10, 10));
        assert_eq!(m.hover, None);
    }

    fn bytes(set: &[(usize, u8)]) -> impl Fn(usize) -> u8 + '_ {
        move |i| set.iter().find(|s| s.0 == i).map_or(0, |s| s.1)
    }

    #[test]
    fn lists_set_rows_and_forwards() {
        let b = [(0, 255), (1, 3), (1003, 1), (1100, 1)];
        let mut s = MailSelect::default();
        s.open(bytes(&b));
        assert_eq!(s.rows, vec![2, 3, 4]);
        assert_eq!(s.checked, None);
        assert_eq!(s.click_row(0), None);
        assert!(s.forward);
        assert_eq!(s.click_forward(), Some(3));
        assert_eq!(s.click_row(0), None);
        assert!(!s.forward);
        // Not one of the pair: ends at once.
        assert_eq!(s.click_row(1), Some(4));
        assert_eq!(s.answer(0), 3);
    }

    #[test]
    fn list_drawn_later_checks_the_place_clicked() {
        let b = [(0, 255), (1002, 1), (1100, 1)];
        let mut s = MailSelect::default();
        s.open(bytes(&b));
        assert_eq!(s.list(bytes(&b)), (vec![1, 3, 4], None));
        // The second row ends the screen; candidate 1 gets the check.
        assert_eq!(s.click_row(1), Some(4));
        assert_eq!(s.list(bytes(&b)), (vec![1, 3, 4], Some(1)));
    }

    #[test]
    fn mode_one_checks_and_lists_three() {
        let b = [(0, 255), (1002, 1), (1100, 1)];
        let mut s = MailSelect {
            mode: 1,
            ..Default::default()
        };
        s.open(bytes(&b));
        assert_eq!(s.rows, vec![1]);
        assert_eq!(s.click_row(0), None);
        assert_eq!(s.click_forward(), Some(2));
    }
}

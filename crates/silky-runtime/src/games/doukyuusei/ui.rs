//! 同級生 Remake: its title menu sheet.

use silky_format::area::{self};

use crate::assets::Assets;
use crate::ui::{bar, title, Button, Layout, SheetTitle, TitleCell, Ui};
use crate::Result;

impl SheetTitle {
    /// 同級生 Remake: `title_p_<lang>.akb` holds 494 x 78 cells, three to
    /// a row, four state rows (312 pixels) per block, in `title.area`
    /// order; the extras are a fourth column from x = 1482 (615 wide;
    /// music 655) and a fifth from 2097 for the hidden entry and back.
    /// Checked under Wine (English).
    pub(crate) fn load_doukyuusei(assets: &Assets) -> Result<Self> {
        let main_areas = area::parse(&assets.data("title.area")?)?;
        let extra_areas = area::parse(&assets.data("title2.area")?)?;
        const MAIN: [usize; 6] = [
            title::NEW_GAME,
            // "Continue" opens the load screen.
            title::LOAD,
            title::QUICK_LOAD,
            title::SETTINGS,
            title::EXTRAS,
            title::QUIT,
        ];
        let main = main_areas
            .iter()
            .filter(|a| (0..6).contains(&a.id))
            .map(|a| {
                let i = a.id as u32;
                let src = (494 * (i % 3), 312 * (i / 3));
                TitleCell::on_area(Some(MAIN[a.id as usize]), *a, src, 78)
            })
            .collect();
        const EXTRAS: [(usize, (u32, u32)); 5] = [
            (title::CG_MODE, (1482, 0)),
            (title::SCENE_MODE, (1482, 312)),
            (title::MUSIC_MODE, (1482, 624)),
            (title::VIEWER, (2097, 0)),
            (title::BACK, (2097, 312)),
        ];
        let extras = extra_areas
            .iter()
            .filter_map(|a| {
                let &(entry, cell) = EXTRAS.get(usize::try_from(a.id).ok()?)?;
                Some(TitleCell::on_area(Some(entry), *a, cell, 78))
            })
            .collect();
        Ok(Self {
            main,
            extras,
            sheet: "title_p.akb",
            localized: true,
            unlocks: &[],
            result: None,
            fade_ms: 0,
        })
    }
}

impl Layout {
    /// What the arrow keys of a 同級生 Remake selection work from; none
    /// when the game has no such selection up.
    pub fn douk_key_state(&self, ui: &Ui) -> Option<crate::games::doukyuusei::keys::State> {
        use crate::games::doukyuusei::keys::{Hover, State};
        use crate::games::doukyuusei::menu::BUTTONS;
        use crate::games::doukyuusei::select::{self, NEXT, PREV};
        self.douk.as_ref()?;
        if ui.choices.is_empty() {
            return None;
        }
        let count = ui.choices.len();
        let page = ui.choice_page.min(select::last_page(count));
        let range = select::page_range(count, page);
        let (mut focus, mut hover) = (-1, Hover::None);
        match ui.hover {
            Some(Button::Choice(i)) if range.contains(&i) => focus = (i - range.start) as i32,
            Some(Button::ChoicePage(PREV)) => focus = 4,
            Some(Button::ChoicePage(NEXT)) => focus = 5,
            Some(Button::Bar(id)) => {
                if let Some(k) = Self::douk_bottom_id(id) {
                    hover = Hover::Bottom(k);
                } else if let Some(k) = BUTTONS.iter().position(|&b| b == id) {
                    hover = Hover::Menu(k as i32);
                }
            }
            _ => {}
        }
        let mut hidden = [false; 7];
        for (h, &id) in hidden.iter_mut().zip(BUTTONS.iter()) {
            *h = douk_menu_hidden(ui, id);
        }
        Some(State {
            focus,
            hover,
            bars: range.len() as i32,
            page,
            last_page: select::last_page(count),
            menu_open: ui.side_menu,
            hidden,
        })
    }

    /// Whether (x, y) is on a button of 同級生 Remake's menu, shown or not.
    pub(crate) fn douk_on_menu(&self, ui: &Ui, x: i32, y: i32) -> bool {
        let menu = self.douk.as_ref().and_then(|d| d.menu.as_ref());
        ui.plate_up() && menu.is_some_and(|m| m.hit(ui.side_menu, x, y).is_some())
    }

    /// `mes_o.area` id of a message window button of 同級生 Remake.
    pub(crate) fn douk_bottom_id(id: i32) -> Option<i32> {
        Some(match id {
            bar::SKIP => 0,
            bar::SKIP_ALL => 1,
            bar::AUTO => 2,
            bar::QUICK_SAVE => 3,
            bar::QUICK_LOAD => 4,
            bar::VOICE => 5,
            bar::HIDE => 6,
            _ => return None,
        })
    }

    /// Where the pointer goes for a key target of a 同級生 Remake
    /// selection, if the element is there: the bars and arrows that are
    /// shown, the bottom buttons drawn during a selection (not voice and
    /// close, which go with the window) and the menu buttons that show.
    pub fn douk_key_point(
        &self,
        ui: &Ui,
        t: crate::games::doukyuusei::keys::Target,
    ) -> Option<(i32, i32)> {
        use crate::games::doukyuusei::keys::{Target, MENU_POINTS};
        use crate::games::doukyuusei::menu::BUTTONS;
        use crate::games::doukyuusei::select::{self, Bars, Hit};
        let d = self.douk.as_ref()?;
        let count = ui.choices.len();
        let bars = Bars::on_page(&ui.choices, ui.choice_page);
        match t {
            Target::Bar(i) => {
                let i = bars.range.start + usize::try_from(i).ok()?;
                bars.range.contains(&i).then(|| bars.centre(Hit::Bar(i)))
            }
            Target::Prev => select::prev_shown(count, bars.page).then(|| bars.centre(Hit::Prev)),
            Target::Next => select::next_shown(count, bars.page).then(|| bars.centre(Hit::Next)),
            Target::Bottom(k) => {
                let id = d
                    .buttons
                    .iter()
                    .map(|b| b.0)
                    .find(|&id| Self::douk_bottom_id(id) == Some(k))?;
                if matches!(id, bar::VOICE | bar::HIDE) {
                    return None;
                }
                let a = d.buttons.iter().find(|b| b.0 == id)?.1;
                Some(((a.left + a.right) / 2, (a.top + a.bottom) / 2))
            }
            Target::Menu(k) => {
                let k = usize::try_from(k).ok()?;
                d.menu.as_ref()?;
                let id = *BUTTONS.get(k)?;
                let shown = ui.plate_up() && (k == 0 || ui.side_menu) && !douk_menu_hidden(ui, id);
                shown.then(|| MENU_POINTS[k])
            }
        }
    }
}

/// Whether a button of 同級生 Remake's menu is left out: the map jump
/// shows only on the walking maps, the backlog only with a log, and the
/// flag list button is hidden in the classic mode.
pub(crate) fn douk_menu_hidden(ui: &Ui, id: i32) -> bool {
    let walking = matches!(ui.panel, Some(crate::games::doukyuusei::Panel::Town));
    (id == bar::MAP && !walking)
        || (id == bar::BACKLOG && !ui.has_log)
        || (id == bar::SCHEDULE && ui.classic)
}

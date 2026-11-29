//! なないろリンカネーション: the title menu sheet.

use silky_format::area::{self, Area};

use crate::assets::Assets;
use crate::ui::{title, SheetTitle, TitleCell};
use crate::Result;

impl SheetTitle {
    /// なないろリンカネーション: `title.akb`, cells and places from the
    /// executable. The main entries sit on a 349 x 449 layer at (145, 255),
    /// the extras on a 352 x 209 layer at (144, 313), shown in turn; the
    /// round bonus button, at (467, 517), is the way to the extras and
    /// back. It has three state rows and shows pressed on the extras page.
    pub(crate) fn load_nanairo(assets: &Assets) -> Result<Self> {
        let main_areas = area::parse(&assets.data("title.area")?)?;
        let extra_areas = area::parse(&assets.data("title2.area")?)?;
        type Spec = (i32, usize, (i32, i32), (u32, u32), (u32, u32), u32);
        // Area id, entry, place, size, sheet cell, state row step.
        const MAIN: [Spec; 6] = [
            (
                0,
                title::NEW_GAME,
                (145 + 63, 255 + 75),
                (222, 72),
                (0, 0),
                72,
            ),
            (
                1,
                title::CONTINUE,
                (145, 255 + 150),
                (349, 73),
                (222, 0),
                73,
            ),
            (
                2,
                title::LOAD,
                (145 + 61, 255 + 225),
                (225, 72),
                (571, 0),
                72,
            ),
            (
                3,
                title::SETTINGS,
                (145 + 72, 255 + 300),
                (203, 74),
                (796, 0),
                74,
            ),
            (
                4,
                title::QUIT,
                (145 + 43, 255 + 375),
                (260, 73),
                (0, 292),
                73,
            ),
            (5, title::EXTRAS, (467, 517), (189, 189), (999, 0), 189),
        ];
        const EXTRAS: [Spec; 4] = [
            (
                256,
                title::CG_MODE,
                (144 + 75, 313),
                (203, 55),
                (450, 296),
                55,
            ),
            (
                257,
                title::SCENE_MODE,
                (144 + 47, 313 + 75),
                (258, 55),
                (653, 296),
                55,
            ),
            (
                258,
                title::MUSIC_MODE,
                (144, 313 + 150),
                (352, 59),
                (450, 516),
                59,
            ),
            (259, title::BACK, (467, 517), (189, 189), (999, 0), 189),
        ];
        let cells = |areas: &[Area], specs: &[Spec]| {
            specs
                .iter()
                .filter_map(|&(id, entry, dst, size, src, row)| {
                    let area = *areas.iter().find(|a| a.id == id)?;
                    let idle = if entry == title::BACK { 2 } else { 0 };
                    Some(TitleCell {
                        entry: Some(entry),
                        area,
                        src,
                        dst,
                        size,
                        row,
                        idle,
                    })
                })
                .collect()
        };
        Ok(Self {
            main: cells(&main_areas, &MAIN),
            extras: cells(&extra_areas, &EXTRAS),
            sheet: "title.akb",
            localized: false,
            unlocks: &title::NANAIRO_UNLOCK,
            result: None,
            fade_ms: 0,
        })
    }
}

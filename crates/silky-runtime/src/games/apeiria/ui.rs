//! Apeiria and Casablanca: the title menu sheet.

use silky_format::area::{self};

use crate::assets::Assets;
use crate::ui::{title, SheetTitle, TitleCell};
use crate::Result;

impl SheetTitle {
    pub(crate) fn load_apeiria(assets: &Assets) -> Result<Self> {
        let main_areas = area::parse(&assets.data("title.area")?)?;
        let extra_areas = area::parse(&assets.data("title2.area")?)?;
        // Area id, entry and sheet cell of each main entry; the bonus cell
        // is in the second block, 4 rows down.
        const MAIN: [(i32, usize, (u32, u32)); 6] = [
            (0, title::NEW_GAME, (0, 0)),
            (1, title::CONTINUE, (320, 0)),
            (2, title::LOAD, (160, 0)),
            (3, title::SETTINGS, (480, 0)),
            (4, title::EXTRAS, (0, 168)),
            (5, title::QUIT, (800, 0)),
        ];
        const EXTRAS: [(i32, usize, (u32, u32)); 4] = [
            (4, title::BACK, (0, 168)),
            (256, title::CG_MODE, (160, 168)),
            (257, title::SCENE_MODE, (320, 168)),
            (258, title::MUSIC_MODE, (480, 168)),
        ];
        let mut main = Vec::new();
        let mut extras = Vec::new();
        for (id, entry, cell) in MAIN {
            if let Some(a) = main_areas.iter().find(|a| a.id == id) {
                main.push(TitleCell::on_area(Some(entry), *a, cell, 42));
                // The extras page keeps the other main entries, disabled;
                // bonus stays live as the way back.
                if id != 4 {
                    extras.push(TitleCell::on_area(None, *a, cell, 42));
                }
            }
        }
        for (id, entry, cell) in EXTRAS {
            if let Some(a) = extra_areas.iter().find(|a| a.id == id) {
                extras.push(TitleCell::on_area(Some(entry), *a, cell, 42));
            }
        }
        Ok(Self {
            main,
            extras,
            sheet: "title_p.akb",
            localized: false,
            unlocks: &title::APEIRIA_UNLOCK,
            result: None,
            fade_ms: 0,
        })
    }
}

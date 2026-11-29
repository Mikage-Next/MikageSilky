//! The doujinshi game: the title menu sheet.

use silky_format::area::{self, Area};

use crate::assets::Assets;
use crate::ui::{SheetTitle, TitleCell};
use crate::Result;

impl SheetTitle {
    /// 先輩が私の妄想にドージンする: cells of `title_p.akb` laid over the
    /// click areas of `title.area` and `title2.area` (see
    /// [`crate::games::doujin::title`]).
    pub(crate) fn load_doujin(assets: &Assets) -> Result<Self> {
        use crate::games::doujin::title as d;
        let main_areas = area::parse(&assets.data("title.area")?)?;
        let extra_areas = area::parse(&assets.data("title2.area")?)?;
        let cells = |areas: &[Area], specs: &[d::Spec]| {
            specs
                .iter()
                .filter_map(|&(id, entry, src, width)| {
                    let area = *areas.iter().find(|a| a.id == id)?;
                    Some(TitleCell {
                        entry: Some(entry),
                        area,
                        src,
                        dst: (area.left, area.top),
                        size: (width, d::ROW),
                        row: d::ROW,
                        idle: 0,
                    })
                })
                .collect()
        };
        Ok(Self {
            main: cells(&main_areas, &d::MAIN),
            extras: cells(&extra_areas, &d::EXTRAS),
            sheet: "title_p.akb",
            localized: true,
            unlocks: &d::UNLOCKS,
            result: Some(d::result),
            fade_ms: d::FADE_MS,
        })
    }
}

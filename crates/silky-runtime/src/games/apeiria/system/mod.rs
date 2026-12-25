//! The system screens of 景の海のアペイリア's family (言の葉舞い散る夏の風鈴
//! is built from the same source): settings, sound, save, load, the save
//! note and the backlog, full screen and window. What differs by game is in
//! [`tables`].
//!
//! Settings, sound, save and load share one frame with a menu column at the
//! left (see [`menu`]); the backlog has no column.

pub mod backlog;
pub mod config;
pub mod menu;
pub mod saveload;
pub mod savenote;
pub(crate) mod session;
pub mod sound;
pub mod tables;

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::screens::area_file;
use crate::text::TextRenderer;
use crate::ui::{Button, Ui};
pub use tables::Tables;

/// Ids of the menu column (all four pages have them).
pub mod menu_ids {
    pub const CONFIG: i32 = 3840;
    pub const SOUND: i32 = 3841;
    pub const SAVE: i32 = 3842;
    pub const LOAD: i32 = 3843;
    pub const LOG: i32 = 3844;
    pub const RESET: i32 = 3845;
    pub const TITLE: i32 = 3846;
    pub const BACK: i32 = 3847;
    /// The strip of バタフライシーカー has two more.
    pub const QUIT: i32 = 3848;
    pub const NOTEBOOK: i32 = 3849;
}

/// Ids of the scroll bar of the settings and sound pages.
pub mod scroll_ids {
    pub const UP: i32 = 3072;
    pub const DOWN: i32 = 3073;
    pub const TRACK: i32 = 3074;
}

/// A page of the menu frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Config,
    Sound,
    Save,
    Load,
    /// 缶詰少女ノ終末世界's backlog, a page like the others.
    Log,
}

impl Page {
    pub fn settings(self) -> bool {
        matches!(self, Page::Config | Page::Sound)
    }
}

/// The transitions take 12 passes of 16 ms.
pub const PASS_MS: u64 = 16;
pub const PASSES: u64 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimKind {
    /// The frame, buttons and content come in.
    Open,
    /// The reverse; the screen is gone at the end.
    Close,
    /// The content fades out, then the next page's fades in.
    Switch { to: Page },
}

#[derive(Debug, Clone, Copy)]
pub struct Anim {
    pub kind: AnimKind,
    pub start: u64,
}

impl Anim {
    pub fn length(&self) -> u64 {
        match self.kind {
            AnimKind::Switch { .. } => 2 * PASSES,
            _ => PASSES,
        }
    }

    pub fn passes(&self, clock: u64) -> u64 {
        (clock.saturating_sub(self.start) / PASS_MS).min(self.length())
    }

    pub fn done(&self, clock: u64) -> bool {
        self.passes(clock) >= self.length()
    }
}

/// The settings, sound, save or load page that is up.
pub struct MenuScreen {
    pub page: Page,
    pub grid: saveload::Grid,
    pub opened: u64,
    /// Scroll of the settings or sound page in pixels.
    pub scroll: i32,
    /// First row of the save or load list.
    pub top: usize,
    pub delete_mode: bool,
    /// Opened from the title menu.
    pub from_title: bool,
    /// Control held down with the pointer: a slider or a scroll track.
    pub dragging: Option<i32>,
    /// How far the pointer is from the middle of the held thumb.
    pub grip: i32,
    /// The change of page under way takes the frame out and in too.
    pub frame_moves: bool,
    pub records: saveload::Records,
    pub anim: Option<Anim>,
    /// What only 缶詰少女ノ終末世界's pages keep.
    pub(crate) kn: crate::games::kanoseka::system::State,
}

impl MenuScreen {
    pub fn new(page: Page, grid: saveload::Grid, clock: u64, from_title: bool) -> Self {
        Self {
            page,
            grid,
            opened: clock,
            scroll: 0,
            top: 0,
            delete_mode: false,
            from_title,
            dragging: None,
            grip: 0,
            frame_moves: false,
            records: Default::default(),
            kn: Default::default(),
            anim: Some(Anim {
                kind: AnimKind::Open,
                start: clock,
            }),
        }
    }
}

/// How far back the strip layout's backlog goes.
pub const STRIP_LOG: usize = 68;

/// The backlog that is up.
pub struct LogScreen {
    /// Drawn on the strip layout.
    pub strip: bool,
    /// Messages on screen.
    pub rows: usize,
    /// The window over the game picture, else the full screen.
    pub window: bool,
    /// How far back from the newest message.
    pub back: usize,
    /// The window backlog is put away until a click.
    pub hidden: bool,
    /// When the screen came up.
    pub opened: u64,
    /// The track is held.
    pub dragging: bool,
    /// The entry whose voice was last started here.
    pub playing: Option<usize>,
}

impl LogScreen {
    pub fn new(window: bool, strip: bool, clock: u64) -> Self {
        let rows = match (window, strip) {
            (true, _) => 1,
            (false, true) => 4,
            (false, false) => backlog::ROWS,
        };
        Self {
            strip,
            rows,
            window,
            back: 0,
            hidden: false,
            opened: clock,
            dragging: false,
            playing: None,
        }
    }

    /// The furthest back a log of `len` messages goes. The strip layout
    /// scrolls past a short one, to empty rows.
    pub fn max_back(&self, len: usize) -> usize {
        match self.strip {
            true => STRIP_LOG,
            false => backlog::max_back(self.rows, len),
        }
    }
}

/// The layouts of the screens.
pub struct System {
    pub tables: &'static Tables,
    pub(crate) config: Vec<Area>,
    pub(crate) sound: Vec<Area>,
    /// The sound page without the hidden character.
    pub(crate) sound_short: Vec<Area>,
    pub(crate) save_load: Vec<Area>,
    pub(crate) backlog: Vec<Area>,
    pub(crate) window_log: Vec<Area>,
}

impl System {
    /// `None` for a game whose screens this module does not draw.
    pub fn load(assets: &Assets) -> Option<Self> {
        let tables = Tables::of(assets.game().title)?;
        if tables.strip() {
            return Some(crate::games::butterflyseeker::system::load(assets, tables));
        }
        let config = area_file(assets, "config00.area");
        let sound = area_file(assets, "config01.area");
        let short = area_file(assets, "config01_02.area");
        Some(Self {
            tables,
            config,
            sound_short: if short.is_empty() {
                sound.clone()
            } else {
                short
            },
            sound,
            save_load: area_file(assets, "saveload.area"),
            backlog: area_file(assets, "backlog00.area"),
            window_log: area_file(assets, "backlogwnd.area"),
        })
    }

    /// The controls of a page; `hidden_voice_shown` says whether the sound
    /// page has its full list.
    pub fn areas(&self, page: Page, hidden_voice_shown: bool) -> &[Area] {
        match page {
            Page::Config => &self.config,
            Page::Sound if hidden_voice_shown => &self.sound,
            Page::Sound => &self.sound_short,
            Page::Save | Page::Load => &self.save_load,
            Page::Log => &self.backlog,
        }
    }
}

/// Copies a cell of a sheet.
pub(crate) fn cell(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    part: (u32, u32, u32, u32),
    x: i32,
    y: i32,
) {
    if part.2 > 0 && part.3 > 0 {
        canvas.draw_part(sheet, part, x, y, false, 255);
    }
}

/// A line as the program letters it: full-width characters `size` apart,
/// the letters 4 pixels smaller, bold with a black edge.
pub(crate) fn letters(
    tr: &TextRenderer,
    canvas: &mut Canvas,
    line: &str,
    (x, base): (f32, f32),
    size: f32,
    colour: [u8; 4],
) {
    let glyph = size - 4.0;
    tr.with_fixed_cells(size / glyph, |tr| {
        tr.draw_bold_outlined(canvas, line, x, base, glyph, colour)
    });
}

/// The sheet row of a button: 0 normal, 1 pointer on it, 2 pressed or
/// chosen, 3 disabled.
pub(crate) fn button_row(ui: &Ui, id: i32, enabled: bool, chosen: bool) -> u32 {
    ui.state(Button::Screen(id), enabled, chosen) as u32
}

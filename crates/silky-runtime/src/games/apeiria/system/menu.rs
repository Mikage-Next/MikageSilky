//! The frame of the settings, sound, save and load pages: the eight
//! buttons of the column at the left, the strip at the bottom and the help
//! line in it.

use std::sync::Arc;

use silky_format::akb::Image;

use super::{button_row, cell, letters, menu_ids, Page};
use crate::render::Canvas;
use crate::text::TextRenderer;
use crate::ui::Ui;

/// A menu button: 241 x 82, four to a row of the sheet, one row per state.
const SIZE: (u32, u32) = (241, 82);
/// Left edge, and the tops of the eight buttons.
pub const LEFT: i32 = 16;
pub const TOPS: [i32; 8] = [15, 95, 175, 255, 335, 447, 527, 607];
/// The buttons come in from here.
const SLIDE_FROM: i32 = -241;
/// The strip at the bottom ("Info:"), part of the background picture.
pub const STRIP: (u32, u32, u32, u32) = (0, 695, 1280, 25);
/// The help line in the strip: left and baseline, and its size.
const HELP: (f32, f32) = (632.0, 713.0);
pub const HELP_SIZE: f32 = 16.0;
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// What greys the buttons out.
#[derive(Debug, Clone, Copy)]
pub struct Gate {
    /// The game can be saved now.
    pub can_save: bool,
    pub has_saves: bool,
    pub has_log: bool,
    pub from_title: bool,
    /// バタフライシーカー: the player has the notebook.
    pub notebook: bool,
}

impl Gate {
    pub fn enabled(&self, id: i32) -> bool {
        match id {
            menu_ids::SAVE => self.can_save,
            menu_ids::LOAD => self.has_saves,
            menu_ids::LOG => self.has_log,
            menu_ids::TITLE => !self.from_title,
            menu_ids::NOTEBOOK => self.notebook,
            _ => true,
        }
    }
}

/// The button of the page shown.
pub fn page_id(page: Page) -> i32 {
    match page {
        Page::Config => menu_ids::CONFIG,
        Page::Sound => menu_ids::SOUND,
        Page::Save => menu_ids::SAVE,
        Page::Load => menu_ids::LOAD,
        Page::Log => menu_ids::LOG,
    }
}

/// The page a button leads to.
pub fn page_of(id: i32) -> Option<Page> {
    Some(match id {
        menu_ids::CONFIG => Page::Config,
        menu_ids::SOUND => Page::Sound,
        menu_ids::SAVE => Page::Save,
        menu_ids::LOAD => Page::Load,
        _ => return None,
    })
}

/// Draws the column. The reset button is on the settings and sound pages
/// only. `slide` is how far the buttons have come in, 0 to 1.
pub(crate) fn draw(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    ui: &Ui,
    page: Page,
    gate: Gate,
    slide: f32,
) {
    let x = SLIDE_FROM + ((LEFT - SLIDE_FROM) as f32 * slide) as i32;
    for (k, &y) in TOPS.iter().enumerate() {
        let id = menu_ids::CONFIG + k as i32;
        if id == menu_ids::RESET && !page.settings() {
            continue;
        }
        let row = button_row(ui, id, gate.enabled(id), id == page_id(page));
        let (w, h) = SIZE;
        let src = (w * (k as u32 % 4), (row + 4 * (k as u32 / 4)) * h, w, h);
        cell(canvas, sheet, src, x, y);
    }
}

/// The strip goes over whatever scrolled under it.
pub(crate) fn draw_strip(canvas: &mut Canvas, background: &Arc<Image>) {
    cell(canvas, background, STRIP, STRIP.0 as i32, STRIP.1 as i32);
}

pub(crate) fn draw_help(tr: &TextRenderer, canvas: &mut Canvas, line: &str) {
    letters(tr, canvas, line, HELP, HELP_SIZE, WHITE);
}

/// The help line of a button of the column.
pub fn help(id: i32, page: Page) -> Option<&'static str> {
    Some(match id {
        menu_ids::CONFIG => "環境設定を開きます",
        menu_ids::SOUND => "サウンド設定を開きます",
        menu_ids::SAVE => "セーブ画面を開きます",
        menu_ids::LOAD => "ロード画面を開きます",
        menu_ids::LOG => "履歴画面を開きます",
        menu_ids::RESET => "初期状態に戻す",
        menu_ids::TITLE => "タイトル画面に戻ります",
        menu_ids::BACK => match page {
            Page::Config => "環境設定画面から抜けます",
            Page::Sound => "サウンド設定画面から抜けます",
            Page::Save => "セーブ画面から抜けます",
            Page::Load => "ロード画面から抜けます",
            Page::Log => "履歴画面から抜けます",
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_grey_by_what_the_game_allows() {
        let g = Gate {
            can_save: false,
            has_saves: false,
            has_log: true,
            from_title: true,
            notebook: false,
        };
        for id in [menu_ids::SAVE, menu_ids::LOAD, menu_ids::TITLE] {
            assert!(!g.enabled(id), "{id}");
        }
        for id in [menu_ids::CONFIG, menu_ids::LOG, menu_ids::BACK] {
            assert!(g.enabled(id), "{id}");
        }
    }
}

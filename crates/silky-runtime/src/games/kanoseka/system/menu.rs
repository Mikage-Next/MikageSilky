//! The bar of buttons along the bottom, the strip with the help line in it
//! and the black strip at the top, on every page.

use std::sync::Arc;

use silky_format::akb::Image;

use crate::canvas::Canvas;
use crate::games::apeiria::system::menu::Gate;
use crate::games::apeiria::system::{button_row, cell, letters, Page};
use crate::text::TextRenderer;
use crate::ui::Ui;

pub mod ids {
    pub const CONFIG: i32 = 3840;
    pub const SOUND: i32 = 3841;
    pub const LOG: i32 = 3842;
    pub const SAVE: i32 = 3843;
    pub const LOAD: i32 = 3844;
    pub const RESET: i32 = 3845;
    pub const BACK: i32 = 3847;
    pub const TITLE: i32 = 3848;
    pub const QUIT: i32 = 3849;
}

/// The buttons: id, left, and column of the sheet.
const BUTTONS: [(i32, i32, u32); 9] = [
    (ids::CONFIG, 44, 0),
    (ids::SOUND, 104, 1),
    (ids::LOG, 164, 2),
    (ids::SAVE, 224, 3),
    (ids::LOAD, 284, 4),
    (ids::RESET, 1011, 5),
    (ids::BACK, 1071, 7),
    (ids::TITLE, 1131, 6),
    (ids::QUIT, 1191, 8),
];
const BUTTON: (u32, u32) = (46, 56);
/// Where the buttons and the bar are once in, and they come in from the
/// bottom edge.
pub const BUTTON_Y: i32 = 663;
const BAR_Y: i32 = 672;
const BAR: (u32, u32) = (1280, 48);
const BELOW: i32 = 720;
/// The strip with "Information" in it.
const STRIP: (u32, u32) = (512, 24);
const STRIP_AT: (i32, i32) = (354, 691);
/// The help line: left and baseline, and the size of its cells.
const HELP: (f32, f32) = (432.0, 707.0);
const HELP_SIZE: f32 = 16.0;
/// The black strip at the top, which comes down from above the screen.
const TOP_STRIP: u32 = 11;

/// Where a page's sheet has the buttons, the bar and the strip.
pub struct Art {
    pub sheet: &'static str,
    buttons: (u32, u32),
    bar: (u32, u32),
    strip: (u32, u32),
}

pub fn art(page: Page) -> Art {
    let (sheet, buttons, bar, strip) = match page {
        Page::Config => ("config_p.akb", (833, 0), (0, 330), (415, 306)),
        Page::Sound => ("sound_p.akb", (631, 0), (0, 224), (0, 200)),
        Page::Log => ("log_p.akb", (496, 0), (0, 558), (0, 618)),
        Page::Save | Page::Load => ("save_p.akb", (824, 586), (412, 889), (824, 810)),
    };
    Art {
        sheet,
        buttons,
        bar,
        strip,
    }
}

/// The button of the page shown.
pub fn page_id(page: Page) -> i32 {
    match page {
        Page::Config => ids::CONFIG,
        Page::Sound => ids::SOUND,
        Page::Log => ids::LOG,
        Page::Save => ids::SAVE,
        Page::Load => ids::LOAD,
    }
}

/// The page a button leads to.
pub fn page_of(id: i32) -> Option<Page> {
    Some(match id {
        ids::CONFIG => Page::Config,
        ids::SOUND => Page::Sound,
        ids::LOG => Page::Log,
        ids::SAVE => Page::Save,
        ids::LOAD => Page::Load,
        _ => return None,
    })
}

/// Whether button `id` takes a click on `page`.
pub fn enabled(gate: Gate, page: Page, id: i32) -> bool {
    match id {
        ids::SAVE => gate.can_save,
        ids::LOAD => gate.has_saves,
        ids::LOG => gate.has_log,
        ids::TITLE => !gate.from_title,
        ids::RESET => matches!(page, Page::Config | Page::Sound),
        _ => true,
    }
}

/// A height `p` of the way in from the bottom edge to `to`.
pub fn rise(to: i32, p: f32) -> i32 {
    BELOW - ((BELOW - to) as f32 * p) as i32
}

/// How the bar stands: how far it and its buttons are in, and the reset
/// button (which only the settings pages have), each 0 to 1.
#[derive(Debug, Clone, Copy)]
pub struct In {
    pub bar: f32,
    pub reset: f32,
}

/// Draws the bar, its buttons and the strip.
pub(crate) fn draw(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    ui: &Ui,
    page: Page,
    gate: Gate,
    at: In,
) {
    let a = art(page);
    cell(
        canvas,
        sheet,
        (a.bar.0, a.bar.1, BAR.0, BAR.1),
        0,
        rise(BAR_Y, at.bar),
    );
    for (id, x, column) in BUTTONS {
        let y = match id {
            ids::RESET if at.reset <= 0.0 => continue,
            ids::RESET => rise(BUTTON_Y, at.reset.min(at.bar)),
            _ => rise(BUTTON_Y, at.bar),
        };
        let on = id == ids::RESET || enabled(gate, page, id);
        let state = button_row(ui, id, on, id == page_id(page));
        let (w, h) = BUTTON;
        let src = (a.buttons.0 + w * column, a.buttons.1 + h * state, w, h);
        cell(canvas, sheet, src, x, y);
    }
    let alpha = (at.bar.clamp(0.0, 1.0) * 255.0) as u8;
    canvas.draw_part(
        sheet,
        (a.strip.0, a.strip.1, STRIP.0, STRIP.1),
        STRIP_AT.0,
        STRIP_AT.1,
        false,
        alpha,
    );
}

/// The black strip at the top, `p` of the way down.
pub(crate) fn top_strip(canvas: &mut Canvas, p: f32) {
    let y = -(TOP_STRIP as i32) + (TOP_STRIP as f32 * p) as i32;
    canvas.fill(0, y, canvas.width, TOP_STRIP, [0, 0, 0, 255]);
}

pub(crate) fn help_line(tr: &TextRenderer, canvas: &mut Canvas, line: &str) {
    letters(tr, canvas, line, HELP, HELP_SIZE, [255; 4]);
}

/// The help line of a button of the bar.
pub fn help(id: i32, page: Page) -> Option<&'static str> {
    Some(match id {
        ids::CONFIG => "環境設定を開きます",
        ids::SOUND => "サウンド設定を開きます",
        ids::LOG => "履歴画面を開きます",
        ids::SAVE => "セーブ画面を開きます",
        ids::LOAD => "ロード画面を開きます",
        ids::RESET => "初期状態に戻す",
        ids::BACK => match page {
            Page::Config => "環境設定画面から抜けます",
            Page::Sound => "サウンド設定画面から抜けます",
            Page::Log => "履歴画面から抜けます",
            Page::Save => "セーブ画面から抜けます",
            Page::Load => "ロード画面から抜けます",
        },
        ids::TITLE => "タイトル画面に戻ります",
        ids::QUIT => "ゲームを終了します",
        _ => return None,
    })
}

/// The line left from the title's buttons when the settings are opened
/// there.
pub const TITLE_HELP: &str = "捜査手帳を開きます";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_comes_up_from_the_bottom() {
        assert_eq!((rise(BAR_Y, 0.0), rise(BAR_Y, 1.0)), (720, 672));
        assert_eq!(rise(BUTTON_Y, 0.5), 692);
    }
}

//! バタフライシーカー's settings, sound, save, load and backlog screens.
//!
//! They come from the source of 景の海のアペイリア's family, and what the
//! controls do is there ([`crate::games::apeiria::system`]). The looks are
//! this game's own: every page, both backlogs too, lies between two black
//! strips, and the lower one has the buttons and the help line.

pub mod backlog;
pub mod config;
pub mod dialog;
pub mod saveload;
pub(crate) mod session;
pub mod sound;

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::apeiria::system::menu::Gate;
use crate::games::apeiria::system::{
    button_row, cell, letters, menu_ids, scroll_ids, sound as family_sound, Page, System, Tables,
};
use crate::screens::area_file;
use crate::text::TextRenderer;
use crate::ui::Ui;

/// The layouts, with the ids of this game's files turned into the
/// family's: some buttons changed places between the two.
pub(crate) fn load(assets: &Assets, tables: &'static Tables) -> System {
    let read = |name: &str, page: fn(i32) -> i32| {
        let mut areas = area_file(assets, name);
        for a in &mut areas {
            a.id = match a.id {
                id if id >= menu_ids::CONFIG => strip_id(id),
                id => page(id),
            };
        }
        areas
    };
    let sound = read("config01.area", sound_id);
    System {
        tables,
        config: read("config00.area", |id| id),
        sound_short: sound.clone(),
        sound,
        save_load: read("saveload.area", |id| id),
        backlog: read("backlog00.area", |id| id),
        window_log: read("backlog01.area", window_id),
    }
}

/// The family's id of a button in the strip.
fn strip_id(id: i32) -> i32 {
    match id {
        3842 => menu_ids::LOG,
        3843 => menu_ids::SAVE,
        3844 => menu_ids::LOAD,
        3848 => menu_ids::TITLE,
        3849 => menu_ids::QUIT,
        3850 => menu_ids::NOTEBOOK,
        id => id,
    }
}

/// The same for the sound page: its third row is SE and its fourth the
/// voices, and there is no fifth.
fn sound_id(id: i32) -> i32 {
    use family_sound::ids::{CHARACTER, CHARACTER_BAR, CUT_VOICE};
    match id {
        512 | 513 => id + 256,
        768 | 769 => id - 256,
        1024..=1279 => id - 1024 + CHARACTER,
        1280..=1535 => id - 1280 + CHARACTER_BAR,
        1792 => CUT_VOICE,
        // Nothing here scrolls.
        scroll_ids::UP..=scroll_ids::TRACK => -1,
        id => id,
    }
}

/// The same for the window backlog.
fn window_id(id: i32) -> i32 {
    use crate::games::apeiria::system::backlog::window_ids::*;
    match id {
        0 => HIDE,
        512 => TO_FULL,
        768 => LOOP,
        1024 => AUTO_PLAY,
        1280 => VOICE,
        id => id,
    }
}

pub(crate) const BASE: &str = "system_base.akb";
pub(crate) const BUTTONS: &str = "system_button.akb";

/// Cover and sheet of a page.
pub(crate) fn page_sheets(page: Page) -> (&'static str, &'static str) {
    match page {
        Page::Config => ("config_cover.akb", "config_p.akb"),
        Page::Sound => ("sound_cover.akb", "sound_p.akb"),
        Page::Save => ("save_cover.akb", "save_p.akb"),
        // The backlog is no page here; 缶詰少女ノ終末世界 has it as one.
        Page::Load | Page::Log => ("load_cover.akb", "load_p.akb"),
    }
}

/// What the strip shows as the page now up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Here {
    Page(Page),
    Log,
}

/// How far the parts of the frame are in, 0 to 1.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slide {
    pub top: f32,
    pub bottom: f32,
    pub buttons: f32,
}

impl Slide {
    pub const IN: Slide = Slide {
        top: 1.0,
        bottom: 1.0,
        buttons: 1.0,
    };
}

/// The upper strip and the lower one's top, black with a red line; the
/// colours are those of the rows.
const TOP_ROWS: [(i32, u32, u8); 4] = [(0, 16, 0), (16, 1, 27), (17, 1, 202), (18, 2, 229)];
const BOTTOM_ROWS: [(i32, u32, u8); 4] = [(0, 2, 204), (2, 1, 180), (3, 1, 24), (4, 46, 0)];
const TOP_H: i32 = 20;
const BOTTOM_Y: i32 = 670;
const SCREEN: (u32, i32) = (1280, 720);
/// A button of the strip: a column of `system_button`, a row per state.
const BUTTON: (u32, u32) = (55, 48);
const BUTTON_Y: i32 = 669;
/// The reset button is on the page's own sheet.
const RESET_SRC: (u32, u32) = (275, 70);
/// "Information" with the line under the help text.
const LABEL: (u32, u32, u32, u32) = (0, 192, 512, 24);
const LABEL_AT: (i32, i32) = (383, 687);
/// The help line: left, baseline and size.
const HELP: (f32, f32) = (460.0, 698.0);
const HELP_SIZE: f32 = 16.0;

fn column(id: i32) -> Option<u32> {
    Some(match id {
        menu_ids::CONFIG => 0,
        menu_ids::SOUND => 1,
        menu_ids::LOG => 2,
        menu_ids::SAVE => 3,
        menu_ids::LOAD => 4,
        menu_ids::TITLE => 5,
        menu_ids::BACK => 6,
        menu_ids::QUIT => 7,
        menu_ids::NOTEBOOK => 8,
        _ => return None,
    })
}

/// Whether the strip shows button `id` as the page that is up.
fn chosen(id: i32, here: Here) -> bool {
    match here {
        Here::Page(p) => crate::games::apeiria::system::menu::page_id(p) == id,
        Here::Log => id == menu_ids::LOG,
    }
}

fn lerp(from: i32, to: i32, t: f32) -> i32 {
    from + ((to - from) as f32 * t) as i32
}

fn rows(canvas: &mut Canvas, rows: &[(i32, u32, u8)], top: i32) {
    for &(y, h, red) in rows {
        canvas.fill(0, top + y, SCREEN.0, h, [red, 0, 0, 255]);
    }
}

/// Where the buttons are while they come in.
pub(crate) fn button_y(slide: Slide) -> i32 {
    lerp(SCREEN.1, BUTTON_Y, slide.buttons)
}

/// The two strips, the label and the buttons, over a page.
pub(crate) fn draw_frame(
    canvas: &mut Canvas,
    d: &Strip,
    buttons: &Arc<Image>,
    page_sheet: &Arc<Image>,
) {
    rows(canvas, &TOP_ROWS, lerp(-TOP_H, 0, d.slide.top));
    rows(
        canvas,
        &BOTTOM_ROWS,
        lerp(SCREEN.1, BOTTOM_Y, d.slide.bottom),
    );
    let fade = (d.slide.buttons.clamp(0.0, 1.0) * 255.0) as u8;
    if fade > 0 {
        canvas.draw_part(buttons, LABEL, LABEL_AT.0, LABEL_AT.1, false, fade);
    }
    let y = button_y(d.slide);
    let (w, h) = BUTTON;
    for a in d.areas {
        let row = button_row(d.ui, a.id, d.gate.enabled(a.id), chosen(a.id, d.here));
        let (sheet, src) = match (a.id, column(a.id)) {
            (menu_ids::RESET, _) => (page_sheet, (RESET_SRC.0, RESET_SRC.1 + h * row, w, h)),
            (_, Some(k)) => (buttons, (w * k, h * row, w, h)),
            _ => continue,
        };
        cell(canvas, sheet, src, a.left, y);
    }
}

/// What the frame is drawn from.
pub(crate) struct Strip<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub gate: Gate,
    pub here: Here,
    pub slide: Slide,
}

pub(crate) fn draw_help(tr: &TextRenderer, canvas: &mut Canvas, line: &str) {
    letters(tr, canvas, line, HELP, HELP_SIZE, [255; 4]);
}

/// The help line of a button of the strip.
pub(crate) fn help(id: i32, here: Here) -> Option<&'static str> {
    use crate::games::apeiria::system::menu;
    match (id, here) {
        (menu_ids::QUIT, _) => Some("ゲームを終了します"),
        (menu_ids::NOTEBOOK, _) => Some("捜査手帳を開きます"),
        (menu_ids::BACK, Here::Log) => Some("履歴画面から抜けます"),
        (_, Here::Page(p)) => menu::help(id, p),
        // Only the way back has a line of its own on each page.
        (_, Here::Log) => menu::help(id, Page::Config),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_become_the_familys() {
        assert_eq!(strip_id(3842), menu_ids::LOG);
        assert_eq!(strip_id(3847), menu_ids::BACK);
        assert_eq!(strip_id(3848), menu_ids::TITLE);
        use family_sound::{channel, Channel};
        assert_eq!(channel(sound_id(512)), Some((Channel::Effect, false)));
        assert_eq!(channel(sound_id(769)), Some((Channel::Voice, true)));
        assert_eq!(
            channel(sound_id(1030)),
            Some((Channel::Character(6), false))
        );
        assert_eq!(channel(sound_id(1280)), Some((Channel::Character(0), true)));
        assert_eq!(sound_id(1792), family_sound::ids::CUT_VOICE);
    }

    #[test]
    fn the_strips_come_in_from_the_edges() {
        let half = Slide {
            top: 0.5,
            bottom: 0.0,
            buttons: 0.0,
        };
        assert_eq!(lerp(-TOP_H, 0, half.top), -10);
        assert_eq!(button_y(half), 720);
        assert_eq!(button_y(Slide::IN), 669);
    }

    #[test]
    fn help_names_the_page_left() {
        assert_eq!(
            help(menu_ids::BACK, Here::Log),
            Some("履歴画面から抜けます")
        );
        assert_eq!(
            help(menu_ids::BACK, Here::Page(Page::Sound)),
            Some("サウンド設定画面から抜けます")
        );
    }
}

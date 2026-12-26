//! How the extras of 言の葉舞い散る夏の風鈴 look, read from its executable:
//! the places of [`Look`] on its sheets and on screen, and the line of help
//! at the bottom. The screens themselves are
//! [`apeiria`](crate::games::apeiria::omake)'s.

use crate::games::apeiria::omake::{
    self, ids, Counter, Digits, Draw, Figure, Grid, Look, MusicLook, Percents,
};
use crate::Extras;

/// Cells of a page.
const PAGE_CELLS: usize = 9;

const LARGE: Digits = Digits {
    src: (1184, 320),
    size: (25, 31),
};
const SMALL: Digits = Digits {
    src: (1184, 351),
    size: (18, 23),
};

pub static LOOK: Look = Look {
    frames: 908,
    mode: (237, 146),
    modes: [(13, 43), (33, 223), (13, 404)],
    back: (711, (197, 65), (39, 595)),
    percent: Percents {
        digit: (13, 15),
        music_src: (784, 326),
        other_src: (1184, 374),
        sign: (17, 15),
        y: 700,
        step: 14,
        xs: [(82, 96), (184, 198), (292, 306)],
    },
    previous_src: (1538, 0),
    next_src: (1538, 160),
    arrow: (59, 40),
    arrow_x: 1182,
    page_src: 1184,
    page_button: (59, 40),
    page_block: 6,
    page_x: 1182,
    page_step: 42,
    counter: Counter::Padded {
        seen: LARGE,
        total: SMALL,
    },
    grid: Grid {
        dim: 0xcb,
        bar: ((0, 661), (0, 640), (1280, 80)),
        pitch: 290,
        pitch_y: 170,
        card: (276, 158),
        previous: (522, 650, 560, 709),
        next: (720, 650, 758, 709),
        back: (1037, 649, 1234, 714),
        previous_src: (711, 260),
        next_src: (749, 260),
        arrow: (38, 59),
        page: Figure {
            digits: LARGE,
            tens: 578,
            ones: 600,
            y: 658,
        },
        pages: Figure {
            digits: SMALL,
            tens: 656,
            ones: 678,
            y: 672,
        },
        slash: ((1433, 320), (32, 38), (625, 662)),
    },
    music: MusicLook {
        rows: 8,
        list: "music_list.akb",
        row: (568, 73),
        row_at: (371, 24),
        row_step: (0, 80),
        column: ((1049, 0), (60, 321), (1049, 182)),
        up: ((908, 96), (1049, 144)),
        down: ((968, 96), (1049, 508)),
        arrow: (60, 34),
        thumb: (908, (47, 96), (1056, 186)),
        travel: 215,
        drag_from: 234,
        bar: ((784, 260), (997, 596), (156, 33)),
        fill: ((784, 293), (997, 596)),
        width: 146.0,
        round: true,
        knob: ((712, 260), (24, 0), (24, 40), (991, 592)),
        volume_from: 1003,
    },
    own_input: true,
    hint: Some(hint),
    own: None,
};

/// Titles of the tracks in the list's order.
const TITLES: [&str; 30] = [
    "朝",
    "日常",
    "出会い",
    "メランコリック",
    "恋の予感",
    "演技中",
    "愉快",
    "エッチシーン",
    "思考",
    "打ち合わせ",
    "解放感",
    "もう一人の自分",
    "ギャグ",
    "静かな夜",
    "デート",
    "感動",
    "青春",
    "綺麗な景色",
    "ぬくもり",
    "幸せ",
    "本番",
    "友情",
    "涙",
    "桜の妖精",
    "卒業",
    "異変",
    "言の葉舞い散る夏の風鈴 Short-Ver",
    "言の葉舞い散る夏の風鈴 Inst-Short-Ver",
    "想いは言の葉にのせて Short-Ver",
    "想いは言の葉にのせて Inst-Short-Ver",
];

/// The line of help for button `id`. The numbers of pictures, scenes and
/// pages count from 0, as the executable prints them.
fn hint(d: &Draw, id: i32) -> Option<String> {
    let fixed = |s: &str| Some(s.to_string());
    if d.omake.view.is_some() {
        return None;
    }
    match id {
        ids::BACK => return fixed("タイトル画面に戻ります"),
        _ if id >= ids::MODE => {
            return fixed(match id - ids::MODE {
                0 => "CGモードに移動します",
                1 => "シーンモードに移動します",
                _ => "音楽鑑賞モードに移動します",
            })
        }
        _ => {}
    }
    if d.kind == Extras::Music {
        return match id {
            ids::PREVIOUS => fixed("BGMリストを上へ１個分スクロールします"),
            ids::NEXT => fixed("BGMリストを下へ１個分スクロールします"),
            ids::SCROLL => fixed("BGMリストをスクロールします"),
            ids::VOLUME => fixed("BGMの音量を調整します"),
            _ => {
                let t = omake::item(d.omake.t, d.kind, 0, d.scroll, id as usize)?;
                let title = if omake::track_heard(d.omake.t, d.bytes, t) {
                    TITLES[t]
                } else {
                    "？？？"
                };
                Some(format!("「{title}」を再生します"))
            }
        };
    }
    match id {
        ids::PREVIOUS => fixed("1ページ前を開きます"),
        ids::NEXT => fixed("1ページ後ろを開きます"),
        _ if id >= ids::PAGE => Some(format!("{}ページを開きます", id - ids::PAGE)),
        _ => {
            let n = d.page * PAGE_CELLS + id as usize;
            Some(if d.kind == Extras::Gallery {
                format!("CG{n:02}を再生します")
            } else {
                format!("シーン{n:02}を再生します")
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kotonatsu::tables::TABLES;

    #[test]
    fn the_music_bars() {
        assert_eq!(omake::volume_at(&TABLES, 1003), 0.0);
        assert_eq!(omake::volume_at(&TABLES, 1149), 1.0);
        assert_eq!(omake::scroll_at(&TABLES, 0), 0);
        assert_eq!(omake::scroll_at(&TABLES, 234 + 215), 22);
        assert_eq!(TABLES.max_scroll(), 22);
    }
}

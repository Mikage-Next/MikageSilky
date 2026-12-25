//! What differs between the family's games on their system screens: voices,
//! defaults, sample sounds, sheet names and cells, and a few places the
//! area files do not give.

use silky_format::game::Title;

use crate::system::Settings;

/// A character voice slider of the sound page.
pub struct Voice {
    /// The letter of the voice file names (their fourth character).
    pub letters: &'static [u8],
    pub name: &'static str,
    /// The sample played from the slider.
    pub sample: &'static str,
    /// Default volume in per cent.
    pub volume: u8,
    /// The sheet's darker bar and knob for men.
    pub male: bool,
}

/// Sizes of the sound sheet's cells, which differ a little between games.
pub struct SoundSheet {
    /// Volume knob height (it is 23 wide, at x 462).
    pub knob_h: u32,
    /// Digit cells: width and height (digit `d` at x 302 + width * d, y 66).
    pub digit: (u32, u32),
    /// Left edges of the three digits and "%" of the main rows.
    pub main_digits: [i32; 4],
    /// The same for a character, from the bar's left.
    pub char_digits: [i32; 4],
    /// How far above its bar a character's value sits.
    pub char_digits_up: i32,
}

/// Where the confirmation and save-note boxes lie on the sheet and screen.
pub struct DialogGeometry {
    pub confirm_box: (u32, u32, u32, u32),
    pub confirm_at: (i32, i32),
    pub question_at: (i32, i32),
    pub note_box: (u32, u32, u32, u32),
    pub note_at: (i32, i32),
    pub note_question_at: (i32, i32),
}

/// A kind of small figures on the save sheet.
pub struct Figures {
    /// Cell width and height.
    pub size: (u32, u32),
    /// Where `0` is; the other digits follow to the right.
    pub zero: (u32, u32),
    /// Pixels from one digit to the next.
    pub advance: i32,
    /// The separator: where it is, its width, how far right of its place
    /// it is drawn and how far the next character follows.
    pub mark: (u32, u32),
    pub mark_width: u32,
    pub mark_dx: i32,
    pub mark_advance: i32,
}

/// Figures of the save list and where they differ.
pub struct SaveGeometry {
    /// A row's date and time.
    pub date: Figures,
    pub time: Figures,
    /// The same in the quick and auto boxes.
    pub small_date: Figures,
    pub small_time: Figures,
    /// Left of a row's time, from the row.
    pub row_time_x: i32,
    /// Lefts of the date and time of the quick and auto boxes, on screen.
    pub box_date_x: [i32; 2],
    pub box_time_x: [i32; 2],
    /// Left of the quick box's art on the sheet once it holds a save
    /// (景の海のアペイリア takes the saved row's left end there).
    pub quick_filled_x: u32,
}

/// Where the full screen backlog draws its controls. Some are not at the
/// corners of their hit areas.
pub struct LogGeometry {
    /// Voice button: left, top below the row's, and size (its states are
    /// that far apart on the sheet, from the left edge).
    pub voice: (i32, i32, u32),
    /// Left of the check box.
    pub check_x: i32,
    /// The button to the window: left, top below the row's, size and left
    /// edge on the sheet.
    pub to_window: (i32, i32, u32, u32),
    /// Left of the two arrows, and their tops.
    pub arrow_x: i32,
    pub arrow_y: [i32; 2],
    /// Left of the thumb and its lowest top.
    pub thumb: (i32, i32),
    /// The full screen shows the track the thumb runs in.
    pub track: bool,
    /// Top of the message below the row's, and from line to line.
    pub text_top: f32,
    pub line: f32,
}

/// How a game lays the screens out.
pub enum Layout {
    /// A column of buttons at the left of pages that scroll.
    Column(ColumnArt),
    /// バタフライシーカー: a row of buttons in a strip along the bottom, on
    /// all pages and both backlogs, drawn by
    /// [`crate::games::butterflyseeker::system`].
    Strip,
    /// 缶詰少女ノ終末世界: a bar along the bottom, the backlog a page like the
    /// others, drawn by [`crate::games::kanoseka::system`].
    Bar,
}

/// Sheets, cells and places of the column layout.
pub struct ColumnArt {
    /// Save screen sheet and background.
    pub save_sheet: &'static str,
    pub save_bg: &'static str,
    /// Top of the message sample text and of the colour box at scroll 0.
    pub sample_text_y: i32,
    pub sample_box_y: i32,
    /// Top of the effect speed track at scroll 0.
    pub effect_y: i32,
    pub sound: SoundSheet,
    pub dialog: DialogGeometry,
    pub save: SaveGeometry,
    pub log: LogGeometry,
}

pub struct Tables {
    pub title: Title,
    pub voices: &'static [Voice],
    /// The sound page's samples of BGM, all voices, SE and H-scene SE.
    pub samples: [&'static str; 4],
    /// Message window colour (red, green, blue) and transparency, per cent.
    pub window: [u8; 3],
    pub alpha: u8,
    /// BGM volume in per cent (the others are 100, SE and H-scene SE 90).
    pub music: u8,
    /// Byte flag that, when set, shows the last-but-four voice row; the
    /// other layout (cover and areas) leaves that character out.
    pub hidden_voice: Option<(usize, usize)>,
    pub layout: Layout,
}

impl Tables {
    pub fn of(title: Title) -> Option<&'static Tables> {
        match title {
            Title::Kotonatsu => Some(&KOTONATSU),
            Title::Apeiria => Some(&APEIRIA),
            Title::ButterflySeeker => Some(&BUTTERFLYSEEKER),
            Title::Kanoseka => Some(&crate::games::kanoseka::system::TABLES),
            _ => None,
        }
    }

    /// The art of the column layout; `None` for the others.
    pub fn column(&self) -> Option<&ColumnArt> {
        match &self.layout {
            Layout::Column(art) => Some(art),
            Layout::Strip | Layout::Bar => None,
        }
    }

    pub fn strip(&self) -> bool {
        matches!(self.layout, Layout::Strip)
    }

    /// Size of a save's thumbnail.
    pub fn thumb(&self) -> (u32, u32) {
        match self.strip() {
            true => crate::games::butterflyseeker::system::saveload::THUMB,
            false => super::saveload::THUMB,
        }
    }

    /// The longest memo of a save, in bytes of Shift-JIS.
    pub fn memo_bytes(&self) -> usize {
        if self.strip() {
            24
        } else {
            32
        }
    }

    /// Rows and columns of the save list on screen.
    pub fn grid(&self) -> super::saveload::Grid {
        match self.strip() {
            true => super::saveload::Grid {
                rows: 4,
                columns: 2,
            },
            false => super::saveload::Grid {
                rows: 4,
                columns: 1,
            },
        }
    }

    /// The settings of a new install and of the reset buttons.
    pub fn defaults(&self, s: &mut Settings) {
        let per_cent = |v: u8| f32::from(v) / 100.0;
        s.window_color = self.window.map(per_cent);
        s.window_opacity = per_cent(100 - self.alpha);
        s.music = per_cent(self.music);
        s.effects = 0.9;
        s.heffects = 0.9;
        for (i, v) in self.voices.iter().enumerate() {
            s.voice_group[i] = per_cent(v.volume);
        }
        s.cut_voice = false;
        s.fixed_window = true;
        s.keep_auto_after_choices = true;
        s.keep_skip_after_choices = true;
        s.text_speed = 0.5;
        s.skip_speed = 1.0;
        s.auto_speed = 0.5;
        // 缶詰少女ノ終末世界 ships with the wait at punctuation on.
        s.punctuation_pause = self.title == Title::Kanoseka;
    }

    /// The voice slider of a voice file, by the fourth character of its
    /// name; `None` for a file no slider governs.
    pub fn voice_of(&self, file: &str) -> Option<usize> {
        let c = file.as_bytes().get(3)?.to_ascii_lowercase();
        self.voices.iter().position(|v| v.letters.contains(&c))
    }

    /// A chorus line (`ko_x0001_fg.ogg`: the letters from the tenth
    /// character name the speakers) without the speakers who are turned
    /// off. `None` when nobody is left; other names come back unchanged.
    pub fn chorus(&self, file: &str, on: impl Fn(usize) -> bool) -> Option<String> {
        let lower = file.to_ascii_lowercase();
        let b = lower.as_bytes();
        if b.get(3) != Some(&b'x') || b.get(8) != Some(&b'_') || !file.is_ascii() {
            return Some(file.to_string());
        }
        let end = file.find('.').unwrap_or(file.len()).max(9);
        let kept: String = file[9..end]
            .chars()
            .filter(|c| {
                let l = c.to_ascii_lowercase() as u8;
                self.voices
                    .iter()
                    .position(|v| v.letters.contains(&l))
                    .map_or(true, &on)
            })
            .collect();
        if kept.is_empty() {
            return None;
        }
        let stem = &file[..9];
        Some(format!("{stem}{kept}.ogg"))
    }
}

macro_rules! voice {
    ($letters:expr, $name:expr, $sample:expr, $volume:expr, $male:expr) => {
        Voice {
            letters: $letters,
            name: $name,
            sample: $sample,
            volume: $volume,
            male: $male,
        }
    };
}

/// 言の葉舞い散る夏の風鈴.
pub static KOTONATSU: Tables = Tables {
    title: Title::Kotonatsu,
    voices: &[
        voice!(b"a", "真額　詞葉", "ko_a9999.ogg", 92, false),
        voice!(b"b", "野原　ゆう", "ko_b9999.ogg", 95, false),
        voice!(b"c", "菩提樹　仰子", "ko_c9999.ogg", 90, false),
        voice!(b"d", "百花　奏", "ko_d9999.ogg", 92, false),
        voice!(b"e", "百合ノ木　真子", "ko_e9999.ogg", 95, false),
        voice!(b"f", "来地　詩", "ko_f9999.ogg", 95, false),
        voice!(b"g", "蓮華　昌一", "ko_g9999.ogg", 92, true),
        voice!(b"k", "詰草　愛", "ko_k9999.ogg", 92, false),
        voice!(b"j", "その他男性", "ko_j9999.ogg", 95, true),
        voice!(b"hi", "その他女性", "ko_h9999.ogg", 95, false),
        voice!(b"z", "波瀬　督", "ko_z9999.ogg", 95, true),
    ],
    // The BGM sample is a file of another game, which this one has not.
    samples: [
        "casablanca_shortinst.wav",
        "ko_y9999.ogg",
        "seg_001.wav",
        "seh_000.wav",
    ],
    window: [14, 33, 66],
    alpha: 25,
    music: 75,
    hidden_voice: Some((1001, 7)),
    layout: Layout::Column(ColumnArt {
        save_sheet: "save_load_p.akb",
        save_bg: "save_load_bg.akb",
        sample_text_y: 456,
        sample_box_y: 435,
        effect_y: 784,
        sound: SoundSheet {
            knob_h: 40,
            digit: (14, 20),
            main_digits: [1015, 1029, 1043, 1060],
            char_digits: [171, 185, 199, 216],
            char_digits_up: 30,
        },
        dialog: DialogGeometry {
            confirm_box: (565, 0, 505, 184),
            confirm_at: (388, 207),
            question_at: (461, 238),
            note_box: (565, 184, 505, 264),
            note_at: (388, 207),
            note_question_at: (461, 238),
        },
        save: SaveGeometry {
            date: Figures {
                size: (16, 24),
                zero: (808, 988),
                advance: 16,
                mark: (968, 988),
                mark_width: 16,
                mark_dx: 0,
                mark_advance: 16,
            },
            time: Figures {
                size: (20, 28),
                zero: (984, 988),
                advance: 22,
                mark: (1184, 988),
                mark_width: 10,
                mark_dx: 6,
                mark_advance: 22,
            },
            small_date: Figures {
                size: (9, 14),
                zero: (808, 1028),
                advance: 9,
                mark: (898, 1028),
                mark_width: 9,
                mark_dx: 0,
                mark_advance: 9,
            },
            small_time: Figures {
                size: (12, 16),
                zero: (808, 1012),
                advance: 12,
                mark: (928, 1012),
                mark_width: 5,
                mark_dx: 1,
                mark_advance: 7,
            },
            row_time_x: 384,
            box_date_x: [499, 904],
            box_time_x: [576, 981],
            quick_filled_x: 1210,
        },
        log: LogGeometry {
            voice: (82, 79, 94),
            check_x: 112,
            to_window: (1019, 92, 68, 94),
            arrow_x: 1100,
            arrow_y: [66, 624],
            thumb: (1104, 521),
            track: true,
            text_top: 71.0,
            line: 40.0,
        },
    }),
};

/// 景の海のアペイリア.
pub static APEIRIA: Tables = Tables {
    title: Title::Apeiria,
    voices: &[
        voice!(b"a", "アペイリア", "ap_a9999.ogg", 95, false),
        voice!(b"b", "桐島　三羽", "ap_b9999.ogg", 94, false),
        voice!(b"c", "東　ましろ", "ap_c9999.ogg", 95, false),
        voice!(b"d", "一　久遠", "ap_d9999.ogg", 97, false),
        voice!(b"h", "沙羅", "ap_h9999.ogg", 95, false),
        voice!(b"k", "正円", "ap_k9999.ogg", 95, false),
        voice!(b"z", "桐原　零一", "ap_z9999.ogg", 100, false),
        voice!(b"e", "一　空観", "ap_e9999.ogg", 100, false),
        voice!(b"g", "ブックマン", "ap_g9999.ogg", 100, false),
        voice!(b"f", "シンカー", "ap_f9999.ogg", 100, false),
        voice!(b"rm", "その他男性", "ap_r9999.ogg", 100, false),
        voice!(b"s", "その他女性", "ap_s9999.ogg", 100, false),
    ],
    samples: ["ape_27.ogg", "ap_a9998.ogg", "seg_009.ogg", "seh_000.ogg"],
    window: [0, 25, 46],
    alpha: 30,
    music: 70,
    hidden_voice: None,
    layout: Layout::Column(ColumnArt {
        save_sheet: "save_p.akb",
        save_bg: "save_load_bg.akb",
        sample_text_y: 461,
        sample_box_y: 441,
        effect_y: 790,
        sound: SoundSheet {
            knob_h: 39,
            digit: (13, 18),
            main_digits: [1020, 1033, 1046, 1059],
            char_digits: [174, 187, 200, 213],
            char_digits_up: 32,
        },
        dialog: DialogGeometry {
            confirm_box: (565, 0, 498, 212),
            confirm_at: (391, 254),
            question_at: (460, 301),
            note_box: (565, 212, 498, 288),
            note_at: (391, 185),
            note_question_at: (460, 263),
        },
        save: SaveGeometry {
            date: Figures {
                size: (14, 22),
                zero: (808, 988),
                advance: 14,
                mark: (948, 988),
                mark_width: 14,
                mark_dx: 0,
                mark_advance: 14,
            },
            time: Figures {
                size: (17, 26),
                zero: (962, 988),
                advance: 18,
                mark: (1132, 988),
                mark_width: 7,
                mark_dx: 6,
                mark_advance: 18,
            },
            small_date: Figures {
                size: (9, 14),
                zero: (808, 1026),
                advance: 9,
                mark: (898, 1026),
                mark_width: 9,
                mark_dx: 0,
                mark_advance: 9,
            },
            small_time: Figures {
                size: (11, 16),
                zero: (808, 1010),
                advance: 11,
                mark: (918, 1010),
                mark_width: 6,
                mark_dx: 2,
                mark_advance: 10,
            },
            row_time_x: 358,
            box_date_x: [481, 886],
            box_time_x: [555, 960],
            quick_filled_x: 0,
        },
        log: LogGeometry {
            voice: (81, 83, 86),
            check_x: 107,
            to_window: (1027, 88, 76, 86),
            arrow_x: 1105,
            arrow_y: [59, 617],
            thumb: (1109, 515),
            track: false,
            text_top: 73.0,
            line: 42.0,
        },
    }),
};

/// バタフライシーカー.
pub static BUTTERFLYSEEKER: Tables = Tables {
    title: Title::ButterflySeeker,
    voices: &[
        voice!(b"a", "天童　優衣", "bs_a9999.ogg", 95, false),
        voice!(b"d", "桐生　梓", "bs_d9999.ogg", 95, false),
        voice!(b"b", "氷室　千歳", "bs_b9999.ogg", 95, false),
        voice!(b"e", "九重　透子", "bs_e9999.ogg", 95, false),
        voice!(b"c", "早乙女　羽矢", "bs_c9999.ogg", 95, false),
        voice!(b"rfg", "その他男性", "bs_r9999.ogg", 95, true),
        voice!(b"shi", "その他女性", "bs_s9999.ogg", 95, false),
    ],
    // The sound page has no row for the last one.
    samples: ["bata_01.wav", "bs_a9998.ogg", "seg_001.wav", ""],
    window: [0, 0, 0],
    alpha: 50,
    music: 75,
    hidden_voice: None,
    layout: Layout::Strip,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_files_go_to_their_sliders() {
        assert_eq!(KOTONATSU.voice_of("KO_A0001.OGG"), Some(0));
        assert_eq!(KOTONATSU.voice_of("ko_k0001.ogg"), Some(7));
        assert_eq!(KOTONATSU.voice_of("ko_i0001.ogg"), Some(9));
        assert_eq!(KOTONATSU.voice_of("ko_z0001.ogg"), Some(10));
        assert_eq!(KOTONATSU.voice_of("ko_y9999.ogg"), None);
        assert_eq!(APEIRIA.voice_of("ap_m0001.ogg"), Some(10));
        assert_eq!(APEIRIA.voice_of("ap_s0001.ogg"), Some(11));
        assert_eq!(APEIRIA.voice_of("ap_q0001.ogg"), None);
        assert_eq!(BUTTERFLYSEEKER.voice_of("bs_d0001.ogg"), Some(1));
        assert_eq!(BUTTERFLYSEEKER.voice_of("bs_g0001.ogg"), Some(5));
        assert_eq!(BUTTERFLYSEEKER.voice_of("bs_t0001.ogg"), None);
    }

    #[test]
    fn a_chorus_loses_the_speakers_turned_off() {
        let all = |_| true;
        let c = |on: &dyn Fn(usize) -> bool| KOTONATSU.chorus("ko_x0001_fg.ogg", on);
        assert_eq!(c(&all).as_deref(), Some("ko_x0001_fg.ogg"));
        assert_eq!(c(&|i| i != 5).as_deref(), Some("ko_x0001_g.ogg"));
        assert_eq!(c(&|_| false), None);
        assert_eq!(
            KOTONATSU.chorus("ko_a0001.ogg", |_| false).as_deref(),
            Some("ko_a0001.ogg")
        );
    }
}

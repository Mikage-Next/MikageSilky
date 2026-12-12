//! The pages of the notebook (`Game.22`): which sheet each page is, which
//! parts of it show once a story flag is set, and where its picture
//! buttons are. Kept from the executable's page builders, as data.
//!
//! Screen pixels; a page lies at (100, 140). `flag` numbers are byte
//! variables.

/// A band of a page sheet drawn at screen height `y` from sheet row
/// `src_y`, when the flag byte is 1 (always when `None`).
#[derive(Debug, Clone, Copy)]
pub struct Seg {
    pub flag: Option<u16>,
    pub y: i32,
    pub h: i32,
    pub src_y: i32,
}

const fn seg(y: i32, h: i32, src_y: i32) -> Seg {
    Seg {
        flag: None,
        y,
        h,
        src_y,
    }
}

const fn seg_if(flag: u16, y: i32, h: i32, src_y: i32) -> Seg {
    Seg {
        flag: Some(flag),
        y,
        h,
        src_y,
    }
}

/// A rectangle, left, top, width, height.
pub type Rect = (i32, i32, i32, i32);

/// The 画像 chip of a page: where it sits, and the flag that shows it.
#[derive(Debug, Clone, Copy)]
pub struct Chip {
    pub flag: Option<u16>,
    pub x: i32,
    pub y: i32,
    pub pic: &'static str,
}

const fn chip(x: i32, y: i32, pic: &'static str) -> Option<Chip> {
    Some(Chip {
        flag: None,
        x,
        y,
        pic,
    })
}

const fn chip_if(flag: u16, x: i32, y: i32, pic: &'static str) -> Option<Chip> {
    Some(Chip {
        flag: Some(flag),
        x,
        y,
        pic,
    })
}

/// A picture box of a page that the player can open.
#[derive(Debug, Clone, Copy)]
pub struct BoxArea {
    pub id: i32,
    pub rect: Rect,
    pub pic: &'static str,
}

/// The picture boxes of a page. They are covered by the background
/// until `cover_flag` is 1 and clickable when `area_flag` is 1.
#[derive(Debug, Clone, Copy)]
pub struct Boxes {
    pub cover_flag: u16,
    pub area_flag: u16,
    pub cover: Rect,
    pub areas: &'static [BoxArea],
    /// The frame is drawn at rest too, not only while the pointer is on it.
    pub frame_at_rest: bool,
}

pub const BIG_BOX: Rect = (560, 153, 322, 180);
pub const BIG_COVER: Rect = (560, 153, 322, 180);

const fn big(id: i32, pic: &'static str) -> BoxArea {
    BoxArea {
        id,
        rect: BIG_BOX,
        pic,
    }
}

/// One page.
#[derive(Debug, Clone, Copy)]
pub struct PageDef {
    pub sheet: &'static str,
    pub segs: &'static [Seg],
    pub chip: Option<Chip>,
    pub boxes: Option<Boxes>,
}

const fn page(
    sheet: &'static str,
    segs: &'static [Seg],
    chip: Option<Chip>,
    boxes: Option<Boxes>,
) -> PageDef {
    PageDef {
        sheet,
        segs,
        chip,
        boxes,
    }
}

macro_rules! single {
    ($flag:expr, $pic:expr) => {
        Some(Boxes {
            cover_flag: $flag,
            area_flag: $flag,
            cover: BIG_COVER,
            areas: &[big(0x400, $pic)],
            frame_at_rest: false,
        })
    };
}

const TWO_COVER: Rect = (485, 220, 392, 108);

/// The banner of chapter `c`: source y in the sheet `memo_p`.
pub const fn banner_y(chapter: usize) -> i32 {
    140 * chapter as i32
}

// Chapter 0, victim pages 0 to 14. The flags 870 to 884 say which exist.
pub const CH0_PAGES: [PageDef; 15] = [
    page(
        "case00_01.akb",
        &[seg(140, 295, 0)],
        chip(623, 312, "cipbg_01.akb"),
        None,
    ),
    page(
        "case00_02.akb",
        &[
            seg(140, 300, 0),
            seg_if(920, 440, 88, 300),
            seg_if(926, 528, 92, 388),
        ],
        chip(402, 311, "cipbg_02.akb"),
        Some(Boxes {
            cover_flag: 921,
            area_flag: 921,
            cover: TWO_COVER,
            areas: &[
                BoxArea {
                    id: 0x400,
                    rect: (485, 220, 192, 108),
                    pic: "bg18s.akb",
                },
                BoxArea {
                    id: 0x401,
                    rect: (685, 220, 192, 108),
                    pic: "bg19s.akb",
                },
            ],
            frame_at_rest: false,
        }),
    ),
    page(
        "case00_03.akb",
        &[seg(140, 326, 0), seg_if(885, 466, 154, 326)],
        chip(382, 311, "cipbg_03.akb"),
        single!(922, "ev70_09.akb"),
    ),
    page(
        "case00_04.akb",
        &[seg(140, 268, 0)],
        chip(317, 311, "cipbg_04.akb"),
        None,
    ),
    page(
        "case00_05.akb",
        &[seg(140, 342, 0)],
        chip(380, 311, "cipbg_05.akb"),
        None,
    ),
    page(
        "case00_06.akb",
        &[seg(140, 394, 0), seg_if(886, 534, 86, 394)],
        chip(449, 290, "cipbg_06.akb"),
        single!(923, "bg08s.akb"),
    ),
    page(
        "case00_07.akb",
        &[seg(140, 307, 0)],
        chip(402, 310, "cipbg_07.akb"),
        None,
    ),
    page(
        "case00_08.akb",
        &[seg(140, 361, 0), seg_if(887, 501, 119, 361)],
        chip(409, 305, "cipbg_08.akb"),
        single!(924, "bg04s.akb"),
    ),
    page(
        "case00_09.akb",
        &[seg(140, 304, 0)],
        chip(360, 311, "cipbg_09.akb"),
        None,
    ),
    page(
        "case00_10.akb",
        &[seg(140, 362, 0), seg_if(888, 502, 118, 362)],
        chip(418, 310, "cipbg_10.akb"),
        Some(Boxes {
            cover_flag: 925,
            area_flag: 925,
            cover: TWO_COVER,
            areas: &[
                BoxArea {
                    id: 0x400,
                    rect: (485, 220, 192, 108),
                    pic: "bg08s.akb",
                },
                BoxArea {
                    id: 0x401,
                    rect: (685, 220, 192, 108),
                    pic: "ev15_07.akb",
                },
            ],
            frame_at_rest: false,
        }),
    ),
    page(
        "case00_11.akb",
        &[seg(140, 362, 0)],
        chip(358, 310, "cipbg_11.akb"),
        None,
    ),
    page(
        "case00_12.akb",
        &[seg(140, 306, 0)],
        chip(381, 310, "cipbg_12.akb"),
        None,
    ),
    page(
        "case00_13.akb",
        &[seg(140, 352, 0)],
        chip(316, 310, "cipbg_13.akb"),
        None,
    ),
    page(
        "case00_14.akb",
        &[seg(140, 390, 0)],
        chip(360, 303, "cipbg_14.akb"),
        None,
    ),
    page(
        "case00_15.akb",
        &[seg(140, 368, 0), seg_if(889, 508, 112, 368)],
        chip(537, 279, "cipbg_15.akb"),
        None,
    ),
];

/// Chapter 0, the notes page's thumbnails and what they open.
pub const GALLERY: [&str; 15] = [
    "cipbg_01.akb",
    "cipbg_02.akb",
    "cipbg_04.akb",
    "cipbg_07.akb",
    "cipbg_09.akb",
    "cipbg_11.akb",
    "cipbg_14.akb",
    "cipbg_03.akb",
    "cipbg_06.akb",
    "cipbg_08.akb",
    "cipbg_10.akb",
    "cipbg_15.akb",
    "cipbg_05.akb",
    "cipbg_12.akb",
    "cipbg_13.akb",
];

// Chapter 1, victim pages 0 to 4 (flags 810 to 814 say which exist).
const CH1_FILES: [&str; 5] = [
    "case01_01.akb",
    "case01_02.akb",
    "case01_03.akb",
    "case01_04.akb",
    "case01_05.akb",
];

fn ch1_page(a: usize) -> PageDef {
    // The flag of the page's second part is 815 + a.
    const SEGS: [&[Seg]; 5] = [
        &[seg(140, 270, 0), seg_if(815, 410, 210, 270)],
        &[seg(140, 270, 0), seg_if(816, 410, 210, 270)],
        &[seg(140, 270, 0), seg_if(817, 410, 210, 270)],
        &[
            seg(140, 270, 0),
            seg_if(815 + 3, 410, 85, 270),
            seg_if(820, 495, 100, 355),
        ],
        &[
            seg(140, 270, 0),
            seg_if(815 + 4, 400, 146, 260),
            seg_if(821, 546, 56, 406),
        ],
    ];
    let segs = SEGS[a];
    let flag = 815 + a as u16;
    page(
        CH1_FILES[a],
        segs,
        None,
        Some(Boxes {
            cover_flag: flag,
            area_flag: if a == 1 { 0 } else { flag },
            cover: BIG_COVER,
            areas: ch1_boxes(a),
            frame_at_rest: a != 1,
        }),
    )
}

fn ch1_boxes(a: usize) -> &'static [BoxArea] {
    const BOXES: [&[BoxArea]; 5] = [
        &[big(0x400, "ev17_04.akb")],
        &[],
        &[big(0x400, "ev17_01.akb")],
        &[big(0x400, "ev17_03.akb")],
        &[big(0x400, "ev17_02.akb")],
    ];
    BOXES[a]
}

// Chapter 2, victim pages 0 to 3 (flags 825 to 828).
const CH2_FILES: [&str; 4] = [
    "case02_01.akb",
    "case02_02.akb",
    "case02_03.akb",
    "case02_04.akb",
];

fn ch2_page(a: usize) -> PageDef {
    const SEGS: [&[Seg]; 3] = [
        &[seg(140, 315, 0), seg_if(829, 455, 165, 315)],
        &[
            seg(140, 253, 0),
            seg_if(895, 393, 32, 253),
            seg_if(830, 422, 60, 282),
            seg_if(833, 482, 138, 342),
        ],
        &[
            seg(140, 281, 0),
            seg_if(896, 421, 32, 281),
            seg_if(831, 456, 74, 316),
            seg_if(834, 530, 30, 390),
        ],
    ];
    let segs = SEGS[a];
    let flag = 829 + a as u16;
    page(
        CH2_FILES[a],
        segs,
        None,
        Some(Boxes {
            cover_flag: flag,
            area_flag: flag,
            cover: BIG_COVER,
            areas: ch2_boxes(a),
            frame_at_rest: false,
        }),
    )
}

fn ch2_boxes(a: usize) -> &'static [BoxArea] {
    const BOXES: [&[BoxArea]; 4] = [
        &[big(0x400, "ev24_03.akb")],
        &[big(0x400, "ev24_02.akb")],
        &[big(0x400, "ev24_04.akb")],
        &[big(0x400, "ev24_01.akb")],
    ];
    BOXES[a]
}

// Chapter 3, victim pages 0 to 4 in the order of these files (flags 838
// to 842).
const CH3_FILES: [&str; 5] = [
    "case03_01.akb",
    "case03_02.akb",
    "case03_03.akb",
    "case03_05.akb",
    "case03_04.akb",
];

fn ch3_page(a: usize) -> PageDef {
    const SEGS: [&[Seg]; 5] = [
        &[seg(140, 238, 0), seg_if(843, 378, 242, 238)],
        &[seg(140, 268, 0), seg_if(844, 408, 212, 268)],
        &[
            seg(140, 238, 0),
            seg_if(845, 378, 193, 238),
            seg_if(848, 571, 49, 431),
        ],
        &[seg(140, 260, 0)],
        &[seg(140, 260, 0)],
    ];
    let segs = SEGS[a];
    const BOXES: [&[BoxArea]; 5] = [
        &[big(0x400, "ev46_02.akb")],
        &[big(0x400, "ev46_03.akb")],
        &[big(0x400, "ev46_04.akb")],
        &[],
        &[big(0x400, "ev46_01.akb")],
    ];
    let areas = BOXES[a];
    let flag = 843 + a as u16;
    page(
        CH3_FILES[a],
        segs,
        None,
        Some(Boxes {
            cover_flag: flag,
            area_flag: if a == 3 { 0 } else { flag },
            cover: BIG_COVER,
            areas,
            frame_at_rest: false,
        }),
    )
}

// Chapter 4, victim pages 0 to 8 (flags 850 to 858).
const CH4_FILES: [&str; 9] = [
    "case04_01.akb",
    "case04_02.akb",
    "case04_03.akb",
    "case04_04.akb",
    "case04_05.akb",
    "case04_06.akb",
    "case04_07.akb",
    "case04_08.akb",
    "case04_09.akb",
];
const CH4_CUTS: [&str; 9] = [
    "cut02.akb",
    "cut03.akb",
    "cut04.akb",
    "cut05.akb",
    "cut06.akb",
    "cut07.akb",
    "cut08.akb",
    "cut09.akb",
    "cut10.akb",
];

fn ch4_page(a: usize) -> PageDef {
    const SEGS: [&[Seg]; 9] = [
        &[seg(140, 227, 0), seg_if(900, 367, 32, 227)],
        &[seg(140, 227, 0), seg_if(901, 367, 32, 227)],
        &[
            seg(140, 257, 0),
            seg_if(902, 397, 32, 257),
            seg_if(859, 433, 116, 293),
            seg_if(863, 549, 71, 409),
        ],
        &[
            seg(140, 227, 0),
            seg_if(903, 367, 32, 227),
            seg_if(860, 405, 78, 265),
            seg_if(864, 483, 137, 343),
        ],
        &[seg(140, 255, 0), seg_if(904, 395, 32, 255)],
        &[seg(140, 284, 0), seg_if(905, 424, 32, 284)],
        &[seg(140, 225, 0), seg_if(906, 365, 32, 225)],
        &[
            seg(140, 227, 0),
            seg_if(907, 367, 32, 227),
            seg_if(861, 405, 86, 265),
            seg_if(865, 491, 129, 351),
        ],
        // Provisional: laid out like the page before it.
        &[
            seg(140, 227, 0),
            seg_if(908, 367, 32, 227),
            seg_if(862, 405, 86, 265),
            seg_if(866, 491, 129, 351),
        ],
    ];
    let segs = SEGS[a];
    const CHIPS: [(u16, i32, i32); 9] = [
        (910, 494, 370),
        (911, 544, 370),
        (912, 481, 399),
        (913, 564, 369),
        (914, 505, 399),
        (915, 549, 429),
        (916, 606, 369),
        (917, 581, 369),
        (918, 562, 409),
    ];
    let (cf, cx, cy) = CHIPS[a];
    // Pages with a picture box: the flags of its two parts.
    let boxes = match a {
        2 => Some((859, 863)),
        3 => Some((860, 864)),
        7 => Some((861, 865)),
        8 => Some((862, 866)),
        _ => None,
    }
    .map(|(cover_flag, area_flag)| Boxes {
        cover_flag,
        area_flag,
        cover: BIG_COVER,
        areas: ch4_boxes(a),
        frame_at_rest: false,
    });
    page(CH4_FILES[a], segs, chip_if(cf, cx, cy, CH4_CUTS[a]), boxes)
}

fn ch4_boxes(a: usize) -> &'static [BoxArea] {
    const BOXES: [&[BoxArea]; 4] = [
        &[big(0x400, "ev60_03.akb")],
        &[big(0x400, "ev60_02.akb")],
        &[big(0x400, "ev60_04.akb")],
        &[big(0x400, "ev60_01.akb")],
    ];
    BOXES[match a {
        2 => 0,
        3 => 1,
        7 => 2,
        _ => 3,
    }]
}

/// The victim page `a` of chapter `c` (mode 1).
pub fn victim_page(c: usize, a: usize) -> Option<PageDef> {
    Some(match c {
        0 => *CH0_PAGES.get(a)?,
        1 if a < 5 => ch1_page(a),
        2 if a < 4 => ch2_page(a),
        3 if a < 5 => ch3_page(a),
        4 if a < 9 => ch4_page(a),
        _ => return None,
    })
}

/// The flags whose set bytes count the victim pages: (first, count).
pub const fn victim_flags(c: usize) -> (u16, u16) {
    match c {
        0 => (870, 15),
        1 => (810, 5),
        2 => (825, 4),
        3 => (838, 5),
        _ => (850, 9),
    }
}

/// The overview page of chapter `c` (mode 0).
pub fn overview_page(c: usize) -> PageDef {
    const PAGES: [PageDef; 5] = [
        page("case00_00.akb", &[seg(140, 480, 0)], None, None),
        page("case01_00.akb", &[seg(140, 480, 0)], None, None),
        page("case02_00.akb", &[seg(140, 480, 0)], None, None),
        page("case03_00.akb", &[seg(140, 480, 0)], None, None),
        page("case04_00.akb", &[seg(140, 480, 0)], None, None),
    ];
    PAGES[c.min(4)]
}

/// The notes page `a` of chapter `c` (mode 2) for chapters 1 to 4 (the
/// gallery of chapter 0 is separate).
pub fn notes_page(c: usize, a: usize) -> Option<PageDef> {
    const PAGES: [PageDef; 6] = [
        page(
            "case01_06.akb",
            &[seg(140, 384, 0), seg_if(822, 524, 96, 384)],
            None,
            None,
        ),
        page(
            "case02_05.akb",
            &[
                seg(140, 311, 0),
                seg_if(837, 470, 82, 330),
                seg_if(892, 552, 68, 412),
                seg_if(893, 451, 19, 311),
            ],
            None,
            None,
        ),
        page(
            "case03_06.akb",
            &[seg(140, 318, 0), seg_if(894, 458, 162, 318)],
            None,
            None,
        ),
        page(
            "case04_10.akb",
            &[seg(140, 250, 0), seg_if(868, 390, 230, 250)],
            None,
            None,
        ),
        page("case04_11.akb", &[seg(140, 480, 0)], None, None),
        page(
            "case01_07.akb",
            &[seg(140, 384, 0), seg_if(822, 524, 96, 384)],
            None,
            None,
        ),
    ];
    Some(match (c, a) {
        (1, 0) => PAGES[0],
        (1, _) => PAGES[5],
        (2, _) => PAGES[1],
        (3, _) => PAGES[2],
        (4, 0) => PAGES[3],
        (4, _) => PAGES[4],
        _ => return None,
    })
}

/// The pictures of chapter 4's thumbnails on its second notes page.
pub const CH4_THUMBS: [&str; 9] = [
    "cut02.akb",
    "cut06.akb",
    "cut04.akb",
    "cut08.akb",
    "cut10.akb",
    "cut09.akb",
    "cut07.akb",
    "cut03.akb",
    "cut05.akb",
];

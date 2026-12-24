//! The staff roll of バタフライシーカー (`Game.990`, read from its
//! executable): a timed show of three full pictures and a tall strip of
//! credits that rises over them, with the song `ed_short.wav`.
//!
//! The clock starts with the roll and every time below is in milliseconds
//! from that start. The pictures (`staff00.akb`, `staff01.akb` and
//! `staff_07.akb`) take turns on one layer; each fades in over its first
//! pair of times and out over its second pair. The strip is cut from seven
//! pictures (the fourth, by the number the script gives, is one of four)
//! and rises from the bottom edge to above the top. The roll ends at 136
//! seconds.

use silky_vm::{Flow, Vm};

use crate::games::apeiria::anim::{Key, Look, Sprite, Stage, Step, TICK_MS};
use crate::games::Call;
use crate::host::{FollowUp, Pause, Runtime, Transition};

/// Owner of the roll's sprites on the stage.
const OWNER: u32 = 990;
/// Bit 11 of global 55: Escape, Delete, keypad 0 or the secondary click
/// may end the roll early.
const CAN_SKIP: i32 = 0x800;
/// The song, played once from the start.
pub const SONG: &str = "ed_short.wav";
/// The strip: height, where it starts below the screen, and the times it
/// starts and stops rising.
const SCREEN_HEIGHT: i32 = 720;

/// A piece of the strip: the picture, the part of it taken (left, top,
/// width, height) and where that goes in the strip.
type Piece = (&'static str, (u32, u32, u32, u32), (i32, i32));

/// The times and pictures of a roll.
pub struct Roll {
    /// The roll ends when the clock passes this.
    ms: u64,
    /// The strip: height, and the times it starts and stops rising.
    height: i32,
    rise: [u64; 2],
    pages: [(&'static str, [u64; 4]); 3],
}

/// A full picture: the times it fades in (from, to) and out (from, to).
/// The last picture is not taken out before the roll ends.
pub const ROLL: Roll = Roll {
    ms: 136_000,
    height: 3850,
    rise: [14_700, 130_366],
    pages: [
        ("staff00.akb", [600, 2_033, 3_366, 5_033]),
        ("staff01.akb", [6_033, 7_466, 10_033, 12_033]),
        ("staff_07.akb", [131_033, 133_033, 136_666, 136_700]),
    ],
};

/// The roll of the fan disc, whose strip is one picture.
pub const FAN_ROLL: Roll = Roll {
    ms: 149_000,
    height: 2840,
    rise: [13_700, 139_666],
    pages: [
        ("staff00.akb", [0, 2_033, 3_366, 5_333]),
        ("staff01_00.akb", [6_033, 8_000, 9_033, 11_000]),
        ("staff_09.akb", [139_733, 142_666, 145_700, 148_666]),
    ],
};
const FAN_STRIP: [Piece; 1] = [("staff_08.akb", (0, 0, 1280, 2840), (0, 0))];

/// The credits strip. The picture of the third row depends on the number the
/// script gives.
fn strip(n: i32) -> [Piece; 7] {
    let name = match n {
        0 => "staff_02_yui.akb",
        1 => "staff_02_titose.akb",
        2 => "staff_02_haya.akb",
        _ => "staff_02_tooko.akb",
    };
    [
        ("staff_00.akb", (0, 0, 960, 400), (320, 0)),
        ("staff_01.akb", (320, 0, 960, 500), (0, 450)),
        (name, (0, 0, 960, 900), (320, 1000)),
        ("staff_03.akb", (320, 0, 960, 400), (0, 1950)),
        ("staff_04.akb", (0, 0, 960, 550), (320, 2400)),
        ("staff_05.akb", (320, 0, 960, 399), (0, 3000)),
        ("staff_06.akb", (0, 0, 1280, 400), (0, 3450)),
    ]
}

/// The frame a time falls on. Every boundary is rounded on its own, so no
/// drift builds up over the roll.
fn at(ms: u64) -> i32 {
    ((ms + TICK_MS / 2) / TICK_MS) as i32
}

/// Frames between two times (at least 1).
fn span(from: u64, to: u64) -> i32 {
    (at(to) - at(from)).max(1)
}

/// Keys of a picture: in over `[t[0], t[1]]`, out over `[t[2], t[3]]`.
fn page_keys(t: [u64; 4]) -> Vec<Key> {
    vec![
        Key::new(1).wait(at(t[0])).show(true).fade(0, 0),
        Key::new(span(t[0], t[1])).fade(0, 255),
        Key::new(1).wait(span(t[1], t[2])),
        Key::new(span(t[2], t[3])).fade(255, 0),
        Key::new(1).show(false),
    ]
}

/// Puts a roll on the stage.
fn play(st: &mut Stage, roll: &Roll, pieces: &[Piece]) {
    st.clear(OWNER);
    let mut steps = Vec::new();
    let mut timeline: Vec<(u32, Vec<Key>)> = Vec::new();
    let mut add = |st: &mut Stage, look: Look, z: i32, at_: (i32, i32), keys: Vec<Key>| {
        let id = st.id();
        steps.push(Step::Add(
            Sprite::new(id, OWNER, look, z).at(at_.0 as f32, at_.1 as f32),
        ));
        timeline.push((id, keys));
    };
    for (i, (name, t)) in roll.pages.iter().enumerate() {
        add(
            st,
            Look::picture(name),
            30 + i as i32,
            (0, 0),
            page_keys(*t),
        );
    }
    let start = at(roll.rise[0]);
    let run = span(roll.rise[0], roll.rise[1]);
    for &(name, part, (x, y)) in pieces {
        add(
            st,
            Look::part(name, part),
            20,
            (x, y + SCREEN_HEIGHT),
            vec![
                // The strip is not seen before it starts to rise.
                Key::new(1).wait(start).show(true).fade(0, 0),
                Key::new(run)
                    .moving((x, y + SCREEN_HEIGHT), (x, y - roll.height))
                    .fade(255, 255),
                Key::new(1).show(false),
            ],
        );
    }
    let g = st.id();
    let ids: Vec<u32> = timeline.iter().map(|(id, _)| *id).collect();
    for (id, keys) in timeline {
        steps.push(Step::Keys(id, keys));
    }
    steps.push(Step::Start(g, ids.clone()));
    steps.push(Step::Wait(g));
    steps.push(Step::Remove(ids));
    st.play(steps);
}

impl Runtime {
    /// `Game.990(n)`: the staff roll. Returns 0 when the roll ran to its
    /// end and 1 when Escape, Delete, keypad 0 or the secondary click cut it
    /// short; those work only while bit 11 of global 55 is set (the same
    /// way as in 景の海のアペイリア). The primary click and the skip mode do
    /// nothing.
    pub(crate) fn butterflyseeker_staff(
        &mut self,
        vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        self.roll_cut = false;
        self.scene.text = None;
        self.scene.speaker_name = None;
        let roll = if self.fan_disc() {
            play(&mut self.scene.effects, &FAN_ROLL, &FAN_STRIP);
            FAN_ROLL
        } else {
            play(&mut self.scene.effects, &ROLL, &strip(c.int(0)));
            ROLL
        };
        let _ = self.play_music_once(SONG);
        self.roll_locked = vm.var_g(55).int() & CAN_SKIP == 0;
        self.then = Some(FollowUp::EndRoll);
        self.wait_for(Pause::Transition(Transition {
            ms: roll.ms as u32,
            rule: None,
            spin: None,
            live: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(st: &Stage, name: &str) -> bool {
        st.sprites.iter().any(|s| {
            s.shown && s.alpha > 0 && matches!(&s.look, Look::Picture { name: n, .. } if n == name)
        })
    }

    #[test]
    fn the_pictures_take_turns() {
        let mut st = Stage::default();
        play(&mut st, &ROLL, &strip(0));
        st.advance(1_500);
        assert!(shown(&st, "staff00.akb"));
        st.advance(2_500);
        assert!(shown(&st, "staff00.akb"));
        st.advance(1_500);
        assert!(!shown(&st, "staff00.akb"));
        st.advance(2_000);
        assert!(shown(&st, "staff01.akb"));
        st.advance(6_000);
        assert!(!shown(&st, "staff01.akb"));
        assert!(!shown(&st, "staff_00.akb"));
        st.advance(10_000);
        assert!(shown(&st, "staff_00.akb"));
    }

    #[test]
    fn the_strip_rises_with_the_clock() {
        let y_of = |st: &Stage| {
            st.sprites
                .iter()
                .find(|s| matches!(&s.look, Look::Picture { name, .. } if name == "staff_06.akb"))
                .map(|s| s.y)
                .unwrap()
        };
        // The strip is `720 - 4570 * (t - from) / (to - from)` below the top
        // of its place while it rises.
        let want = |ms: u64| {
            3450.0 + 720.0
                - 4570.0 * (ms - ROLL.rise[0]) as f32 / (ROLL.rise[1] - ROLL.rise[0]) as f32
        };
        let mut st = Stage::default();
        play(&mut st, &ROLL, &strip(0));
        st.advance(ROLL.rise[0] - 500);
        assert!(!shown(&st, "staff_06.akb"));
        st.advance(1_500);
        let y = y_of(&st);
        assert!((y - want(ROLL.rise[0] + 1_000)).abs() < 5.0, "{y}");
        // Half way through its run the strip has moved half its way.
        st.advance((ROLL.rise[1] - ROLL.rise[0]) / 2 - 1_000);
        let y = y_of(&st);
        assert!(
            (y - want((ROLL.rise[0] + ROLL.rise[1]) / 2)).abs() < 10.0,
            "{y}"
        );
    }

    #[test]
    fn the_fan_disc_rolls_one_picture() {
        let mut st = Stage::default();
        play(&mut st, &FAN_ROLL, &FAN_STRIP);
        st.advance(4_000);
        assert!(shown(&st, "staff00.akb"));
        st.advance(20_000);
        assert!(shown(&st, "staff_08.akb"));
        st.advance(119_000);
        assert!(shown(&st, "staff_09.akb"));
        assert!(!shown(&st, "staff_08.akb"));
    }

    #[test]
    fn the_name_picks_the_fourth_row() {
        assert_eq!(strip(0)[2].0, "staff_02_yui.akb");
        assert_eq!(strip(1)[2].0, "staff_02_titose.akb");
        assert_eq!(strip(2)[2].0, "staff_02_haya.akb");
        assert_eq!(strip(3)[2].0, "staff_02_tooko.akb");
    }

    #[test]
    fn the_last_picture_stays_until_the_end() {
        let mut st = Stage::default();
        play(&mut st, &ROLL, &strip(0));
        st.advance(134_000);
        assert!(shown(&st, "staff_07.akb"));
        st.advance(ROLL.ms - 134_000 + 1_000);
        assert!(st.sprites.is_empty());
    }
}

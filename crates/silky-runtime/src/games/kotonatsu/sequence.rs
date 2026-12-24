//! The timed sequence of `Game.2014`, read from the executable: two
//! pictures that move and fade while lines are written out and spoken.
//! The script waits until the last line is gone, and no input cuts it.
//!
//! Where each line stands and when is below; the words themselves are read
//! from the game's program, and their glyphs are cells of `cg83string.akb`.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_vm::{Flow, Vm};

use crate::assets::Assets;
use crate::audio::Bus;
use crate::games::apeiria::anim::{Key, Stage, TICK_MS};
use crate::games::nanairo::program::Pe;
use crate::games::Call;
use crate::host::Runtime;
use crate::render::{Canvas, Renderer};
use crate::Result;

use super::effects::{driven, driver};
use super::libretto::text_at;

/// Owner of the clock on the stage.
const CLOCK: u32 = 2014;
/// Voice bus channel of the spoken lines.
const CHANNEL: i32 = 220;
/// The two pictures, lower first, each of two layers.
const PICTURES: [[&str; 2]; 2] = [
    ["cg8302_00.akb", "cg8302_00h12.akb"],
    ["cg8300_04.akb", "cg8300_00h14.akb"],
];
const SHEET: &str = "cg83string.akb";
/// A cell of the sheet.
const CELL: i32 = 32;

/// How a line is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Down a column, `\` going one column left.
    Down,
    /// Along a row, `\` going one row down.
    Along,
    /// A whole column at once, turned and doubled.
    Big,
}

struct Line {
    /// Which of the two text surfaces.
    surface: usize,
    way: Way,
    /// First cell on the sheet and on screen.
    from: (i32, i32),
    to: (i32, i32),
    glyphs: i32,
    voice: &'static str,
    /// Times in milliseconds: start, all written, fade from and to.
    start: i32,
    written: i32,
    fade: (i32, i32),
}

#[allow(clippy::too_many_arguments)]
const fn line(
    surface: usize,
    way: Way,
    from: (i32, i32),
    to: (i32, i32),
    glyphs: i32,
    voice: &'static str,
    times: [i32; 4],
) -> Line {
    Line {
        surface,
        way,
        from,
        to,
        glyphs,
        voice,
        start: times[0],
        written: times[1],
        fade: (times[2], times[3]),
    }
}

use Way::{Along, Big, Down};

#[rustfmt::skip]
const LINES: [Line; 16] = [
    line(0, Down, (1152, 32), (224, 32), 24, "ko_a2611.ogg", [0, 6236, 6336, 7336]),
    line(1, Down, (1088, 32), (1024, 32), 26, "ko_b3291.ogg", [6336, 14600, 14700, 15700]),
    line(0, Down, (1024, 32), (224, 32), 10, "ko_a2612.ogg", [14700, 16513, 16613, 17613]),
    line(1, Down, (992, 32), (1024, 32), 12, "ko_b3292.ogg", [16613, 19129, 19229, 20229]),
    line(0, Down, (960, 32), (624, 96), 12, "ko_x0018_ab.ogg", [20229, 23433, 24533, 25533]),
    line(0, Down, (928, 32), (1024, 32), 8, "ko_a2614.ogg", [25533, 27143, 27243, 28243]),
    line(1, Down, (896, 32), (224, 32), 10, "ko_b3294.ogg", [27243, 29305, 29405, 30405]),
    line(0, Down, (864, 32), (224, 32), 26, "ko_a2615.ogg", [29405, 33885, 33985, 34985]),
    line(1, Down, (800, 32), (1024, 32), 27, "ko_b3295.ogg", [33985, 40015, 40115, 41115]),
    line(0, Along, (0, 32), (160, 576), 5, "ko_a2616.ogg", [40115, 41852, 41952, 42952]),
    line(1, Along, (0, 64), (832, 512), 7, "ko_b3296.ogg", [41952, 44404, 44504, 45504]),
    line(0, Along, (0, 96), (224, 512), 6, "ko_a2617.ogg", [44504, 45823, 45923, 46923]),
    line(1, Along, (0, 128), (928, 576), 4, "ko_b3297.ogg", [45923, 46857, 46957, 47957]),
    line(0, Along, (0, 160), (832, 576), 4, "ko_a2618.ogg", [47957, 48890, 56382, 57382]),
    line(1, Along, (0, 192), (160, 576), 5, "ko_b3298.ogg", [48890, 50042, 50142, 51142]),
    line(0, Big, (736, 32), (624, 168), 12, "ko_x0019_ab.ogg", [51142, 51192, 54814, 55814]),
];

/// The sequence ends with the last fade.
const LENGTH: i32 = 57382;

/// What one of the pictures does: (start, end) in milliseconds, and the
/// values there.
enum Action {
    Move((i32, i32), (i32, i32), (i32, i32)),
    Fade((i32, i32), (i32, i32)),
}

use Action::{Fade, Move};

/// The actions, by picture, in the order the program applies them.
#[rustfmt::skip]
const ACTIONS: [(usize, Action); 32] = [
    (0, Move((0, 7336), (200, 0), (-200, 0))),
    (0, Fade((0, 4000), (0, 255))),
    (0, Fade((4000, 7336), (255, 0))),
    (1, Move((6336, 15700), (-200, 0), (200, 0))),
    (1, Fade((6336, 10336), (0, 255))),
    (1, Fade((10336, 15700), (255, 0))),
    (0, Fade((14700, 16156), (0, 255))),
    (0, Fade((16156, 17613), (255, 0))),
    (0, Move((14700, 17613), (0, 0), (0, 0))),
    (1, Fade((16613, 18421), (0, 255))),
    (1, Fade((18421, 20229), (255, 0))),
    (1, Move((16613, 20229), (0, 0), (0, 0))),
    (0, Fade((20229, 21229), (0, 255))),
    (1, Fade((20229, 21229), (0, 255))),
    (0, Move((20229, 21229), (300, 0), (400, 0))),
    (1, Move((20229, 21229), (-100, 0), (-280, 0))),
    (0, Fade((24533, 25533), (255, 0))),
    (1, Fade((24533, 25533), (255, 0))),
    (0, Move((25533, 34985), (-600, 0), (400, 0))),
    (0, Fade((25533, 30405), (0, 128))),
    (0, Fade((33985, 34985), (128, 0))),
    (1, Move((27243, 41115), (600, 0), (-400, 0))),
    (1, Fade((27243, 34985), (0, 128))),
    (1, Fade((40115, 41115), (128, 0))),
    (0, Fade((40115, 41852), (0, 255))),
    (0, Move((40115, 41852), (-350, 0), (-350, 0))),
    (1, Fade((41952, 44404), (0, 255))),
    (1, Move((41952, 44404), (330, 0), (330, 0))),
    (0, Fade((46957, 47957), (255, 0))),
    (1, Fade((46957, 47957), (255, 0))),
    (0, Fade((48057, 48890), (0, 255))),
    (0, Move((48057, 48890), (300, 0), (400, 0))),
];
/// The last picture comes in after those.
#[rustfmt::skip]
const LAST_ACTIONS: [(usize, Action); 2] = [
    (1, Fade((48990, 50042), (0, 255))),
    (1, Move((48990, 50042), (-180, 0), (-280, 0))),
];

/// The sequence while it runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sequence {
    /// The words of each line.
    words: Arc<Vec<String>>,
    /// Lines spoken so far.
    spoken: usize,
}

/// The value between `a` and `b` at `t` of (`s`, `e`).
fn between(t: i32, (s, e): (i32, i32), a: i32, b: i32) -> i32 {
    a + ((b - a) as i64 * (t.min(e) - s) as i64 / (e - s) as i64) as i32
}

/// Place and opacity of each picture at `t`.
fn pictures_at(t: i32) -> [((i32, i32), u8); 2] {
    let mut now = [((0, 0), 0u8); 2];
    for (i, a) in ACTIONS.iter().chain(&LAST_ACTIONS) {
        match *a {
            Move(at, from, to) if t >= at.0 => {
                now[*i].0 = (between(t, at, from.0, to.0), between(t, at, from.1, to.1));
            }
            Fade(at, (from, to)) if t >= at.0 => now[*i].1 = between(t, at, from, to) as u8,
            _ => {}
        }
    }
    now
}

/// The line each text surface shows at `t`, with its opacity.
fn lines_at(t: i32) -> [Option<(usize, u8)>; 2] {
    let mut now = [None; 2];
    for (i, l) in LINES.iter().enumerate() {
        if t >= l.start {
            let alpha = if t < l.fade.0 {
                255
            } else {
                between(t, l.fade, 255, 0) as u8
            };
            now[l.surface] = Some((i, alpha));
        }
    }
    now
}

/// The cells of line `l`, with `words`, at `t`: (on the sheet, on screen).
fn cells(l: &Line, words: &str, t: i32) -> Vec<((i32, i32), (i32, i32))> {
    let span = (l.written - l.start) as i64;
    let written = (t.min(l.written) - l.start) as i64 * l.glyphs as i64 / span + 1;
    let count = written.min(l.glyphs as i64) as usize;
    let (mut from, mut to) = (l.from, l.to);
    let mut out = Vec::new();
    for c in words.chars() {
        if out.len() >= count {
            break;
        }
        match (c, l.way) {
            ('\\', Way::Down) => {
                from = (l.from.0 - CELL, l.from.1);
                to = (l.to.0 - CELL, l.to.1);
                continue;
            }
            ('\\', Way::Along) => {
                from = (l.from.0, from.1 + CELL);
                to = (l.to.0, to.1 + CELL);
                continue;
            }
            (' ', _) => {}
            _ if c.is_ascii() => continue,
            _ => out.push((from, to)),
        }
        if l.way == Way::Along {
            from.0 += CELL;
            to.0 += CELL;
        } else {
            from.1 += CELL;
            to.1 += CELL;
        }
    }
    out
}

/// The words of the lines, from the program `data`: each follows the name
/// of its voice file in the line's record.
fn words(data: &[u8]) -> Vec<String> {
    let Some(pe) = Pe::parse(data) else {
        return Vec::new();
    };
    // The address of a place in the file.
    let address = |at: usize| {
        pe.sections
            .iter()
            .find(|s| (s.2 as usize..(s.2 + s.3) as usize).contains(&at))
            .map(|s| (pe.base as usize + s.0 as usize + at - s.2 as usize) as u32)
    };
    LINES
        .iter()
        .map(|l| {
            let name = [l.voice.as_bytes(), &[0]].concat();
            let va = data
                .windows(name.len())
                .position(|w| w == name)
                .and_then(address)?;
            data.chunks_exact(4)
                .zip(data.chunks_exact(4).skip(1))
                .find(|(a, _)| *a == va.to_le_bytes())
                .and_then(|(_, b)| text_at(data, &pe, u32::from_le_bytes([b[0], b[1], b[2], b[3]])))
        })
        .map(Option::unwrap_or_default)
        .collect()
}

impl Runtime {
    /// `Game.2014`: 0 runs the sequence, 1 drops it. With the scene skip
    /// setting on 0 does nothing.
    pub(crate) fn sequence(&mut self, _vm: &mut Vm, c: &Call) -> Option<silky_vm::Result<Flow>> {
        match c.sub {
            0 if !self.scene_skip() => {
                let exe = self.assets.game().file("kotonatsu.exe");
                self.scene.koto.sequence = Some(Sequence {
                    words: Arc::new(exe.map(|d| words(&d)).unwrap_or_default()),
                    spoken: 0,
                });
                let st = &mut self.scene.effects;
                st.clear(CLOCK);
                let frames = (LENGTH as u64).div_ceil(TICK_MS) as i32;
                let key = Key::new(frames).moving((0, 0), (LENGTH, 0));
                let d = driver(st, CLOCK, vec![key]);
                // The clock stays up until sub 1.
                let (id, g) = (d.id, st.id());
                st.play(vec![
                    crate::games::apeiria::anim::Step::Add(d),
                    crate::games::apeiria::anim::Step::Start(g, vec![id]),
                    crate::games::apeiria::anim::Step::Wait(g),
                ]);
                self.k1_hold = true;
                self.effect_wait()
            }
            0 => self.done(),
            1 => {
                self.scene.koto.sequence = None;
                self.scene.effects.clear(CLOCK);
                self.audio.stop(Bus::Voice, CHANNEL);
                self.done()
            }
            _ => None,
        }
    }

    /// Speaks the lines of the sequence that are due.
    pub(crate) fn sequence_voices(&mut self) {
        let Some(t) = driven(&self.scene.effects, CLOCK).map(|s| s.x as i32) else {
            return;
        };
        let Some(seq) = &mut self.scene.koto.sequence else {
            return;
        };
        let mut due = None;
        while LINES.get(seq.spoken).is_some_and(|l| l.start <= t) {
            due = Some(LINES[seq.spoken].voice);
            seq.spoken += 1;
        }
        if let Some(voice) = due {
            // A line without its voice file is only written.
            let _ = self.play(Bus::Voice, silky_format::game::Kind::Voice, CHANNEL, voice);
        }
    }
}

impl Renderer {
    /// Draws the sequence over everything.
    pub(crate) fn draw_sequence(
        &mut self,
        canvas: &mut Canvas,
        seq: &Sequence,
        stage: &Stage,
        assets: &mut Assets,
    ) -> Result<()> {
        let Some(t) = driven(stage, CLOCK).map(|s| s.x as i32) else {
            self.sequence = Default::default();
            return Ok(());
        };
        for (i, (at, alpha)) in pictures_at(t).into_iter().enumerate() {
            if alpha == 0 {
                continue;
            }
            // The two layers are one picture, which fades as a whole.
            let img = match &self.sequence[i] {
                Some(img) => img.clone(),
                None => {
                    let [under, top] = PICTURES[i];
                    let mut img = (*assets.image(under)?).clone();
                    lay(&mut img, &*assets.image(top)?);
                    let img = Arc::new(img);
                    self.sequence[i] = Some(img.clone());
                    img
                }
            };
            let part = (0, 0, img.width, img.height);
            canvas.draw_part(&img, part, at.0, at.1, false, alpha);
        }
        for (i, alpha) in lines_at(t).into_iter().flatten() {
            let (l, Some(words)) = (&LINES[i], seq.words.get(i)) else {
                continue;
            };
            let sheet: Arc<Image> = assets.image(SHEET)?;
            if l.way == Way::Big {
                draw_big(canvas, &sheet, l, alpha);
                continue;
            }
            for (from, to) in cells(l, words, t) {
                let part = (from.0 as u32, from.1 as u32, CELL as u32, CELL as u32);
                canvas.draw_part(&sheet, part, to.0, to.1, false, alpha);
            }
        }
        Ok(())
    }
}

/// Lays `top` over `img`, from the top left.
fn lay(img: &mut Image, top: &Image) {
    let (w, h) = (img.width.min(top.width), img.height.min(top.height));
    for y in 0..h {
        for x in 0..w {
            let d = (y * img.width + x) as usize * 4;
            let s = (y * top.width + x) as usize * 4;
            let (a, b) = (top.rgba[s + 3] as u32, img.rgba[d + 3] as u32);
            let out = a + b * (255 - a) / 255;
            if a == 0 || out == 0 {
                continue;
            }
            for k in 0..3 {
                let under = img.rgba[d + k] as u32 * b * (255 - a) / 255;
                img.rgba[d + k] = ((top.rgba[s + k] as u32 * a + under) / out) as u8;
            }
            img.rgba[d + 3] = out as u8;
        }
    }
}

/// The last line: its whole column, doubled and turned 20 degrees about
/// the middle of the screen.
fn draw_big(canvas: &mut Canvas, sheet: &Arc<Image>, l: &Line, alpha: u8) {
    let (sin, cos) = 20f32.to_radians().sin_cos();
    let at = |x: i32, y: i32| {
        let (dx, dy) = ((x - 640) as f32 * 2.0, (y - 360) as f32 * 2.0);
        [640.0 + dx * cos - dy * sin, 360.0 + dx * sin + dy * cos]
    };
    let (x, y) = l.to;
    let h = l.glyphs * CELL;
    let corners = [at(x, y), at(x + CELL, y), at(x, y + h)];
    let part = (l.from.0 as u32, l.from.1 as u32, CELL as u32, h as u32);
    canvas.draw_sprite(Some(sheet), part, corners, [255, 255, 255, alpha], false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_written_out_and_fade() {
        let words = "ああああ\\ あああ";
        let l = &LINES[0];
        assert_eq!(cells(l, words, 0).len(), 1);
        let all = cells(l, words, l.written);
        assert_eq!(all.len(), 7);
        assert_eq!(all[0], ((1152, 32), (224, 32)));
        // The second column, below the space.
        assert_eq!(all[4], ((1120, 64), (192, 64)));
        assert_eq!(lines_at(6836)[0], Some((0, 128)));
        assert_eq!(lines_at(6836)[1], Some((1, 255)));
    }

    #[test]
    fn pictures_hold_what_their_last_action_left() {
        assert_eq!(pictures_at(0)[0], ((200, 0), 0));
        assert_eq!(pictures_at(4000)[0].1, 255);
        assert_eq!(pictures_at(8000)[0], ((-200, 0), 0));
        assert_eq!(pictures_at(50042)[1], ((-280, 0), 255));
        assert!(LINES.iter().all(|l| l.fade.1 <= LENGTH));
    }
}

//! The ending of なないろリンカネーション: the message overlay of the last
//! card (`Game.50`) and the staff roll (`Game.34`).

use silky_vm::{Flow, Vm};

use super::effects::{clear, scaled, Fx, ENDING, STAFF, STAFF_SCREEN, Z_EFFECT, Z_FLASH, Z_OLD};
use crate::games::apeiria::anim::{Key, Look, Stage, Step, TICK_MS};
use crate::games::apeiria::effects::User;
use crate::games::Call;
use crate::host::{FollowUp, Pause, Runtime, Transition};

/// The picture of handwriting the overlay shows pieces of.
const MOJI: &str = "moji.akb";
/// Width of the rule pictures (they are as big as the screen).
const RULE_WIDTH: u32 = 1280;

/// `Game.50.1(rule, frames, height, width, y, x)`: the piece of the
/// handwriting picture in that rectangle is wiped in, in its place,
/// through the rule picture, over `frames` frames. The rule picture is
/// laid on the piece's top left corner. The piece stays until `50.2`. The
/// script waits for the wipe.
pub fn write_piece(st: &mut Stage, a: [i32; 6], factor: f32) {
    let [rule, frames, h, w, y, x] = a;
    let slot = st.sprites.iter().filter(|s| s.owner == ENDING).count() as u32;
    let mut fx = Fx::new(st, ENDING);
    let part = (
        x.max(0) as u32,
        y.max(0) as u32,
        w.max(1) as u32,
        h.max(1) as u32,
    );
    let id = fx.sprite(
        slot,
        Look::Reveal {
            source: Box::new(Look::part(MOJI, part)),
            rule: rule.max(0) as u32,
            threshold: 0.0,
            erasing: false,
            stride: RULE_WIDTH,
        },
        Z_EFFECT,
    );
    if let Some(Step::Add(s)) = fx.steps.last_mut() {
        s.x = x as f32;
        s.y = y as f32;
    }
    let n = scaled(frames, factor);
    // The rule's values go up to 255 and the edge is as wide again. The
    // step is a whole number (the share of 512 left over is lost), and
    // the end of the key puts the whole picture back.
    let step = if n > 1 { (512 / (n - 1)) as f32 } else { 0.0 };
    let u = fx.user(User::Ramp {
        owner: ENDING,
        sprite: id,
        step,
    });
    fx.play(vec![(id, vec![Key::new(n).show(true).user(u)])], true);
    fx.run();
}

/// Total time of the roll, which is the length of its music.
pub const ROLL_MS: u64 = 130_330;
/// The music of the roll.
const ROLL_MUSIC: &str = "31.WAV";
/// Bit 11 of global 55: the cancel keys may end the roll early.
const CAN_CANCEL: i32 = 0x800;
/// The logo of the roll.
const LOGO: &str = "staff_p8.akb";
/// The slot of the closing picture among the roll's sprites.
const CLOSING_SLOT: u32 = 6;

/// The roll moves its pictures from the clock, thirty steps a second: the
/// step number of `ms` milliseconds into a stage.
fn step_of(ms: u64) -> i32 {
    ((ms as f64) as f32 / (100.0f32 / 3.0)) as i32
}

/// The first millisecond of step `n`.
fn step_start(n: i32) -> u64 {
    let mut ms = (n as f32 * (100.0f32 / 3.0)).ceil() as u64;
    while ms > 0 && step_of(ms - 1) >= n {
        ms -= 1;
    }
    while step_of(ms) < n {
        ms += 1;
    }
    ms
}

/// The ticks (of the stage) of the time `ms`, the first being 1.
fn tick_of(ms: u64) -> i64 {
    (ms.div_ceil(TICK_MS)).max(1) as i64
}

/// The opacity of a picture `n` steps into a fade: `rate` a step, at most
/// 255; going out it is what is left of 255.
fn fade_level(n: i32, rate: f32, out: bool) -> u8 {
    let up = ((n as f32 * rate) as i32).clamp(0, 255);
    (if out { 255 - up } else { up }) as u8
}

/// What one picture of the roll does, as a list of the changes of its
/// opacity and place at times of the roll.
struct Track {
    /// Tick, opacity and place after each change.
    events: Vec<(i64, u8, (i32, i32))>,
    alpha: u8,
    at: (i32, i32),
    start: (u8, (i32, i32)),
}

impl Track {
    fn new(alpha: u8, at: (i32, i32)) -> Self {
        Self {
            events: Vec::new(),
            alpha,
            at,
            start: (alpha, at),
        }
    }

    /// Changes the opacity and the place at `ms` (what stays the same is
    /// given as it is). Changes in the same tick make one.
    fn set(&mut self, ms: u64, alpha: u8, at: (i32, i32)) {
        let t = tick_of(ms);
        self.alpha = alpha;
        self.at = at;
        match self.events.last_mut() {
            Some(last) if last.0 >= t => {
                last.1 = alpha;
                last.2 = at;
            }
            _ => self.events.push((t, alpha, at)),
        }
    }

    fn alpha_at(&mut self, ms: u64, alpha: u8) {
        self.set(ms, alpha, self.at);
    }

    /// A fade from `base` for `len` ms: `rate` opacity a step, going out
    /// when `out`. A step that changes nothing is not made.
    fn fade(&mut self, base: u64, len: u64, rate: f32, out: bool) {
        let mut n = 0;
        while step_start(n) < len {
            let level = fade_level(n, rate, out);
            if level != self.alpha {
                self.alpha_at(base + step_start(n), level);
            }
            n += 1;
        }
    }

    /// Keeps the picture's keys going until `ms`.
    fn hold_until(&mut self, ms: u64) {
        let (a, p) = (self.alpha, self.at);
        self.set(ms, a, p);
    }

    /// The keys that do it: a key for each change, which waits for it.
    fn keys(&self) -> Vec<Key> {
        let (mut alpha, mut at) = self.start;
        let mut tick = 0;
        let mut keys = Vec::new();
        for &(t, a, p) in &self.events {
            // The first key waits one tick less than its time (the clock
            // starts at 1); the others wait from the tick of the one before.
            let wait = if tick == 0 { t - 1 } else { t - tick };
            let mut key = Key::new(1).wait(wait as i32);
            if a != alpha {
                key = key.fade(alpha, a);
            }
            if p != at {
                key = key.moving(at, p);
            }
            keys.push(key);
            tick = t;
            alpha = a;
            at = p;
        }
        keys
    }
}

/// The staff roll on the stage, as the original times it from the clock
/// (thirty steps a second, each with its own opacity or place):
///
/// - 0 to 4 s: `staff_p1.akb` fades in over a second (8.5 a step), stays
///   for two and fades out over one. The screen turns black a second in.
/// - 5 to 10 s: `staff_p2.akb` fades in over two seconds (4.25 a step),
///   stays for two and fades out over one.
/// - 10.33 to 13.33 s: `staff_p3.akb` fades in, stays and fades out, a
///   second each.
/// - 13.33 to 120 s: the strip of credits goes up from just under the
///   screen (1.229375 pixels a step) until its end has left the screen.
/// - 120 s: the logo (`staff_p8.akb`, white lettering) is below the
///   screen. From 121 s it climbs over seven seconds (3.4286 pixels a
///   step) until it is in its place.
/// - 127 to 129 s: the ending's picture fades in (4.25 a step), and the
///   logo goes from white to black from 128 to 129 s; it stays black
///   over the picture. The roll ends at [`ROLL_MS`], when
///   [`leave_screen`] puts what it leaves in its place.
///
/// The pages and the logo lie over the strip and the ending's picture.
pub fn roll(st: &mut Stage, picture: &str, strip: &str) {
    clear(st, STAFF);
    let mut fx = Fx::new(st, STAFF);
    let z = Z_FLASH + 1;
    const HOME: (i32, i32) = (0, 0);
    const STRIP_X: i32 = 352;
    let mut black = Track::new(0, HOME);
    black.alpha_at(1000, 255);
    black.hold_until(ROLL_MS);

    let page = |from: u64, fade_in: (u64, f32), hold: u64, fade_out: u64| {
        let mut t = Track::new(0, HOME);
        t.fade(from, fade_in.0, fade_in.1, false);
        t.alpha_at(from + fade_in.0, 255);
        t.fade(from + fade_in.0 + hold, fade_out, 8.5, true);
        t.alpha_at(from + fade_in.0 + hold + fade_out, 0);
        t
    };
    let p1 = page(0, (1000, 8.5), 2000, 1000);
    let p2 = page(5000, (2000, 4.25), 2000, 1000);
    let p3 = page(10_330, (1000, 8.5), 1000, 1000);

    // The strip goes from 720 to its own height above the top.
    let mut credits = Track::new(255, (STRIP_X, 720));
    let height = 3214;
    let mut y = 720;
    let mut n = 1;
    while y >= -height && step_start(n) < 120_000 - 13_330 {
        let ny = 720 - (n as f32 * 1.229375).trunc() as i32;
        if ny != y {
            y = ny;
            credits.set(13_330 + step_start(n), 255, (STRIP_X, y));
        }
        n += 1;
    }
    credits.alpha_at(120_000, 0);

    // The logo: below the screen from 120 s (a recording shows nothing of
    // it on the screen then), rising from 121 s.
    let mut logo = Track::new(0, (0, 720));
    logo.alpha_at(120_000, 255);
    let mut n = 0;
    while step_start(n) < 7000 {
        let ny = (720 - (n as f32 * 3.4285715).trunc() as i32).max(0);
        if ny != logo.at.1 {
            logo.set(121_000 + step_start(n), 255, (0, ny));
        }
        n += 1;
    }
    logo.set(128_000, 255, HOME);
    let mut keys_logo = logo.keys();

    // The ending's picture.
    let mut closing = Track::new(0, HOME);
    closing.fade(127_000, 2000, 4.25, false);
    closing.alpha_at(129_000, 255);
    closing.hold_until(ROLL_MS);

    let mut timeline: Vec<(u32, Vec<Key>)> = Vec::new();
    let mut add = |fx: &mut Fx, slot: u32, name: Option<&str>, z: i32, t: &Track| {
        let look = match name {
            Some(n) => Look::picture(n),
            None => Look::Fill {
                color: [0, 0, 0, 255],
                w: 1280,
                h: 720,
            },
        };
        let id = fx.sprite(slot, look, z);
        if let Some(Step::Add(s)) = fx.steps.last_mut() {
            s.shown = true;
            s.alpha = t.start.0;
            s.x = t.start.1 .0 as f32;
            s.y = t.start.1 .1 as f32;
        }
        id
    };
    let id = add(&mut fx, 0, None, z, &black);
    timeline.push((id, black.keys()));
    let id = add(&mut fx, 4, Some(strip), z + 1, &credits);
    timeline.push((id, credits.keys()));
    let id = add(&mut fx, CLOSING_SLOT, Some(picture), z + 2, &closing);
    timeline.push((id, closing.keys()));
    for (slot, name, t) in [
        (1, "staff_p1.akb", &p1),
        (2, "staff_p2.akb", &p2),
        (3, "staff_p3.akb", &p3),
    ] {
        let id = add(&mut fx, slot, Some(name), z + 3, t);
        timeline.push((id, t.keys()));
    }
    let id = add(&mut fx, 5, Some(LOGO), z + 3, &logo);
    // The lettering goes from white to black in the second from 128 s.
    let tint = fx.user(User::Tint {
        owner: STAFF,
        sprite: id,
        from: 255,
        to: 0,
    });
    let last = logo.events.last().map_or(0, |e| e.0);
    keys_logo.push(
        Key::new((tick_of(129_000) - tick_of(128_000)) as i32)
            .wait((tick_of(128_000) - last).max(1) as i32)
            .user(tint),
    );
    timeline.push((id, keys_logo));
    // One timeline for all of it; when it is over (or cut short)
    // `leave_screen` takes it away.
    let g = fx.st.id();
    let ids: Vec<u32> = timeline.iter().map(|(id, _)| *id).collect();
    for (id, keys) in timeline {
        fx.steps.push(Step::Keys(id, keys));
    }
    fx.steps.push(Step::Start(g, ids));
    fx.steps.push(Step::Wait(g));
    fx.run();
}

/// What the roll's canvas holds `ms` into the roll, and the colour of the
/// logo's lettering (255 white to 0 black). The pages and the logo are
/// drawn into one canvas in turn: `staff_p1.akb` from the start,
/// `staff_p2.akb` from 4 s, `staff_p3.akb` from 10 s and the logo from
/// 120 s; the lettering goes from white to black in the second from
/// 128 s.
fn canvas_at(ms: u64) -> (&'static str, u8) {
    match ms {
        0..=3_999 => ("staff_p1.akb", 255),
        4_000..=9_999 => ("staff_p2.akb", 255),
        10_000..=119_999 => ("staff_p3.akb", 255),
        _ => {
            let into = ms.clamp(128_000, 129_000) - 128_000;
            (LOGO, (255 - into * 255 / 1000) as u8)
        }
    }
}

/// The roll is over `ms` in (its whole length, or a cancel cut it short):
/// its pictures go, and the screen keeps the closing picture with the
/// canvas laid over it at its own place, at full strength (the pages are
/// opaque, so a roll cut before 120 s leaves the page it was on; at the
/// end it is the closing picture with the black logo). That stays as the
/// screen, under the figures, until something is copied onto the screen.
/// The script decides how long: the extras screen waits for a click, the
/// endings fade the screen out at once.
pub fn leave_screen(st: &mut Stage, ms: u64) {
    let closing = st.slots.get(&(STAFF, CLOSING_SLOT)).copied();
    let picture = closing
        .and_then(|id| st.sprite(id))
        .and_then(|s| match &s.look {
            Look::Picture { name, .. } => Some(name.clone()),
            _ => None,
        });
    clear(st, STAFF);
    let Some(picture) = picture else {
        return;
    };
    clear(st, STAFF_SCREEN);
    let (canvas, tint) = canvas_at(ms);
    let mut fx = Fx::new(st, STAFF_SCREEN);
    for (slot, name, tint) in [(0, picture.as_str(), 255), (1, canvas, tint)] {
        fx.sprite(slot, Look::picture(name), Z_OLD);
        if let Some(Step::Add(s)) = fx.steps.last_mut() {
            s.shown = true;
            s.tint = [tint; 3];
        }
    }
    fx.run();
}

impl Runtime {
    /// `Game.50`: the message overlay of the ending's last card.
    /// 0 prepares it, 1 wipes in a piece of the handwriting (the script
    /// waits), 2 takes it away. With the scenes skipped in the
    /// configuration nothing is done.
    pub(crate) fn nanairo_ending(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        if self.scene_skip() {
            return self.done();
        }
        let f = self.system.settings.effect_scale();
        match c.sub {
            0 | 2 => clear(&mut self.scene.effects, ENDING),
            1 => {
                let a = [c.int(0), c.int(1), c.int(2), c.int(3), c.int(4), c.int(5)];
                write_piece(&mut self.scene.effects, a, f);
                return self.nanairo_effect_wait();
            }
            _ => return None,
        }
        self.done()
    }

    /// `Game.34(picture, strip)`: the staff roll. The music starts, the
    /// pictures play for [`ROLL_MS`] while the script waits, and the
    /// music is stopped after it. A primary click, Enter and the skip mode
    /// do nothing; Escape, Delete, keypad 0 or the secondary click end it
    /// early, but only while bit 11 of global 55 is set (the extras screen
    /// sets it, the endings only for an ending seen before). It leaves 0
    /// on the script's stack (the original's value is not known; the
    /// scripts do not use it).
    pub(crate) fn nanairo_staff(
        &mut self,
        vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        vm.push(0);
        let (Some(picture), Some(strip)) = (c.str(0), c.str(1)) else {
            return self.done();
        };
        // The roll covers the whole screen, the message window too.
        self.scene.text = None;
        self.scene.speaker_name = None;
        roll(&mut self.scene.effects, &picture, &strip);
        let _ = self.play_music_once(ROLL_MUSIC);
        self.roll_locked = vm.var_g(55).int() & CAN_CANCEL == 0;
        self.then = Some(FollowUp::EndStaff(ROLL_MS));
        self.wait_for(Pause::Transition(Transition {
            ms: ROLL_MS as u32,
            rule: None,
            spin: None,
            live: true,
        }))
    }
}

impl Runtime {
    /// The staff roll is over, `ms` in: the music stops and the screen
    /// keeps what the roll leaves (see [`leave_screen`]).
    pub(crate) fn nanairo_staff_end(&mut self, ms: u64) -> Flow {
        self.roll_locked = false;
        self.stop_music();
        leave_screen(&mut self.scene.effects, ms);
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_written_in_its_frames_and_stays() {
        let mut st = Stage::default();
        write_piece(&mut st, [150, 72, 70, 274, 290, 100], 1.0);
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((72..=74).contains(&wait), "{wait}");
        st.advance(36 * TICK_MS);
        let s = &st.sprites[0];
        assert!(
            matches!(&s.look, Look::Reveal { threshold, .. } if *threshold > 200.0 && *threshold < 300.0)
        );
        assert_eq!((s.x, s.y), (100.0, 290.0));
        st.settle();
        assert!(
            matches!(&st.sprites[0].look, Look::Reveal { threshold, .. } if *threshold >= 510.0)
        );
        // The next piece is another sprite; the first stays.
        write_piece(&mut st, [151, 90, 70, 346, 290, 377], 1.0);
        assert_eq!(st.sprites.len(), 2);
        // At the second effect speed the wipe takes half the frames.
        let mut st = Stage::default();
        write_piece(&mut st, [150, 72, 70, 274, 290, 100], 0.5);
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((36..=38).contains(&wait), "{wait}");
    }

    #[test]
    fn the_roll_goes_through_its_stages_and_leaves_nothing() {
        let mut st = Stage::default();
        roll(&mut st, "staff01.akb", "staff_p4.akb");
        let shown = |st: &Stage, name: &str| {
            st.sprites.iter().any(|s| {
                s.shown
                    && s.alpha > 0
                    && matches!(&s.look, Look::Picture { name: n, .. } if n == name)
            })
        };
        st.advance(2_000);
        assert!(shown(&st, "staff_p1.akb") && !shown(&st, "staff01.akb"));
        st.advance(4_000);
        assert!(shown(&st, "staff_p2.akb") && !shown(&st, "staff_p1.akb"));
        st.advance(5_500);
        assert!(shown(&st, "staff_p3.akb"));
        // 60 seconds in, the strip is about a third of the way up.
        st.advance(48_500);
        let strip = st
            .sprites
            .iter()
            .find(|s| matches!(&s.look, Look::Picture { name, .. } if name == "staff_p4.akb"))
            .unwrap();
        assert!(strip.y < -800.0 && strip.y > -1200.0, "{}", strip.y);
        assert_eq!(strip.x, 352.0);
        // The logo is below the screen at 120 s and still low a second later.
        st.advance(60_500);
        assert!(shown(&st, "staff_p8.akb"));
        let at = |st: &Stage| {
            st.sprites
                .iter()
                .find(|s| matches!(&s.look, Look::Picture { name, .. } if name == "staff_p8.akb"))
                .unwrap()
                .y
        };
        assert_eq!(at(&st), 720.0);
        st.advance(1_500);
        let logo = st
            .sprites
            .iter()
            .find(|s| matches!(&s.look, Look::Picture { name, .. } if name == "staff_p8.akb"))
            .unwrap();
        assert!(logo.y > 600.0, "{}", logo.y);
        // The ending's picture is there at the end.
        st.advance(8_000);
        assert!(shown(&st, "staff01.akb"));
        // At its end the roll goes; the closing picture with the black logo
        // stays as the screen, under the figures.
        st.settle();
        leave_screen(&mut st, ROLL_MS);
        assert!(st.sprites.iter().all(|s| s.owner == STAFF_SCREEN));
        let names: Vec<_> = st
            .sprites
            .iter()
            .map(|s| match &s.look {
                Look::Picture { name, .. } => (name.as_str(), s.tint, s.shown, s.alpha),
                _ => panic!("not a picture"),
            })
            .collect();
        assert_eq!(
            names,
            vec![
                ("staff01.akb", [255; 3], true, 255),
                ("staff_p8.akb", [0; 3], true, 255),
            ]
        );
        assert!(st
            .sprites
            .iter()
            .all(|s| (s.x, s.y) == (0.0, 0.0) && crate::games::nanairo::figures::is_under(s)));
        // It is still there after any time.
        st.advance(30_000);
        assert_eq!(st.sprites.len(), 2);
    }

    #[test]
    fn the_canvas_holds_the_last_page_drawn_into_it() {
        assert_eq!(canvas_at(0), ("staff_p1.akb", 255));
        assert_eq!(canvas_at(3_999), ("staff_p1.akb", 255));
        assert_eq!(canvas_at(4_000), ("staff_p2.akb", 255));
        assert_eq!(canvas_at(10_000), ("staff_p3.akb", 255));
        assert_eq!(canvas_at(119_999), ("staff_p3.akb", 255));
        assert_eq!(canvas_at(120_000), ("staff_p8.akb", 255));
        assert_eq!(canvas_at(128_000), ("staff_p8.akb", 255));
        assert_eq!(canvas_at(128_500).1, 128);
        assert_eq!(canvas_at(129_000), ("staff_p8.akb", 0));
        assert_eq!(canvas_at(ROLL_MS), ("staff_p8.akb", 0));
    }

    #[test]
    fn a_cut_roll_leaves_the_page_it_was_on() {
        let mut st = Stage::default();
        roll(&mut st, "staff02.akb", "staff_p4.akb");
        st.advance(60_000);
        st.settle();
        leave_screen(&mut st, 60_000);
        let names: Vec<_> = st
            .sprites
            .iter()
            .filter(|s| s.shown)
            .filter_map(|s| match &s.look {
                Look::Picture { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(names, vec!["staff02.akb", "staff_p3.akb"]);
    }

    #[test]
    fn the_left_screen_stays_until_the_screen_is_copied_over() {
        let mut st = Stage::default();
        roll(&mut st, "staff01.akb", "staff_p4.akb");
        st.settle();
        leave_screen(&mut st, ROLL_MS);
        // The chapter's end keeps it; the next roll plays over it and
        // puts its own in its place.
        crate::games::nanairo::effects::clear_effects(&mut st);
        assert_eq!(st.sprites.len(), 2);
        roll(&mut st, "staff02.akb", "staff_p4.akb");
        assert_eq!(
            st.sprites
                .iter()
                .filter(|s| s.owner == STAFF_SCREEN)
                .count(),
            2
        );
        st.settle();
        leave_screen(&mut st, ROLL_MS);
        assert_eq!(st.sprites.len(), 2);
        assert!(st
            .sprites
            .iter()
            .any(|s| matches!(&s.look, Look::Picture { name, .. } if name == "staff02.akb")));
        // A copy onto the screen takes it away, as does the title.
        crate::games::nanairo::effects::screen_copied(&mut st);
        assert!(st.sprites.is_empty());
        roll(&mut st, "staff01.akb", "staff_p4.akb");
        st.settle();
        leave_screen(&mut st, ROLL_MS);
        crate::games::nanairo::effects::clear_all(&mut st);
        assert!(st.sprites.is_empty());
    }
}

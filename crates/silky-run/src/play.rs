//! `silky-run play`: the game in a window nobody sees, with a plan at the
//! mouse and the keys. The plan is the one the agent takes for the
//! original program (docs/trace.md), so both can be clicked through the
//! same way and photographed at the same places.
//!
//! Time does not run by itself here: every frame is [`FRAME`] ms of game
//! time, and the plan's waits, which are real time under Wine, count as
//! game time at the plan's speed.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use silky_runtime::games::apeiria::keys::Arrow;
use silky_runtime::games::doukyuusei::town::dir;
use silky_runtime::session::{Session, State};
use silky_trace::plan::{Action, Plan};

/// Game time between two frames.
const FRAME: u64 = 16;
/// How long the agent holds a key or a button.
const PRESS_MS: u32 = 120;

pub struct Play {
    session: Session,
    plan: Plan,
    /// What is left to do, and the rest of the wait before it.
    queue: VecDeque<Step>,
    wait: f64,
    /// Real milliseconds of the plan since the last call.
    quiet: f64,
    speed: f64,
    /// Calls the rules have seen.
    seen: usize,
    arrows: u8,
    ctrl: bool,
    shift: bool,
    /// The window's size the plan was written for.
    client: Option<(u32, u32)>,
    shots: PathBuf,
}

/// An action, taken apart where it holds a button for a while.
enum Step {
    Do(Action),
    Press(i32, i32),
    Release(i32, i32),
}

impl Play {
    pub fn new(
        mut session: Session,
        plan: Plan,
        client: Option<(u32, u32)>,
        shots: &Path,
    ) -> Result<Self> {
        // From the first call: start again with recording on.
        session.vm.trace_start();
        session.vm.set_trace_tick(0);
        session.restart()?;
        Ok(Self {
            queue: plan.start.iter().cloned().map(Step::Do).collect(),
            session,
            plan,
            wait: 0.0,
            quiet: 0.0,
            speed: 1.0,
            seen: 0,
            arrows: 0,
            ctrl: false,
            shift: false,
            client,
            shots: shots.to_path_buf(),
        })
    }

    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// Plays until the plan stops, the game ends, or `seconds` of game
    /// time are over; says which.
    pub fn run(&mut self, seconds: u64) -> Result<String> {
        let mut left = seconds as f64 * 1000.0;
        loop {
            self.fire()?;
            while self.wait <= 0.0 {
                let Some(step) = self.queue.pop_front() else {
                    break;
                };
                if let Step::Do(Action::Stop) = step {
                    return Ok(format!("stop at call {}", self.seen));
                }
                self.step(step)?;
                self.fire()?;
            }
            if self.session.state() == State::Ended {
                return Ok(format!("the game ended at call {}", self.seen));
            }
            if left <= 0.0 {
                return Ok(format!("time limit at call {}", self.seen));
            }
            // A frame, or less when the plan goes on sooner.
            let mut ms = FRAME as f64;
            if self.wait > 0.0 {
                ms = ms.min((self.wait * self.speed).ceil());
            }
            self.session.tick(ms as u64)?;
            left -= ms;
            self.wait = (self.wait - ms / self.speed).max(0.0);
            self.quiet += ms / self.speed;
        }
    }

    /// Queues what the new calls, or a quiet spell, set off.
    fn fire(&mut self) -> Result<()> {
        let mut now = Vec::new();
        let calls = self.session.vm.trace_calls();
        if calls.len() > self.seen {
            self.quiet = 0.0;
        }
        for call in &calls[self.seen.min(calls.len())..] {
            let first = call.args.first().map(|a| match a {
                silky_trace::Arg::Int(v) => v.to_string(),
                silky_trace::Arg::Str(s) => s.clone(),
            });
            for (_, actions) in self.plan.on_call(&call.call, first.as_deref()) {
                // Key changes at the head of the list do not wait their
                // turn, as with the agent.
                let mut actions = actions.into_iter().peekable();
                while let Some(a) =
                    actions.next_if(|a| matches!(a, Action::Down(_) | Action::Up(_)))
                {
                    now.push(a);
                }
                self.queue.extend(actions.map(Step::Do));
            }
        }
        self.seen = calls.len();
        for a in now {
            self.step(Step::Do(a))?;
        }
        if let Some(after) = self.plan.idle_after {
            if self.quiet >= f64::from(after) && self.queue.is_empty() && self.seen > 0 {
                self.quiet = 0.0;
                self.queue
                    .extend(self.plan.on_idle().into_iter().map(Step::Do));
            }
        }
        Ok(())
    }

    /// A place in the plan's window as a place on the game's screen.
    fn place(&self, x: i32, y: i32) -> (i32, i32) {
        let (sw, sh) = self.session.screen_size();
        let (w, h) = self.client.unwrap_or((sw, sh));
        // The picture fills the window as far as its shape allows.
        let scale = (f64::from(w) / f64::from(sw)).min(f64::from(h) / f64::from(sh));
        let at = |v: i32, window: u32, screen: u32| {
            let edge = (f64::from(window) - f64::from(screen) * scale) / 2.0;
            ((f64::from(v) - edge) / scale).round() as i32
        };
        (at(x, w, sw), at(y, h, sh))
    }

    fn step(&mut self, step: Step) -> Result<()> {
        let s = &mut self.session;
        match step {
            Step::Press(x, y) => {
                s.pointer_down(x, y)?;
                self.wait = f64::from(PRESS_MS);
                self.queue.push_front(Step::Release(x, y));
            }
            Step::Release(x, y) => s.pointer_up(x, y)?,
            Step::Do(Action::Click(x, y)) => {
                let (x, y) = self.place(x, y);
                self.session.pointer_move(x, y);
                self.wait = 40.0;
                self.queue.push_front(Step::Press(x, y));
            }
            Step::Do(Action::RightClick(x, y)) => {
                let (x, y) = self.place(x, y);
                self.session.pointer_move(x, y);
                self.session.secondary_click()?;
            }
            Step::Do(Action::Move(x, y)) => {
                let (x, y) = self.place(x, y);
                self.session.pointer_move(x, y);
            }
            Step::Do(Action::Wheel(n)) => {
                for _ in 0..n.unsigned_abs() {
                    s.wheel(n > 0)?;
                }
            }
            Step::Do(Action::Key(vk)) => {
                self.key(vk, true)?;
                self.wait = f64::from(PRESS_MS);
                self.queue.push_front(Step::Do(Action::Up(vk)));
            }
            Step::Do(Action::Down(vk)) => self.key(vk, true)?,
            Step::Do(Action::Up(vk)) => self.key(vk, false)?,
            Step::Do(Action::Wait(ms)) => self.wait = f64::from(ms),
            Step::Do(Action::Shot(name)) => {
                let path = self.shots.join(format!("{name}.png"));
                crate::write_png(&path, s.frame()?)
                    .with_context(|| format!("writing {}", path.display()))?;
                println!("shot {name} at call {}", self.seen);
            }
            Step::Do(Action::Speed(f)) => self.speed = f.max(0.001),
            Step::Do(Action::Log(text)) => println!("{text} at call {}", self.seen),
            // Only the original's drawing costs time.
            Step::Do(Action::Draw(_)) | Step::Do(Action::Stop) => {}
        }
        Ok(())
    }

    /// A key by its Windows code goes down or up.
    fn key(&mut self, vk: u8, down: bool) -> Result<()> {
        let arrow = match vk {
            0x25 => Some((Arrow::Left, dir::LEFT)),
            0x26 => Some((Arrow::Up, dir::UP)),
            0x27 => Some((Arrow::Right, dir::RIGHT)),
            0x28 => Some((Arrow::Down, dir::DOWN)),
            _ => None,
        };
        match (vk, arrow) {
            (0x10, _) => self.shift = down,
            (0x11, _) => {
                self.ctrl = down;
                self.session.set_ctrl(down);
            }
            (_, Some((_, bit))) if down => self.arrows |= bit,
            (_, Some((_, bit))) => self.arrows &= !bit,
            _ => {}
        }
        let s = &mut self.session;
        s.set_held_keys(self.arrows, self.shift || self.ctrl);
        if !down {
            return Ok(());
        }
        if let Some((arrow, _)) = arrow {
            if let Some((x, y)) = s.arrow(arrow)? {
                s.pointer_move(x, y);
            }
            return Ok(());
        }
        match vk {
            0x08 if !s.wants_text() => s.backspace_key()?,
            0x0d => s.enter()?,
            0x1b => s.escape()?,
            0x20 => s.space()?,
            0x2e => s.delete_key()?,
            0x60 => s.numpad0()?,
            0x70 => s.f1_key()?,
            0x30..=0x39 | 0x41..=0x5a => {
                let c = char::from(vk);
                let c = if self.shift {
                    c
                } else {
                    c.to_ascii_lowercase()
                };
                s.text_input(&c.to_string());
            }
            _ => {}
        }
        Ok(())
    }
}

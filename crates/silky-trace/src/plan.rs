//! The plan: what is pressed when a call comes, or when no call comes for a
//! while. Rules are matched against each recorded call, so a click or a key
//! comes at the same point of the script on every run. The agent
//! (`tools/trace/agent`, which takes this file by its path) plays a plan on
//! the original program, `silky-run play` on the runtime.
//!
//! ```json
//! {"rules": [
//!    {"on": "Select.2", "do": ["wait 300", "click 640 400"]},
//!    {"on": "message:120", "do": ["up ctrl", "wait 3000", "shot m120", "down ctrl"]},
//!    {"on": "Script.0:END.MES", "do": ["stop"]}
//!  ],
//!  "idle": {"after": 4000, "do": ["click 640 600"]}}
//! ```
//!
//! A plan can also play at random: a number may be a range (`60..1540`), a
//! rule may run some of the lists in `pick`, and the same `seed` gives the
//! same numbers and picks at the same calls.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Click(i32, i32),
    RightClick(i32, i32),
    Move(i32, i32),
    Wheel(i32),
    Key(u8),
    Down(u8),
    Up(u8),
    Wait(u32),
    Shot(String),
    Speed(f64),
    /// Drawing on or off, in a run with `--no-draw`.
    Draw(bool),
    Stop,
    Log(String),
}

pub fn key_code(name: &str) -> Option<u8> {
    let n = name.to_ascii_lowercase();
    Some(match n.as_str() {
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" => 0x12,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "space" => 0x20,
        "tab" => 0x09,
        "backspace" => 0x08,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "home" => 0x24,
        "end" => 0x23,
        "lbutton" => 0x01,
        "rbutton" => 0x02,
        _ => {
            if let Some(f) = n.strip_prefix('f').and_then(|d| d.parse::<u8>().ok()) {
                if (1..=12).contains(&f) {
                    return Some(0x6F + f);
                }
            }
            if n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric() {
                return Some(n.to_ascii_uppercase().as_bytes()[0]);
            }
            if let Some(h) = n.strip_prefix("0x") {
                return u8::from_str_radix(h, 16).ok();
            }
            return None;
        }
    })
}

pub fn parse_action(text: &str) -> Result<Action, String> {
    let mut w = text.split_whitespace();
    let verb = w.next().ok_or("empty action")?;
    let rest: Vec<&str> = w.collect();
    let int = |i: usize| -> Result<i32, String> {
        rest.get(i)
            .and_then(|s| s.parse().ok())
            .ok_or(format!("{text:?}: number expected"))
    };
    let key = || -> Result<u8, String> {
        rest.first()
            .and_then(|k| key_code(k))
            .ok_or(format!("{text:?}: unknown key"))
    };
    Ok(match verb {
        "click" => Action::Click(int(0)?, int(1)?),
        "rclick" => Action::RightClick(int(0)?, int(1)?),
        "move" => Action::Move(int(0)?, int(1)?),
        "wheel" => Action::Wheel(int(0)?),
        "key" => Action::Key(key()?),
        "down" => Action::Down(key()?),
        "up" => Action::Up(key()?),
        "wait" => Action::Wait(int(0)?.max(0) as u32),
        "shot" => Action::Shot(
            rest.first()
                .ok_or(format!("{text:?}: name expected"))?
                .to_string(),
        ),
        "speed" => Action::Speed(
            rest.first()
                .and_then(|s| s.parse().ok())
                .ok_or(format!("{text:?}: factor expected"))?,
        ),
        "draw" => match rest.first() {
            Some(&"on") => Action::Draw(true),
            Some(&"off") => Action::Draw(false),
            _ => return Err(format!("{text:?}: on or off expected")),
        },
        "stop" => Action::Stop,
        "log" => Action::Log(rest.join(" ")),
        _ => return Err(format!("unknown action {text:?}")),
    })
}

/// `Class`, `Class.sub` or a kind (`message`), with an optional first
/// argument after a colon, as `silky-run diff --from` takes it.
#[derive(Debug, Clone)]
pub struct Pattern {
    name: String,
    arg: Option<String>,
}

impl Pattern {
    pub fn parse(s: &str) -> Pattern {
        match s.split_once(':') {
            Some((n, a)) => Pattern {
                name: n.to_string(),
                arg: Some(a.to_string()),
            },
            None => Pattern {
                name: s.to_string(),
                arg: None,
            },
        }
    }

    /// Whether a call of this name, with this first argument, matches.
    pub fn matches(&self, name: &str, first: Option<&str>) -> bool {
        let rest = name.strip_prefix(self.name.as_str());
        rest.is_some_and(|r| r.is_empty() || r.starts_with('.'))
            && self.arg.as_deref().is_none_or(|a| first == Some(a))
    }
}

pub struct Rule {
    pub on: Pattern,
    /// Fire only at this match (1 = the first), else at every match from
    /// it on, up to `times` times.
    pub nth: u32,
    pub times: u32,
    pub todo: Todo,
    pub seen: u32,
    pub fired: u32,
}

pub struct Plan {
    pub rules: Vec<Rule>,
    pub idle_after: Option<u32>,
    pub idle: Todo,
    pub idled: u32,
    /// Actions run once at the start, before any call.
    pub start: Vec<Action>,
    pub seed: u64,
}

/// SplitMix64: small, and the same everywhere.
struct Random(u64);

impl Random {
    /// The numbers of one firing: they depend on nothing that came before,
    /// so an idle spell more or less does not change the rest of the run.
    fn new(seed: u64, rule: usize, fired: u32) -> Random {
        let mut r = Random(seed ^ ((rule as u64) << 32 | u64::from(fired)));
        r.next();
        r
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from `a` to `b`, both included.
    fn within(&mut self, a: i64, b: i64) -> i64 {
        a + (self.next() % (b - a + 1).max(1) as u64) as i64
    }
}

/// `3..8` or `3`.
fn range(s: &str) -> Option<(i64, i64)> {
    let (a, b) = match s.split_once("..") {
        Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
        None => {
            let n = s.parse().ok()?;
            (n, n)
        }
    };
    (a <= b).then_some((a, b))
}

/// What a rule does: a list of actions, then some lists out of `pick`.
#[derive(Debug, Clone, Default)]
pub struct Todo {
    first: Vec<String>,
    pick: Vec<(u64, Vec<String>)>,
    picks: (i64, i64),
}

fn action_texts(v: Option<&Value>) -> Result<Vec<String>, String> {
    let list: Vec<&str> = match v {
        None => Vec::new(),
        Some(Value::String(s)) => vec![s],
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| x.as_str().ok_or("action must be a string"))
            .collect::<Result<_, _>>()?,
        _ => return Err("bad action list".into()),
    };
    Ok(list
        .iter()
        .flat_map(|s| s.split(';'))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

/// Reads an action, with a number put in for each range.
fn roll(text: &str, random: &mut Random) -> Result<Action, String> {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| match range(w) {
            Some((a, b)) if w.contains("..") => random.within(a, b).to_string(),
            _ => w.to_string(),
        })
        .collect();
    parse_action(&words.join(" "))
}

impl Todo {
    fn parse(v: Option<&Value>) -> Result<Todo, String> {
        let Some(v) = v else {
            return Ok(Todo::default());
        };
        let mut pick = Vec::new();
        for p in v
            .get("pick")
            .map(|p| p.as_array().ok_or("pick must be a list"))
            .transpose()?
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            pick.push(match p {
                Value::Object(o) => (
                    o.get("weight").and_then(Value::as_u64).unwrap_or(1),
                    action_texts(o.get("do"))?,
                ),
                _ => (1, action_texts(Some(p))?),
            });
        }
        let picks = match v.get("picks") {
            None => (1, 1),
            Some(Value::String(s)) => range(s).ok_or(format!("bad picks {s:?}"))?,
            Some(n) => {
                let n = n.as_i64().ok_or("bad picks")?;
                (n, n)
            }
        };
        if !pick.is_empty() && pick.iter().all(|p| p.0 == 0) {
            return Err("every pick has weight 0".into());
        }
        let todo = Todo {
            first: action_texts(v.get("do"))?,
            pick,
            picks,
        };
        todo.all()?;
        Ok(todo)
    }

    /// Every action it may run, whatever the picks (ranges at any number).
    pub fn all(&self) -> Result<Vec<Action>, String> {
        let mut random = Random(0);
        self.first
            .iter()
            .chain(self.pick.iter().flat_map(|p| &p.1))
            .map(|t| roll(t, &mut random))
            .collect()
    }

    fn actions(&self, random: &mut Random) -> Vec<Action> {
        let mut texts: Vec<&String> = self.first.iter().collect();
        let total: u64 = self.pick.iter().map(|p| p.0).sum();
        if total > 0 {
            for _ in 0..random.within(self.picks.0, self.picks.1) {
                let mut at = random.next() % total;
                for (weight, list) in &self.pick {
                    if at < *weight {
                        texts.extend(list);
                        break;
                    }
                    at -= weight;
                }
            }
        }
        // `parse` has read them all once.
        texts.iter().filter_map(|t| roll(t, random).ok()).collect()
    }
}

impl Plan {
    pub fn parse(v: &Value) -> Result<Plan, String> {
        let mut rules = Vec::new();
        for r in v
            .get("rules")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            let on = r
                .get("on")
                .and_then(Value::as_str)
                .ok_or("rule without on")?;
            let nth = r.get("nth").and_then(Value::as_u64).unwrap_or(1) as u32;
            let times = r
                .get("times")
                .and_then(Value::as_u64)
                .map(|t| t as u32)
                .unwrap_or(
                    // A rule with an `nth` fires once unless told otherwise.
                    if r.get("nth").is_some() { 1 } else { u32::MAX },
                );
            rules.push(Rule {
                on: Pattern::parse(on),
                nth,
                times,
                todo: Todo::parse(Some(r))?,
                seen: 0,
                fired: 0,
            });
        }
        let idle = v.get("idle");
        Ok(Plan {
            rules,
            idle_after: idle
                .and_then(|i| i.get("after"))
                .and_then(Value::as_u64)
                .map(|n| n as u32),
            idle: Todo::parse(idle)?,
            idled: 0,
            start: action_texts(v.get("start"))?
                .iter()
                .map(|t| parse_action(t))
                .collect::<Result<_, _>>()?,
            seed: v.get("seed").and_then(Value::as_u64).unwrap_or(0),
        })
    }

    /// The actions a call sets off, in rule order: its name and its first
    /// argument as text.
    pub fn on_call(&mut self, name: &str, first: Option<&str>) -> Vec<(usize, Vec<Action>)> {
        let mut out = Vec::new();
        for (i, r) in self.rules.iter_mut().enumerate() {
            if r.fired >= r.times || !r.on.matches(name, first) {
                continue;
            }
            r.seen += 1;
            if r.seen >= r.nth {
                r.fired += 1;
                let mut random = Random::new(self.seed, i + 1, r.fired);
                out.push((i, r.todo.actions(&mut random)));
            }
        }
        out
    }

    /// The actions of an idle spell.
    pub fn on_idle(&mut self) -> Vec<Action> {
        self.idled += 1;
        self.idle
            .actions(&mut Random::new(self.seed, 0, self.idled))
    }

    /// Every action the plan may run.
    pub fn all(&self) -> Vec<Action> {
        self.rules
            .iter()
            .map(|r| &r.todo)
            .chain([&self.idle])
            .flat_map(|t| t.all().unwrap_or_default())
            .chain(self.start.iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patterns() {
        let m = |p: &str, name, first| Pattern::parse(p).matches(name, first);
        assert!(m("Game", "Game.16", Some("1")));
        assert!(m("Game.16:1", "Game.16", Some("1")));
        assert!(!m("Game.1", "Game.16", Some("1")));
        assert!(!m("Game.16:0", "Game.16", Some("1")));
        assert!(!m("Game.16:0", "Game.16", None));
    }

    #[test]
    fn random_play_repeats_with_its_seed() {
        let plan = |seed: u64| {
            let plan = json!({"seed": seed, "rules": [
                {"on": "Game.16", "do": "wait 500", "picks": "2..4", "pick": [
                    "click 60..1540 200..1000",
                    {"weight": 0, "do": "stop"},
                    {"weight": 3, "do": "down up; wait 300..2500; up up"}
                ]}
            ], "idle": {"after": 100, "do": "click 1..900 5"}});
            Plan::parse(&plan).unwrap()
        };
        let play = |seed: u64, idle: bool| {
            let mut p = plan(seed);
            let mut out = Vec::new();
            for _ in 0..40 {
                if idle {
                    assert_eq!(p.on_idle().len(), 1);
                }
                let fired = p.on_call("Game.16", None);
                assert_eq!(fired[0].1[0], Action::Wait(500));
                assert!((3..=13).contains(&fired[0].1.len()));
                out.extend(fired[0].1.clone());
            }
            out
        };
        // Idle spells do not change what the rules do.
        assert_eq!(play(7, false), play(7, true));
        assert_ne!(play(7, false), play(8, false));
        for a in play(7, false) {
            match a {
                Action::Click(x, y) => {
                    assert!((60..=1540).contains(&x) && (200..=1000).contains(&y))
                }
                Action::Wait(n) => assert!((300..=2500).contains(&n)),
                Action::Down(k) | Action::Up(k) => assert_eq!(k, 0x26),
                a => panic!("{a:?}"),
            }
        }
        assert!(plan(7).all().contains(&Action::Stop));
    }

    #[test]
    fn bad_plans() {
        for bad in [
            json!({"rules": [{"on": "A", "do": "click 9..1 5"}]}),
            json!({"rules": [{"on": "A", "pick": ["jump"]}]}),
            json!({"rules": [{"on": "A", "pick": [], "picks": "x"}]}),
        ] {
            assert!(Plan::parse(&bad).is_err(), "{bad}");
        }
    }
}

//! The plan: what the agent does when a call comes, or when no call comes
//! for a while. Rules are matched against each recorded call inside the
//! program, so a click or a key comes at the same point of the script on
//! every run.
//!
//! ```json
//! {"rules": [
//!    {"on": "Select.2", "do": ["wait 300", "click 640 400"]},
//!    {"on": "message:120", "do": ["up ctrl", "wait 3000", "shot m120", "down ctrl"]},
//!    {"on": "Script.0:END.MES", "do": ["stop"]}
//!  ],
//!  "idle": {"after": 4000, "do": ["click 640 600"]}}
//! ```

use serde_json::Value;

use crate::spec::Call;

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

    pub fn matches(&self, call: &Call) -> bool {
        let name_ok = call.name == self.name
            || (call.name.len() > self.name.len()
                && call.name.starts_with(&self.name)
                && call.name.as_bytes()[self.name.len()] == b'.');
        if !name_ok {
            return false;
        }
        match &self.arg {
            None => true,
            Some(a) => call.args.first().map(|v| v.text() == *a).unwrap_or(false),
        }
    }
}

pub struct Rule {
    pub on: Pattern,
    /// Fire only at this match (1 = the first), else at every match from
    /// it on, up to `times` times.
    pub nth: u32,
    pub times: u32,
    pub actions: Vec<Action>,
    pub seen: u32,
    pub fired: u32,
}

pub struct Plan {
    pub rules: Vec<Rule>,
    pub idle_after: Option<u32>,
    pub idle: Vec<Action>,
    /// Actions run once at the start, before any call.
    pub start: Vec<Action>,
}

fn actions(v: Option<&Value>) -> Result<Vec<Action>, String> {
    match v {
        None => Ok(Vec::new()),
        Some(Value::String(s)) => s
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(parse_action)
            .collect(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| parse_action(x.as_str().ok_or("action must be a string")?))
            .collect(),
        _ => Err("bad action list".into()),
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
                actions: actions(r.get("do"))?,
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
            idle: actions(idle.and_then(|i| i.get("do")))?,
            start: actions(v.get("start"))?,
        })
    }

    /// The actions the call sets off, in rule order.
    pub fn on_call(&mut self, call: &Call) -> Vec<(usize, Vec<Action>)> {
        let mut out = Vec::new();
        for (i, r) in self.rules.iter_mut().enumerate() {
            if r.fired >= r.times || !r.on.matches(call) {
                continue;
            }
            r.seen += 1;
            if r.seen >= r.nth {
                r.fired += 1;
                out.push((i, r.actions.clone()));
            }
        }
        out
    }
}

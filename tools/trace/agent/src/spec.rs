//! The probe spec (docs/trace.md) read inside the program: expressions over
//! the registers and memory, the script's value stack, and the breakpoints
//! that turn a stop into a call. Same fields and meaning as
//! tools/trace/probe.py.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::win;

#[derive(Debug, Clone)]
pub enum Expr {
    Num(u32),
    Reg(usize),
    Deref(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
}

pub type Regs = [u32; 10];

fn reg_index(name: &str) -> Option<usize> {
    win::REGS.iter().position(|(n, _)| *n == name)
}

/// `esp+4`, `[esp+8]`, `[[ecx+0x10]+4]`.
pub fn parse_expr(text: &str) -> Result<Expr, String> {
    let mut tokens = Vec::new();
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if b"[]+-".contains(&c) {
            tokens.push((c as char).to_string());
            i += 1;
        } else if c.is_ascii_alphanumeric() {
            let s = i;
            while i < b.len() && b[i].is_ascii_alphanumeric() {
                i += 1;
            }
            tokens.push(text[s..i].to_string());
        } else {
            return Err(format!("cannot read expression {text:?}"));
        }
    }
    let mut pos = 0;
    let e = expr(&tokens, &mut pos, text)?;
    if pos != tokens.len() {
        return Err(format!("trailing text in {text:?}"));
    }
    Ok(e)
}

fn expr(t: &[String], pos: &mut usize, text: &str) -> Result<Expr, String> {
    let mut node = term(t, pos, text)?;
    while *pos < t.len() && (t[*pos] == "+" || t[*pos] == "-") {
        let op = t[*pos].clone();
        *pos += 1;
        let right = term(t, pos, text)?;
        node = if op == "+" {
            Expr::Add(Box::new(node), Box::new(right))
        } else {
            Expr::Sub(Box::new(node), Box::new(right))
        };
    }
    Ok(node)
}

fn term(t: &[String], pos: &mut usize, text: &str) -> Result<Expr, String> {
    let tok = t
        .get(*pos)
        .ok_or_else(|| format!("unfinished expression {text:?}"))?;
    *pos += 1;
    if tok == "[" {
        let inner = expr(t, pos, text)?;
        if t.get(*pos).map(String::as_str) != Some("]") {
            return Err(format!("missing ] in {text:?}"));
        }
        *pos += 1;
        return Ok(Expr::Deref(Box::new(inner)));
    }
    if let Some(r) = reg_index(tok) {
        return Ok(Expr::Reg(r));
    }
    parse_num(tok)
        .map(Expr::Num)
        .ok_or_else(|| format!("cannot read {tok:?} in {text:?}"))
}

pub fn parse_num(s: &str) -> Option<u32> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(h, 16).ok()
    } else {
        s.parse::<i64>().ok().map(|v| v as u32)
    }
}

fn num_value(v: &Value) -> Option<u32> {
    match v {
        Value::Number(n) => n.as_i64().map(|v| v as u32),
        Value::String(s) => parse_num(s),
        _ => None,
    }
}

// ---- memory ----------------------------------------------------------------

pub fn readable(addr: u32, len: usize) -> bool {
    addr >= 0x1000 && unsafe { win::IsBadReadPtr(addr as usize as *const _, len.max(1)) } == 0
}

pub fn u32_at(addr: u32) -> Result<u32, String> {
    if !readable(addr, 4) {
        return Err(format!("read at {addr:#x}"));
    }
    Ok(unsafe { std::ptr::read_unaligned(addr as usize as *const u32) })
}

fn bytes_at(addr: u32, len: usize) -> Result<Vec<u8>, String> {
    if len == 0 {
        return Ok(Vec::new());
    }
    if !readable(addr, len) {
        return Err(format!("read at {addr:#x}"));
    }
    Ok(unsafe { std::slice::from_raw_parts(addr as usize as *const u8, len) }.to_vec())
}

fn cstr_at(addr: u32, cp: u32) -> Result<String, String> {
    let mut out = Vec::new();
    while out.len() < 4096 {
        let b = bytes_at(addr + out.len() as u32, 1)?[0];
        if b == 0 {
            break;
        }
        out.push(b);
    }
    Ok(win::decode(&out, cp))
}

fn wstr_at(addr: u32) -> Result<String, String> {
    let mut out = Vec::new();
    while out.len() < 4096 {
        let b = bytes_at(addr + 2 * out.len() as u32, 2)?;
        let w = u16::from_le_bytes([b[0], b[1]]);
        if w == 0 {
            break;
        }
        out.push(w);
    }
    Ok(String::from_utf16_lossy(&out))
}

/// An MSVC `std::string`: the text inline in its first 16 bytes while the
/// capacity (at +0x14) is 15 or less, else pointed to; the length at +0x10.
fn msvc_string(addr: u32, cp: u32) -> Result<String, String> {
    let size = u32_at(addr + 0x10)?;
    let cap = u32_at(addr + 0x14)?;
    let data = if cap <= 15 { addr } else { u32_at(addr)? };
    Ok(win::decode(
        &bytes_at(data, size.min(1 << 16) as usize)?,
        cp,
    ))
}

pub fn eval(e: &Expr, regs: &Regs) -> Result<u32, String> {
    Ok(match e {
        Expr::Num(n) => *n,
        Expr::Reg(r) => regs[*r],
        Expr::Deref(inner) => u32_at(eval(inner, regs)?)?,
        Expr::Add(a, b) => eval(a, regs)?.wrapping_add(eval(b, regs)?),
        Expr::Sub(a, b) => eval(a, regs)?.wrapping_sub(eval(b, regs)?),
    })
}

// ---- values ----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Int(i32),
    Str(String),
}

impl Val {
    pub fn json(&self) -> String {
        match self {
            Val::Int(n) => n.to_string(),
            Val::Str(s) => win::json_str(s),
        }
    }
    pub fn text(&self) -> String {
        match self {
            Val::Int(n) => n.to_string(),
            Val::Str(s) => s.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Int,
    Str,
    WStr,
    String,
}

#[derive(Debug, Clone)]
struct Arg {
    expr: Expr,
    kind: Kind,
    cp: u32,
}

impl Arg {
    fn parse(v: &Value, cp: u32) -> Result<Arg, String> {
        let (read, kind, enc) = match v {
            Value::String(s) => (s.clone(), "int".to_string(), None),
            Value::Object(o) => (
                o.get("read")
                    .and_then(Value::as_str)
                    .ok_or("argument without read")?
                    .to_string(),
                o.get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("int")
                    .to_string(),
                o.get("encoding")
                    .and_then(Value::as_str)
                    .map(win::code_page),
            ),
            _ => return Err("bad argument".into()),
        };
        let kind = match kind.as_str() {
            "int" => Kind::Int,
            "str" => Kind::Str,
            "wstr" => Kind::WStr,
            "string" => Kind::String,
            k => return Err(format!("unknown type {k}")),
        };
        Ok(Arg {
            expr: parse_expr(&read)?,
            kind,
            cp: enc.unwrap_or(cp),
        })
    }

    fn value(&self, regs: &Regs) -> Result<Val, String> {
        let v = eval(&self.expr, regs)?;
        Ok(match self.kind {
            Kind::Int => Val::Int(v as i32),
            Kind::Str => Val::Str(cstr_at(v, self.cp)?),
            Kind::WStr => Val::Str(wstr_at(v)?),
            Kind::String => Val::Str(msvc_string(v, self.cp)?),
        })
    }
}

/// The script's value stack, a vector of fixed-size elements.
#[derive(Debug, Clone)]
pub struct Stack {
    vector: Expr,
    size: u32,
    kind: u32,
    int: u32,
    str: u32,
    kinds: HashMap<u32, Kind>,
    cp: u32,
    limit: u32,
}

impl Stack {
    fn parse(v: &Value, cp: u32) -> Result<Stack, String> {
        let get = |k: &str, d: Option<u32>| -> Result<u32, String> {
            v.get(k)
                .and_then(num_value)
                .or(d)
                .ok_or(format!("stack.{k} missing"))
        };
        let mut kinds = HashMap::new();
        for (k, name) in v
            .get("kinds")
            .and_then(Value::as_object)
            .ok_or("stack.kinds missing")?
        {
            let kind = match name.as_str() {
                Some("str") => Kind::Str,
                _ => Kind::Int,
            };
            kinds.insert(parse_num(k).ok_or("bad kind")?, kind);
        }
        Ok(Stack {
            vector: parse_expr(
                v.get("vector")
                    .and_then(Value::as_str)
                    .ok_or("stack.vector missing")?,
            )?,
            size: get("size", None)?,
            kind: get("kind", Some(0))?,
            int: get("int", Some(4))?,
            str: get("str", None)?,
            kinds,
            cp: v
                .get("encoding")
                .and_then(Value::as_str)
                .map(win::code_page)
                .unwrap_or(cp),
            limit: get("limit", Some(64))?,
        })
    }

    /// The newest `limit` values, oldest first.
    fn read(&self, regs: &Regs, limit: u32) -> Result<Vec<Val>, String> {
        let vec = eval(&self.vector, regs)?;
        let begin = u32_at(vec)?;
        let end = u32_at(vec + 4)?;
        let n = (end.wrapping_sub(begin) as i32) / self.size as i32;
        if !(0..=100000).contains(&n) {
            return Err(format!("stack of {n} values"));
        }
        let n = n as u32;
        let mut out = Vec::new();
        for i in n.saturating_sub(limit)..n {
            let e = begin + i * self.size;
            let k = u32_at(e + self.kind)?;
            out.push(match self.kinds.get(&k) {
                Some(Kind::Str) => Val::Str(msvc_string(e + self.str, self.cp)?),
                Some(_) => Val::Int(u32_at(e + self.int)? as i32),
                None => Val::Str(format!("?kind {k}")),
            });
        }
        Ok(out)
    }
}

/// One recorded call, before it is written out.
#[derive(Debug, Clone)]
pub struct Call {
    pub script: Option<Val>,
    pub pc: Option<u32>,
    pub name: String,
    pub args: Vec<Val>,
}

impl Call {
    pub fn json(&self, tick: Option<u64>) -> String {
        let mut s = String::from("{");
        if let Some(t) = tick {
            s += &format!("\"tick\":{t},");
        }
        if let Some(v) = &self.script {
            s += &format!("\"script\":{},", v.json());
        }
        if let Some(pc) = self.pc {
            s += &format!("\"pc\":{pc},");
        }
        s += &format!("\"call\":{}", win::json_str(&self.name));
        if !self.args.is_empty() {
            let a: Vec<String> = self.args.iter().map(Val::json).collect();
            s += &format!(",\"args\":[{}]", a.join(","));
        }
        s.push('}');
        s
    }
}

pub struct Breakpoint {
    pub at: u32,
    /// This place is after the call: the value on top of the stack is
    /// what the last call left for the script.
    result: bool,
    call: String,
    call_by: Option<(Expr, HashMap<u32, String>)>,
    stack: Option<Stack>,
    sub: Option<Expr>,
    args: Vec<Arg>,
    by_sub: HashMap<i32, Vec<Arg>>,
    script: Option<Arg>,
    pc: Option<Expr>,
    only: Option<(Expr, HashSet<u32>)>,
    /// Stops `only` left out.
    pub left_out: AtomicU64,
    hold: Option<String>,
    join: Option<String>,
    drop: Option<String>,
    take: Option<(String, HashSet<String>)>,
}

impl Breakpoint {
    fn parse(v: &Value, cp: u32, stack: Option<&Stack>) -> Result<Breakpoint, String> {
        let at = v
            .get("at")
            .and_then(num_value)
            .ok_or("breakpoint without at")?;
        let result = v.get("result").and_then(Value::as_bool) == Some(true);
        if result && stack.is_none() {
            return Err(format!(
                "breakpoint {at:#x}: result needs the top level stack"
            ));
        }
        // Another place in the program may keep the stack elsewhere.
        let mut stack = match stack {
            Some(s) if result || v.get("stack").and_then(Value::as_bool) == Some(true) => {
                Some(s.clone())
            }
            _ => None,
        };
        if let (Some(s), Some(at)) = (&mut stack, v.get("vector").and_then(Value::as_str)) {
            s.vector = parse_expr(at)?;
        }
        let (call, call_by) = match v.get("call") {
            None if result => ("result".to_string(), None),
            Some(Value::String(s)) => (s.clone(), None),
            Some(Value::Object(o)) => {
                let read = parse_expr(
                    o.get("read")
                        .and_then(Value::as_str)
                        .ok_or("call.read missing")?,
                )?;
                let mut names = HashMap::new();
                for (k, n) in o
                    .get("names")
                    .and_then(Value::as_object)
                    .ok_or("call.names missing")?
                {
                    names.insert(
                        parse_num(k).ok_or("bad name key")?,
                        n.as_str().unwrap_or("?").to_string(),
                    );
                }
                ("?".to_string(), Some((read, names)))
            }
            _ => return Err(format!("breakpoint {at:#x} without call")),
        };
        let args = |v: Option<&Value>| -> Result<Vec<Arg>, String> {
            v.and_then(Value::as_array)
                .map(|a| a.iter().map(|x| Arg::parse(x, cp)).collect())
                .unwrap_or(Ok(Vec::new()))
        };
        let mut by_sub = HashMap::new();
        if let Some(o) = v.get("by_sub").and_then(Value::as_object) {
            for (k, a) in o {
                by_sub.insert(parse_num(k).ok_or("bad by_sub key")? as i32, args(Some(a))?);
            }
        }
        let expr = |k: &str| -> Result<Option<Expr>, String> {
            v.get(k).and_then(Value::as_str).map(parse_expr).transpose()
        };
        let only = match v.get("only") {
            Some(o) => Some((
                parse_expr(
                    o.get("read")
                        .and_then(Value::as_str)
                        .ok_or("only.read missing")?,
                )?,
                o.get("is")
                    .and_then(Value::as_array)
                    .ok_or("only.is missing")?
                    .iter()
                    .filter_map(num_value)
                    .collect(),
            )),
            None => None,
        };
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let take = v.get("carry").map(|c| {
            (
                c.get("hold")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                c.get("calls")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
            )
        });
        Ok(Breakpoint {
            at,
            result,
            call,
            call_by,
            stack,
            sub: expr("sub")?,
            args: args(v.get("args"))?,
            by_sub,
            script: v.get("script").map(|a| Arg::parse(a, cp)).transpose()?,
            pc: expr("pc")?,
            only,
            left_out: AtomicU64::new(0),
            hold: s("hold"),
            join: s("join"),
            drop: s("drop"),
            take,
        })
    }

    pub fn label(&self) -> &str {
        &self.call
    }

    pub fn is_result(&self) -> bool {
        self.result
    }

    /// At a `result` stop: what the last call left for the script. None
    /// when the stop is not one of `only`, or the stack is empty.
    pub fn returned(&self, regs: &Regs) -> Result<Option<Val>, String> {
        if let Some((e, set)) = &self.only {
            if !set.contains(&eval(e, regs)?) {
                return Ok(None);
            }
        }
        let stack = self.stack.as_ref().ok_or("no stack")?;
        Ok(stack.read(regs, 1)?.pop())
    }

    /// The call at this stop, or None when the stop records nothing.
    pub fn record(
        &self,
        regs: &Regs,
        held: &mut HashMap<String, Vec<Val>>,
    ) -> Result<Option<Call>, String> {
        let mut carried = Vec::new();
        if let Some((h, _)) = &self.take {
            carried = held.remove(h).unwrap_or_default();
        }
        if let Some(d) = &self.drop {
            held.remove(d);
        }
        if let Some((e, set)) = &self.only {
            if !set.contains(&eval(e, regs)?) {
                self.left_out.fetch_add(1, Ordering::Relaxed);
                return Ok(None);
            }
        }
        let mut name = self.call.clone();
        if let Some((e, names)) = &self.call_by {
            let v = eval(e, regs)?;
            name = names.get(&v).cloned().unwrap_or_else(|| format!("?{v:#x}"));
        }
        let mut args = &self.args;
        if let Some(e) = &self.sub {
            let sub = eval(e, regs)? as i32;
            name = format!("{name}.{sub}");
            if let Some(a) = self.by_sub.get(&sub) {
                args = a;
            }
        }
        let script = self.script.as_ref().map(|a| a.value(regs)).transpose()?;
        let pc = self.pc.as_ref().map(|e| eval(e, regs)).transpose()?;
        if let Some(stack) = &self.stack {
            let mut values = stack.read(regs, stack.limit)?;
            if let Some(Val::Int(sub)) = values.last() {
                name = format!("{name}.{sub}");
                values.pop();
            }
            if let Some((_, calls)) = &self.take {
                if calls.contains(&name) {
                    values.extend(carried);
                }
            }
            return Ok(Some(Call {
                script,
                pc,
                name,
                args: values,
            }));
        }
        let mut values = args
            .iter()
            .map(|a| a.value(regs))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(h) = &self.hold {
            if let (Some(j), Some(prev)) = (&self.join, held.get(h)) {
                if prev.len() == values.len() {
                    values = prev
                        .iter()
                        .zip(values)
                        .map(|(a, b)| match (a, &b) {
                            (Val::Str(a), Val::Str(b)) => Val::Str(format!("{a}{j}{b}")),
                            _ => b,
                        })
                        .collect();
                }
            }
            held.insert(h.clone(), values);
            return Ok(None);
        }
        Ok(Some(Call {
            script,
            pc,
            name,
            args: values,
        }))
    }
}

pub struct Spec {
    pub name: String,
    /// SHA-256 of the programs the addresses are for; empty when the spec
    /// does not say.
    pub sha256: Vec<String>,
    pub image_base: u32,
    pub breakpoints: Vec<Breakpoint>,
}

impl Spec {
    pub fn parse(v: &Value) -> Result<Spec, String> {
        let cp = win::code_page(v.get("encoding").and_then(Value::as_str).unwrap_or("cp932"));
        let stack = v.get("stack").map(|s| Stack::parse(s, cp)).transpose()?;
        let breakpoints = v
            .get("breakpoints")
            .and_then(Value::as_array)
            .ok_or("spec without breakpoints")?
            .iter()
            .map(|b| Breakpoint::parse(b, cp, stack.as_ref()))
            .collect::<Result<Vec<_>, _>>()?;
        let sha256 = match v.get("sha256") {
            Some(Value::String(s)) => vec![s.to_ascii_lowercase()],
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_ascii_lowercase)
                .collect(),
            None | Some(Value::Null) => Vec::new(),
            _ => return Err("sha256 must be a string or a list of strings".into()),
        };
        Ok(Spec {
            sha256,
            name: v
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("spec")
                .to_string(),
            image_base: v.get("image_base").and_then(num_value).unwrap_or(0x40_0000),
            breakpoints,
        })
    }
}

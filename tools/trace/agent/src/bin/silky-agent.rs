//! Starts an original Silky's engine program with the agent DLL loaded,
//! waits for the run to end, and writes the calls it recorded as a
//! silky-trace document (docs/trace.md).
//!
//!     silky-agent.exe --exe Z:/g/game.exe --spec spec.json --out orig.json \
//!         --speed 4 --ctrl --until Script.0:END.MES --seconds 600
//!
//! The program is held at its entry point (a two-byte loop) while the DLL
//! is loaded with a remote thread, so the agent is in place before any of
//! the program's own code runs.

use std::collections::BTreeMap;
use std::io::Write;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use silky_agent::win;

const USAGE: &str = "usage: silky-agent --exe PROGRAM --out TRACE.json [options]
  --cwd DIR          folder to run in (default: the program's)
  --spec FILE        probe spec (docs/trace.md); without it nothing is recorded
  --plan FILE        rules: actions set off by calls or by a quiet spell
  --rule 'PAT=ACTS'  one more rule, as `Select.2=wait 300;click 640 400`
  --idle 'MS=ACTS'   actions when no call came for MS milliseconds
  --seed N           the plan's seed, for one that plays at random
  --until PAT        end the run at the first call that matches
  --ctrl             hold Ctrl from the start (skip)
  --speed F          run the program's clock F times as fast
  --no-draw          leave out the program's drawing, except for screenshots
  --seconds N        end the run after N real seconds (default 600)
  --stall N          end the run after N real seconds without a call
                     (default 240; 0: never)
  --any-build        run even if the spec is for another build of the program
  --max-calls N      end the run after N calls
  --arm-after S      seconds before the breakpoints go in
  --clock            write the game clock in ms as each call's tick
  --tick ADDR        read a frame counter at ADDR as each call's tick
  --shots DIR        folder for `shot NAME` screenshots (BMP)
  --live FILE        the live file (default: TRACE.json.live)
  --game NAME        game name for the trace header

Exits with 0 when the run went as asked, 3 when it ended early (a crash, a
message box, a stall, the program closing or time running out before the
plan's stop) or recorded nothing, 1 when it could not start.";

struct Opts {
    exe: String,
    cwd: Option<String>,
    spec: Option<String>,
    plan: Option<String>,
    rules: Vec<String>,
    idle: Option<String>,
    until: Vec<String>,
    seed: Option<u64>,
    ctrl: bool,
    no_draw: bool,
    speed: f64,
    seconds: f64,
    max_calls: Option<u64>,
    stall: f64,
    any_build: bool,
    arm_after: f64,
    clock: bool,
    tick: Option<u32>,
    shots: Option<String>,
    out: String,
    live: Option<String>,
    game: Option<String>,
}

fn parse_args() -> Result<Opts, String> {
    let mut a = std::env::args().skip(1);
    let mut o = Opts {
        exe: String::new(),
        cwd: None,
        spec: None,
        plan: None,
        rules: Vec::new(),
        idle: None,
        until: Vec::new(),
        seed: None,
        ctrl: false,
        no_draw: false,
        speed: 1.0,
        seconds: 600.0,
        max_calls: None,
        stall: 240.0,
        any_build: false,
        arm_after: 0.0,
        clock: false,
        tick: None,
        shots: None,
        out: String::new(),
        live: None,
        game: None,
    };
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--exe" => o.exe = v()?,
            "--cwd" => o.cwd = Some(v()?),
            "--spec" => o.spec = Some(v()?),
            "--plan" => o.plan = Some(v()?),
            "--rule" => o.rules.push(v()?),
            "--idle" => o.idle = Some(v()?),
            "--until" => o.until.push(v()?),
            "--seed" => o.seed = Some(v()?.parse().map_err(|_| "bad --seed")?),
            "--ctrl" => o.ctrl = true,
            "--no-draw" => o.no_draw = true,
            "--speed" => o.speed = v()?.parse().map_err(|_| "bad --speed")?,
            "--seconds" => o.seconds = v()?.parse().map_err(|_| "bad --seconds")?,
            "--max-calls" => o.max_calls = Some(v()?.parse().map_err(|_| "bad --max-calls")?),
            "--stall" => o.stall = v()?.parse().map_err(|_| "bad --stall")?,
            "--any-build" => o.any_build = true,
            "--arm-after" => o.arm_after = v()?.parse().map_err(|_| "bad --arm-after")?,
            "--clock" => o.clock = true,
            "--tick" => o.tick = Some(silky_agent::spec::parse_num(&v()?).ok_or("bad --tick")?),
            "--shots" => o.shots = Some(v()?),
            "--out" => o.out = v()?,
            "--live" => o.live = Some(v()?),
            "--game" => o.game = Some(v()?),
            "-h" | "--help" => return Err(USAGE.into()),
            _ => return Err(format!("unknown option {k}\n{USAGE}")),
        }
    }
    if o.exe.is_empty() || o.out.is_empty() {
        return Err(USAGE.into());
    }
    Ok(o)
}

fn read_json(path: &str) -> Result<Value, String> {
    let t = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&t).map_err(|e| format!("{path}: {e}"))
}

fn split_rule(s: &str) -> Result<(String, String), String> {
    s.split_once('=')
        .map(|(a, b)| (a.trim().to_string(), b.to_string()))
        .ok_or(format!("{s:?}: PATTERN=ACTIONS expected"))
}

fn build_plan(o: &Opts) -> Result<Value, String> {
    let mut plan = match &o.plan {
        Some(p) => read_json(p)?,
        None => json!({}),
    };
    let obj = plan
        .as_object_mut()
        .ok_or("the plan must be a JSON object")?;
    if let Some(seed) = o.seed {
        obj.insert("seed".into(), json!(seed));
    }
    let rules = obj
        .entry("rules")
        .or_insert(json!([]))
        .as_array_mut()
        .ok_or("plan rules must be a list")?;
    for r in &o.rules {
        let (on, acts) = split_rule(r)?;
        rules.push(json!({"on": on, "do": acts}));
    }
    for u in &o.until {
        rules.push(json!({"on": u, "do": "stop", "times": 1}));
    }
    if let Some(i) = &o.idle {
        let (ms, acts) = split_rule(i)?;
        obj.insert(
            "idle".into(),
            json!({"after": ms.parse::<u64>().map_err(|_| "bad --idle")?, "do": acts}),
        );
    }
    if o.ctrl {
        let start = obj.entry("start").or_insert(json!([]));
        if let Value::String(s) = start {
            *start = json!([s.clone()]);
        }
        start
            .as_array_mut()
            .ok_or("plan start must be a list")?
            .insert(0, json!("down ctrl"));
    }
    // Check the plan here, where errors can be shown.
    silky_agent::plan::Plan::parse(&plan)?;
    Ok(plan)
}

unsafe fn read_mem(p: win::HANDLE, addr: usize, n: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; n];
    let mut got = 0;
    (win::ReadProcessMemory(p, addr, buf.as_mut_ptr(), n, &mut got) != 0 && got == n).then_some(buf)
}

unsafe fn write_mem(p: win::HANDLE, addr: usize, data: &[u8]) -> bool {
    let mut got = 0;
    let ok = win::WriteProcessMemory(p, addr, data.as_ptr(), data.len(), &mut got) != 0;
    win::FlushInstructionCache(p, addr as _, data.len());
    ok
}

fn u32le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Image base and entry point address of the program as it is mapped.
unsafe fn entry_point(p: win::HANDLE, exe: &str) -> Result<(usize, usize), String> {
    // The image base from the process block, else the file's own.
    let mut pbi = [0u8; 24];
    let mut base = 0usize;
    if win::NtQueryInformationProcess(p, 0, pbi.as_mut_ptr(), 24, std::ptr::null_mut()) == 0 {
        let peb = u32le(&pbi, 4) as usize;
        if let Some(b) = read_mem(p, peb + 8, 4) {
            base = u32le(&b, 0) as usize;
        }
    }
    let file = std::fs::read(exe).map_err(|e| format!("{exe}: {e}"))?;
    let nt = u32le(&file, 0x3C) as usize;
    let entry_rva = u32le(&file, nt + 0x28) as usize;
    if base == 0 {
        base = u32le(&file, nt + 0x34) as usize;
    }
    Ok((base, base + entry_rva))
}

/// How a run ended.
struct End {
    how: String,
    /// It went as asked.
    good: bool,
}

/// Judges the end from the live file's `end` note (`asked` when the agent
/// was told to stop), the program's exit code and whether the plan waits
/// for a call to stop at.
fn judge(note: Option<&str>, code: u32, timed_out: bool, has_stop: bool) -> End {
    let end = |how: String, good| End { how, good };
    match note {
        Some(n) if n.starts_with("stop ") || n.starts_with("max-calls ") => end(n.into(), true),
        Some(n) if n != "asked" => end(n.into(), false),
        _ if timed_out => end(
            if has_stop {
                "time limit, before the plan's stop".into()
            } else {
                "time limit".into()
            },
            !has_stop,
        ),
        _ if code >> 28 == 0xC => end(format!("CRASHED ({code:#x})"), false),
        _ => end(
            if has_stop {
                format!("the program closed (code {code}) before the plan's stop")
            } else {
                format!("the program closed (code {code})")
            },
            !has_stop && code == 0,
        ),
    }
}

/// SHA-256 of the program, checked against the spec's.
fn check_build(o: &Opts, spec: Option<&silky_agent::spec::Spec>) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let data = std::fs::read(&o.exe).map_err(|e| format!("{}: {e}", o.exe))?;
    let hash: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if let Some(s) = spec {
        if !s.sha256.is_empty() && !s.sha256.contains(&hash) && !o.any_build {
            return Err(format!(
                "the spec {:?} is for another build: the program's SHA-256 is {hash}, \
                 the spec's {} (--any-build runs it anyway)",
                s.name,
                s.sha256.join(" or ")
            ));
        }
    }
    Ok(hash)
}

/// Whether the run went as asked.
fn run(o: &Opts) -> Result<bool, String> {
    let spec = o.spec.as_deref().map(read_json).transpose()?;
    let parsed = spec
        .as_ref()
        .map(silky_agent::spec::Spec::parse)
        .transpose()?;
    let hash = check_build(o, parsed.as_ref())?;
    let plan = build_plan(o)?;
    let has_stop = {
        use silky_agent::plan::{Action, Plan};
        let p = Plan::parse(&plan)?;
        p.all().contains(&Action::Stop)
    };
    let live = o.live.clone().unwrap_or_else(|| format!("{}.live", o.out));
    let cfg_path = format!("{}.agent.json", o.out);
    let _ = std::fs::remove_file(&live);
    let _ = std::fs::remove_file(format!("{cfg_path}.error"));
    let event_name = format!("silky-agent-stop-{}", std::process::id());
    let cfg = json!({
        "live": live,
        "spec": spec,
        "plan": plan,
        "speed": o.speed,
        "no_draw": o.no_draw,
        "clock": o.clock,
        "clock_hooks": o.clock,
        "tick": o.tick,
        "max_calls": o.max_calls,
        "stall": (o.stall * 1000.0) as u64,
        "arm_after": (o.arm_after * 1000.0) as u64,
        "shots": o.shots,
        "stop_event": event_name,
    });
    std::fs::write(&cfg_path, serde_json::to_string_pretty(&cfg).unwrap())
        .map_err(|e| format!("{cfg_path}: {e}"))?;

    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dll = me.with_file_name("silky_agent.dll");
    if !dll.exists() {
        return Err(format!("{} is missing", dll.display()));
    }
    let started = Instant::now();
    unsafe {
        win::SetEnvironmentVariableW(
            win::wide(silky_agent::CONFIG_ENV).as_ptr(),
            win::wide(&cfg_path).as_ptr(),
        );
        let stop = win::CreateEventW(std::ptr::null_mut(), 1, 0, win::wide(&event_name).as_ptr());
        let exe_w = win::wide(&o.exe);
        let mut cmd = win::wide(&format!("\"{}\"", o.exe));
        let cwd = o.cwd.clone().or_else(|| {
            std::path::Path::new(&o.exe)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
        });
        let cwd_w = cwd.as_deref().map(win::wide);
        let mut si = win::STARTUPINFOW {
            cb: std::mem::size_of::<win::STARTUPINFOW>() as u32,
            rest: [0; 64],
        };
        let mut pi = win::PROCESS_INFORMATION::default();
        if win::CreateProcessW(
            exe_w.as_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
            win::CREATE_SUSPENDED,
            std::ptr::null_mut(),
            cwd_w
                .as_ref()
                .map(|c| c.as_ptr())
                .unwrap_or(std::ptr::null()),
            &mut si,
            &mut pi,
        ) == 0
        {
            return Err(format!("cannot start {}", o.exe));
        }
        let proc = pi.process as win::HANDLE;
        let thread = pi.thread as win::HANDLE;
        let kill = |msg: String| -> Result<bool, String> {
            win::TerminateProcess(proc, 1);
            Err(msg)
        };

        // Hold the program at its entry point until the loader is done.
        let (_, entry) = entry_point(proc, &o.exe)?;
        let Some(saved) = read_mem(proc, entry, 2) else {
            return kill(format!("cannot read the entry point at {entry:#x}"));
        };
        if !write_mem(proc, entry, &[0xEB, 0xFE]) {
            return kill(format!("cannot write the entry point at {entry:#x}"));
        }
        win::ResumeThread(thread);
        let mut ctx = vec![0u8; win::CONTEXT_SIZE];
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            std::ptr::write_unaligned(ctx.as_mut_ptr() as *mut u32, win::CONTEXT_CONTROL);
            if win::GetThreadContext(thread, ctx.as_mut_ptr()) != 0
                && u32le(&ctx, win::EIP) as usize == entry
            {
                break;
            }
            if Instant::now() > deadline {
                return kill("the program never reached its entry point".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        win::SuspendThread(thread);

        // Load the agent with a remote thread.
        let path = win::wide(&dll.to_string_lossy());
        let bytes: Vec<u8> = path.iter().flat_map(|w| w.to_le_bytes()).collect();
        let remote = win::VirtualAllocEx(
            proc,
            0,
            bytes.len(),
            win::MEM_COMMIT | win::MEM_RESERVE,
            win::PAGE_READWRITE,
        );
        if remote == 0 || !write_mem(proc, remote, &bytes) {
            return kill("cannot write the DLL path into the program".into());
        }
        let k32 = win::GetModuleHandleW(win::wide("kernel32.dll").as_ptr());
        let load = win::GetProcAddress(k32, b"LoadLibraryW\0".as_ptr());
        let t = win::CreateRemoteThread(
            proc,
            std::ptr::null_mut(),
            0,
            load,
            remote,
            0,
            std::ptr::null_mut(),
        );
        if t.is_null() {
            return kill("cannot start the loader thread".into());
        }
        win::WaitForSingleObject(t, 60_000);
        let mut module = 0;
        win::GetExitCodeThread(t, &mut module);
        win::CloseHandle(t);
        if module == 0 {
            let why = std::fs::read_to_string(format!("{cfg_path}.error"))
                .unwrap_or_else(|_| "LoadLibrary failed".into());
            return kill(format!("the agent did not start: {why}"));
        }

        write_mem(proc, entry, &saved);
        win::ResumeThread(thread);

        let limit = Duration::from_secs_f64(o.seconds);
        let mut timed_out = false;
        loop {
            if win::WaitForSingleObject(proc, 200) == win::WAIT_OBJECT_0 {
                break;
            }
            if started.elapsed() >= limit {
                timed_out = true;
                win::SetEvent(stop);
                if win::WaitForSingleObject(proc, 5000) != win::WAIT_OBJECT_0 {
                    win::TerminateProcess(proc, 0);
                }
                break;
            }
        }
        let mut code = 0;
        win::GetExitCodeProcess(proc, &mut code);
        write_trace(o, spec.as_ref(), &live, &hash, started.elapsed(), |n| {
            judge(n, code, timed_out, has_stop)
        })
    }
}

/// Adds a line of the live file: a call, or the result of the call before
/// it (its first, should there be more).
fn push_line(calls: &mut Vec<String>, line: &str) {
    if !line.starts_with("{\"result\":") {
        calls.push(line.to_string());
    } else if let Some(c) = calls.last_mut().filter(|c| !c.contains(",\"result\":")) {
        c.pop();
        c.push(',');
        c.push_str(&line[1..]);
    }
}

fn write_trace(
    o: &Opts,
    spec: Option<&Value>,
    live: &str,
    hash: &str,
    took: Duration,
    judge: impl Fn(Option<&str>) -> End,
) -> Result<bool, String> {
    let text = std::fs::read_to_string(live).unwrap_or_default();
    let mut calls = Vec::new();
    let mut notes = Vec::new();
    let mut fired: BTreeMap<String, u32> = BTreeMap::new();
    let mut unread = 0;
    let mut end = None;
    let mut fault = None;
    let mut shots: BTreeMap<String, u32> = BTreeMap::new();
    let mut done = None;
    for line in text.lines() {
        if let Some(n) = line.strip_prefix('#') {
            if n.starts_with("fired ") {
                *fired
                    .entry(n.split(" at ").next().unwrap_or(n).to_string())
                    .or_default() += 1;
            } else if n.starts_with("unread ") {
                unread += 1;
                if unread <= 20 {
                    notes.push(n.to_string());
                }
            } else if let Some(e) = n.strip_prefix("end ") {
                // The first reason counts; the time limit may come on top.
                end.get_or_insert(e.to_string());
            } else if n.starts_with("fault ") {
                fault = Some(n.to_string());
            } else if n.starts_with("shot ") && !n.contains("failed") {
                *shots
                    .entry(n.split(" at ").next().unwrap_or(n).to_string())
                    .or_default() += 1;
            } else if let Some(d) = n.strip_prefix("done ") {
                done = Some(d.to_string());
            } else if !n.starts_with("idle ") {
                notes.push(n.to_string());
            }
        } else if !line.trim().is_empty() {
            push_line(&mut calls, line);
        }
    }
    // The agent's own count; without one (a crash) what was written.
    let counts = done.unwrap_or_else(|| format!("{} calls, {unread} or more unread", calls.len()));
    let End { how: mut end, good } = judge(end.as_deref());
    if let (true, Some(f)) = (end.starts_with("CRASHED"), &fault) {
        end = format!("{end}, last {f}");
    }
    let empty = spec.is_some() && calls.is_empty();
    let mut head = vec![
        format!(
            "spec {}",
            spec.and_then(|s| s.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("none")
        ),
        format!(
            "speed {}{}{}",
            o.speed,
            if o.ctrl { ", ctrl held" } else { "" },
            if o.no_draw { ", no drawing" } else { "" }
        ),
        format!("program sha256 {hash}"),
        format!("ended: {end}, after {:.0} s", took.as_secs_f64()),
        counts.clone(),
    ];
    for (k, n) in fired.iter().chain(&shots) {
        head.push(format!("{k}: {n} times"));
    }
    head.extend(notes);
    let mut s = String::from("{\n  \"format\": \"silky-trace\",\n  \"version\": 1,\n");
    s += &format!(
        "  \"producer\": {{\"kind\": \"original\", \"name\": \"silky-agent\", \"version\": \"{}\"}},\n",
        env!("CARGO_PKG_VERSION")
    );
    if let Some(g) = &o.game {
        s += &format!("  \"game\": {},\n", win::json_str(g));
    }
    s += &format!("  \"notes\": {},\n", serde_json::to_string(&head).unwrap());
    if calls.is_empty() {
        s += "  \"calls\": []\n}\n";
    } else {
        s += "  \"calls\": [\n    ";
        s += &calls.join(",\n    ");
        s += "\n  ]\n}\n";
    }
    let mut f = std::fs::File::create(&o.out).map_err(|e| format!("{}: {e}", o.out))?;
    f.write_all(s.as_bytes()).map_err(|e| e.to_string())?;
    println!(
        "{counts}, ended: {end}, {:.0} s, in {}",
        took.as_secs_f64(),
        o.out
    );
    if empty {
        println!("  NOTHING RECORDED: is the spec for this build, and its `only` right?");
    }
    for (k, n) in &fired {
        println!("  {k}: {n}x");
    }
    Ok(good && !empty)
}

fn main() {
    let o = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    match run(&o) {
        Ok(true) => {}
        Ok(false) => std::process::exit(3),
        Err(e) => {
            eprintln!("silky-agent: {e}");
            std::process::exit(1);
        }
    }
}

#!/usr/bin/env python3
"""Checks the runtime against every saved trace, and records them again.

    routes.py check  TRACES GAMES...          # all routes, no Wine
    routes.py check  TRACES GAMES... --accept # take the differences as known
    routes.py record ROUTE GAME [-- OPTIONS]  # run the original again

A route is a file `<name>.route.json` beside its trace (docs/trace.md).
GAMES are game folders, or folders that hold some; a route finds its game
by the program's name and SHA-256.

`check` exits with 0 when every route that ran shows only its known
differences, 1 when one does not, 2 when no route could run.
"""

import argparse
import concurrent.futures
import datetime
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
SILKY_RUN = HERE.parent.parent / "target" / "release" / "silky-run"
KNOWN = "The differences known on this route (tools/trace/routes.py --accept):\n"


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while block := f.read(1 << 20):
            h.update(block)
    return h.hexdigest()


class Route:
    def __init__(self, path):
        self.path = Path(path)
        self.dir = self.path.parent
        self.name = self.path.name.removesuffix(".route.json")
        self.data = json.loads(self.path.read_text(encoding="utf-8"))
        self.trace = self.dir / self.data["trace"]
        self.known = self.dir / f"{self.name}.known.txt"
        self.title = f"{self.dir.name}/{self.name}"

    def program(self, folder):
        """The route's program in `folder`, if it is there and the same build."""
        wanted = self.data["program"]
        for f in folder.iterdir():
            if f.is_file() and f.name.lower() == wanted["name"].lower():
                if sha256(f) == wanted["sha256"]:
                    return f
        return None


def game_folders(given):
    """The folders given and the ones right below them."""
    for g in given:
        yield g
        yield from sorted(d for d in g.iterdir() if d.is_dir())


def differences(text):
    """The divergences `silky-run diff` printed, without the numbers that
    move when a call is added before them."""
    found = []
    for line in text.splitlines():
        if line.startswith("divergence "):
            found.append([])
        elif found and re.match(r"\s+[-+] ", line):
            found[-1].append(re.sub(r"^\s+([-+]) #\d+ ", r"\1 ", line))
    return ["\n".join(d) for d in found]


def read_known(path):
    if not path.is_file():
        return []
    body = path.read_text(encoding="utf-8").removeprefix(KNOWN)
    return [d.strip("\n") for d in body.split("\n\n") if d.strip()]


def check(route, folder, silky_run, out, accept):
    """Runs one route: (passed, lines to print)."""
    start = time.monotonic()
    out = out.resolve()
    run = out / f"{route.dir.name}-{route.name}.json"
    # From the route's folder, so that `--replay` can name the trace there.
    snap = subprocess.run(
        [Path(silky_run).resolve(), "snap", folder.resolve(), *route.data["snap"],
         "--trace", run, "--out", out / "frames"],
        capture_output=True, text=True, cwd=route.dir,
    )
    if snap.returncode != 0 or not run.is_file():
        tail = (snap.stderr or snap.stdout).strip().splitlines()[-5:]
        return False, [f"FAIL {route.title}: silky-run snap stopped"] + [f"    {t}" for t in tail]
    diff = subprocess.run(
        [silky_run, "diff", route.trace, run, *route.data["diff"],
         "--max", "100000", "--show", "100000"],
        capture_output=True, text=True,
    )
    counts = re.search(r"compared (\d+) expected|same: (\d+) calls", diff.stdout)
    compared = counts and int(counts[1] or counts[2])
    if diff.returncode not in (0, 1) or not compared:
        return False, [f"FAIL {route.title}: nothing compared", diff.stderr.strip()]
    # The runtime runs on after the original's last call, by as much as the
    # route's --lines go further. That is no difference.
    found = differences(diff.stdout)
    if found and all(line.startswith("+ ") for line in found[-1].splitlines()):
        found.pop()

    known = read_known(route.known)
    if accept:
        route.known.write_text(KNOWN + "\n" + "\n\n".join(found) + "\n", encoding="utf-8")
        known = found
    left = list(known)
    new = []
    for d in found:
        if d in left:
            left.remove(d)
        else:
            new.append(d)
    head = (f"{route.title}: {compared} calls, {len(found) - len(new)} known differences, "
            f"{len(new)} new, {len(left)} gone, {time.monotonic() - start:.0f} s")
    lines = [("FAIL " if new else "ok   ") + head]
    for d in new[:5]:
        shown = d.splitlines()
        lines += [f"    {s[:200]}" for s in shown[:12]]
        if len(shown) > 12:
            lines.append(f"    ... {len(shown) - 12} more calls")
        lines.append("")
    if len(new) > 5:
        lines.append(f"    ... {len(new) - 5} more differences")
    if new:
        lines.append(f"    compare: {route.trace} {run}")
    return not new, lines


def cmd_check(args):
    routes = [Route(p) for p in sorted(args.traces.rglob("*.route.json"))]
    if args.only:
        routes = [r for r in routes if args.only in r.title]
    folders = list(game_folders(args.games))
    jobs, missing = [], []
    for r in routes:
        folder = next((f for f in folders if r.program(f)), None)
        (jobs.append((r, folder)) if folder else missing.append(r))
    out = args.out or Path(tempfile.mkdtemp(prefix="silky-routes-"))
    out.mkdir(parents=True, exist_ok=True)
    passed = True
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        runs = [pool.submit(check, r, f, args.silky_run, out, args.accept) for r, f in jobs]
        for run in concurrent.futures.as_completed(runs):
            ok, lines = run.result()
            passed &= ok
            print("\n".join(lines), flush=True)
    for r in missing:
        p = r.data["program"]
        print(f"skip {r.title}: no {p['name']} with SHA-256 {p['sha256'][:8]}... in the games given")
    if not jobs:
        return 2
    return 0 if passed else 1


def put_start(route, places):
    """Puts the files a run starts from in place: the same saves each time,
    since a run changes them. A folder listed whole in `replace` is moved
    aside first."""
    start = route.data.get("start", {})

    def place(path):
        base, _, rest = path.partition("/")
        if base not in places:
            sys.exit(f"routes.py: {path} is neither in game/ nor in appdata/")
        return places[base] / rest

    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    for folder in start.get("replace", []):
        folder = place(folder)
        if folder.is_dir():
            if (folder / ".silky-routes").exists():
                shutil.rmtree(folder)
            else:
                aside = folder.with_name(f"{folder.name}.before-{stamp}")
                folder.rename(aside)
                print(f"moved {folder} to {aside}")
        folder.mkdir(parents=True)
        (folder / ".silky-routes").touch()
    for path, what in start.get("files", {}).items():
        to = place(path)
        to.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(what, dict) and "fill" in what:
            to.write_bytes(bytes([what["fill"]]) * what["size"])
        elif isinstance(what, dict):
            text = (route.dir / what["text"]).read_bytes().decode(what["encoding"])
            to.write_bytes(text.replace("{game}", places["wine_game"]).encode(what["encoding"]))
        else:
            shutil.copyfile(route.dir / what, to)


def cmd_record(args):
    route = Route(args.route)
    game = args.game.resolve()
    exe = route.program(game)
    if not exe:
        sys.exit(f"routes.py: {game} does not have the program of {route.title}")
    prefix = Path(os.environ.get("WINEPREFIX", "/tmp/claude-0/wp"))
    users = [u for u in (prefix / "drive_c" / "users").glob("*") if u.name != "Public"]
    if len(users) != 1:
        sys.exit(f"routes.py: no Wine prefix in {prefix} (run tools/trace/wine-setup.sh)")
    put_start(route, {
        "game": game,
        "appdata": users[0] / "AppData" / "Roaming",
        "wine_game": "Z:" + str(game).replace("/", "\\"),
    })
    out = args.out or Path(tempfile.mkdtemp(prefix="silky-record-")) / route.trace.name
    if out.resolve() == route.trace.resolve():
        sys.exit("routes.py: --out is the saved trace; write another file and compare the two first")
    files = {"--spec", "--plan"}
    options, last = [], None
    for o in route.data["agent"]:
        options.append(str(route.dir / o) if last in files else o)
        last = o
    code = subprocess.run([HERE / "original.sh", "--exe", exe, "--out", out, *options,
                           "--shots", out.parent / "shots", *args.more]).returncode
    print(f"trace: {out}")
    return code


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="command", required=True)
    c = sub.add_parser("check", help="run every route on the runtime and compare")
    c.add_argument("traces", type=Path, help="folder with the routes, at any depth")
    c.add_argument("games", type=Path, nargs="+", help="game folders, or folders of them")
    c.add_argument("--only", help="only routes with this in <folder>/<name>")
    c.add_argument("--accept", action="store_true", help="write what differs now as the known differences")
    c.add_argument("--out", type=Path, help="where the runtime's traces go")
    c.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) - 1))
    c.add_argument("--silky-run", type=Path, default=SILKY_RUN)
    c.set_defaults(run=cmd_check)
    r = sub.add_parser("record", help="run the original on a route, from its starting saves")
    r.add_argument("route", type=Path)
    r.add_argument("game", type=Path)
    r.add_argument("--out", type=Path)
    r.set_defaults(run=cmd_record)
    argv = sys.argv[1:]
    more = []
    if "--" in argv:
        at = argv.index("--")
        argv, more = argv[:at], argv[at + 1:]
    args = p.parse_args(argv)
    args.more = more
    if args.command == "check" and not args.silky_run.is_file():
        sys.exit(f"routes.py: {args.silky_run} is missing (cargo build --release -p silky-run)")
    sys.exit(args.run(args))


if __name__ == "__main__":
    main()

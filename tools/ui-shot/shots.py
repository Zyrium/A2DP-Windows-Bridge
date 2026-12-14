#!/usr/bin/env python3
"""Pictures of BlueCaster's screens, drawn without showing a window.

Runs a bluecaster.exe built with the `ui-shot` feature once per combination
of demo state, screen, language and theme, several at a time. Each run
writes <name>.png and <name>.json (see app/src/ui/src/shot.rs) into the
output folder. Nothing appears on the screen, and no Bluetooth adapter or
core is used: the states are the JSON files in app/src/ui/demo.

    cargo build -p bluecaster-ui --features ui-shot
    python tools/ui-shot/shots.py --out shots --route home settings --lang en ja de

Exit code 1 when a picture failed; controls that reach past the window's
edge are listed but do not fail the run.
"""

import argparse
import itertools
import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
ROUTES = ["home", "codecs", "devices", "mixer", "adapter", "diagnostics", "developer", "tools", "settings", "about", "setup", "flyout"]


def shoot(exe, state_path, route, lang, theme, size, steps, out_dir, work):
    state = json.loads(state_path.read_text(encoding="utf-8"))
    settings = state.get("state", state)["settings"]
    settings["language"] = lang
    settings["theme"] = theme
    name = "-".join([state_path.stem, route.replace("/", "-"), lang, theme])
    run_dir = Path(work) / name
    run_dir.mkdir()
    demo = run_dir / "state.json"
    demo.write_text(json.dumps(state), encoding="utf-8")
    env = dict(os.environ)
    env.update(
        BLUECASTER_CONFIG_DIR=str(run_dir),
        BLUECASTER_UI_DEMO=str(demo),
        BLUECASTER_UI_ROUTE=route,
        BLUECASTER_UI_SHOT=str(out_dir / name),
    )
    if size:
        env["BLUECASTER_UI_SIZE"] = size
    if steps:
        env["BLUECASTER_UI_SHOT_STEPS"] = str(steps)
    try:
        done = subprocess.run([str(exe)], env=env, capture_output=True, text=True, errors="replace", timeout=120)
    except subprocess.TimeoutExpired:
        return name, "no picture after 120 s", []
    result = out_dir / f"{name}.json"
    if not result.exists():
        return name, done.stderr.strip() or f"exit code {done.returncode}", []
    described = json.loads(result.read_text(encoding="utf-8"))
    return name, described.get("error"), described.get("issues", [])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--exe", type=Path, help="bluecaster.exe built with --features ui-shot")
    parser.add_argument("--out", type=Path, required=True, help="folder for the pictures")
    parser.add_argument("--state", type=Path, nargs="+", help="demo states (default: all in app/src/ui/demo)")
    parser.add_argument("--route", nargs="+", default=["home"], help=f"screens: {', '.join(ROUTES)}, adapter/afh, ...")
    parser.add_argument("--lang", nargs="+", default=["en"], help='languages, or "all"')
    parser.add_argument("--theme", nargs="+", default=["dark"], choices=["dark", "light"])
    parser.add_argument("--size", help="window size in logical pixels, such as 960x640; may exceed the screen")
    parser.add_argument("--steps", type=Path, help="steps before each picture (see shot.rs)")
    parser.add_argument("--jobs", type=int, default=4, help="pictures taken at a time")
    args = parser.parse_args()

    exe = args.exe
    if exe is None:
        target = Path(os.environ.get("CARGO_TARGET_DIR", REPO / "target"))
        exe = target / "debug" / "bluecaster.exe"
    if not exe.exists():
        sys.exit(f"{exe} not found: build it with `cargo build -p bluecaster-ui --features ui-shot`, or pass --exe")
    states = args.state or sorted((REPO / "app/src/ui/demo").glob("*.json"))
    langs = args.lang
    if langs == ["all"]:
        langs = sorted(p.stem for p in (REPO / "app/lang").glob("*.json"))
    args.out.mkdir(parents=True, exist_ok=True)
    out_dir = args.out.resolve()

    failed = 0
    with tempfile.TemporaryDirectory(prefix="bluecaster-shot-") as work, ThreadPoolExecutor(args.jobs) as pool:
        runs = [
            pool.submit(shoot, exe, state, route, lang, theme, args.size, args.steps, out_dir, work)
            for state, route, lang, theme in itertools.product(states, args.route, langs, args.theme)
        ]
        for run in runs:
            name, error, issues = run.result()
            if error:
                failed += 1
                print(f"FAILED {name}: {error}")
                continue
            print(f"ok     {name}" + (f"  ({len(issues)} past the window's edge)" if issues else ""))
            for issue in issues:
                print(f"         {issue['path'].rsplit('/', 1)[-1]} at {issue['bounds']}")
    print(f"{len(runs) - failed} pictures in {out_dir}" + (f", {failed} failed" if failed else ""))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

"""Run a remake's gates (`gates.py`) as one step of its stages, and say what failed.

    python run_gates.py <parts.json> <fresh out dir>
        [--meshy <model.glb> <votes or piece map.json>]
        [--fitted <fitted.blend>] [--walk <ticks.txt> ...] [--accept <joints.json>] [--accept-pairs <pairs.json>] [--pending <joints.json>]
        [--bore <low_bores entry> ...] [--drawn <remake.json>] [--drawn-muzzle <key>=<x>,<y>,<z> ...]
        [--painted <painted.blend>] [--layout <layout.json>] [--cockpit <cockpit.blend>]
        [--only <gate>,...] [--blender <blender.exe>]

Each gate runs where its inputs are given, in the order a chassis is made:

    after Meshy's split, or a regroup  --meshy         boxes, surface
    after the fit and its joints   --fitted            pairs, necks, muzzles (with --bore, each bore's mouth
                                                       against its origin; --drawn or --drawn-muzzle, the
                                                       drawn muzzles the export carries)
                                   --fitted --walk     walk (with --accept, what the owner has passed;
                                                       --pending, what is put to him and not yet passed)
    after the paint, with a cabin  --painted --layout  cabin-sweep
    after a cockpit layout round   --cockpit           window-trim, window-fold, hud-clear
                                   --cockpit --layout  mounts

A gate whose inputs are missing is named as not run, never passed in
silence. Each gate's Blender log goes to `<out>/<gate>.log` and its findings
to `<out>/<gate>.json`; `<out>/gates.json` has them all. The last line is
`RUN: <n> failed, <k> to look at, <m> passed, <j> gates not run`, and the
exit is 1 when a gate failed or broke (a traceback, or no findings at all:
Blender exits 0 over a script that raises), else 0. A LOOK fails nothing: it
is the owner's to see, with the gate's FIX line beside it.

`gates.py`'s header has each gate's rule and the fault it came from, and the
README's *Gates and standing rules* the order of work round them.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
BLENDER = r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe"


def take(args, flag, many=False):
    """An option's value, or its values up to the next option; removed from `args`."""
    if flag not in args:
        return [] if many else None
    at = args.index(flag)
    end = at + 1
    while end < len(args) and not args[end].startswith("--") and (many or end == at + 1):
        end += 1
    values = args[at + 1:end]
    del args[at:end]
    if not values:
        raise SystemExit(f"{flag} wants a value")
    return values if many else values[0]


def main():
    args = sys.argv[1:]
    fitted, painted, cockpit = take(args, "--fitted"), take(args, "--painted"), take(args, "--cockpit")
    layout, accept, pending = take(args, "--layout"), take(args, "--accept"), take(args, "--pending")
    accept_pairs = take(args, "--accept-pairs")
    walk = take(args, "--walk", many=True)
    muzzle_args = [*(a for b in take(args, "--bore", many=True) for a in ("--bore", b)),
                   *(["--drawn", take(args, "--drawn")] if "--drawn" in args else []),
                   *(a for m in take(args, "--drawn-muzzle", many=True) for a in ("--drawn-muzzle", m))]
    meshy = take(args, "--meshy", many=True)
    if meshy and len(meshy) != 2:
        raise SystemExit("--meshy wants the model and its votes or piece map")
    only = take(args, "--only")
    blender = take(args, "--blender") or os.environ.get("BLENDER") or BLENDER
    if len(args) != 2:
        raise SystemExit(__doc__)
    parts, out = Path(args[0]), Path(args[1])
    if out.exists():
        raise SystemExit(f"{out} exists: give a fresh folder")
    out.mkdir(parents=True)

    # Each gate: the .blend it runs on, its arguments, and what it wants that was not given.
    plan = [
        ("boxes", "", [*(meshy[:1] or [""]), str(parts), *meshy[1:]], [] if meshy else ["--meshy"]),
        ("surface", "", [*(meshy[:1] or [""]), str(parts), *meshy[1:]], [] if meshy else ["--meshy"]),
        ("pairs", fitted, [str(parts), *(["--accept-pairs", accept_pairs] if accept_pairs else [])],
         [] if fitted else ["--fitted"]),
        ("necks", fitted, [str(parts)], [] if fitted else ["--fitted"]),
        ("muzzles", fitted, [str(parts), *muzzle_args], [] if fitted else ["--fitted"]),
        ("walk", fitted, [*walk, *(["--accept", accept] if accept else []), *(["--pending", pending] if pending else [])],
         [flag for flag, given in (("--fitted", fitted), ("--walk", walk)) if not given]),
        ("cabin-sweep", painted, [str(parts), layout or ""],
         [flag for flag, given in (("--painted", painted), ("--layout", layout)) if not given]),
        ("window-trim", cockpit, [], [] if cockpit else ["--cockpit"]),
        ("window-fold", cockpit, [], [] if cockpit else ["--cockpit"]),
        ("hud-clear", cockpit, [layout] if layout else [], [] if cockpit else ["--cockpit"]),
        ("mounts", cockpit, [layout or ""],
         [flag for flag, given in (("--cockpit", cockpit), ("--layout", layout)) if not given]),
    ]
    wanted = set(only.split(",")) if only else None
    if wanted and wanted - {gate for gate, *_ in plan}:
        raise SystemExit(f"no such gate: {sorted(wanted - {gate for gate, *_ in plan})}")
    findings, not_run, broke = [], [], []
    for gate, blend, arguments, lacking in plan:
        if wanted and gate not in wanted:
            continue
        if lacking:
            not_run.append(gate)
            print(f"RUN {gate}: not run (it wants {', '.join(lacking)})")
            continue
        record = out / f"{gate}.json"
        # A gate with no .blend (boxes, surface) reads its own model into an empty scene.
        command = [blender, "-b", "--python-exit-code", "1", *([blend] if blend else ["--factory-startup"]), "--python", str(HERE / "gates.py"), "--", gate,
                   *arguments, "--json", str(record)]
        done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace")
        (out / f"{gate}.log").write_text(done.stdout + done.stderr, encoding="utf-8")
        lines = [line for line in done.stdout.splitlines() if line.startswith("GATE ")]
        rows = json.loads(record.read_text(encoding="utf-8")) if record.exists() else []
        if not rows or "Traceback" in done.stdout + done.stderr:
            broke.append(gate)
            print(f"RUN {gate}: BROKE (exit {done.returncode}; see {out / (gate + '.log')})")
            continue
        for line in lines:
            if " PASS: " not in line:
                print(line)
        counts = {word: sum(1 for row in rows if row["result"] == word) for word in ("FAIL", "LOOK", "PASS")}
        print(f"RUN {gate}: {counts['FAIL']} failed, {counts['LOOK']} to look at, {counts['PASS']} passed")
        findings += rows
    (out / "gates.json").write_text(json.dumps(findings, indent=2) + "\n", encoding="utf-8", newline="\n")
    failed = sum(1 for row in findings if row["result"] == "FAIL")
    looks = sum(1 for row in findings if row["result"] == "LOOK")
    passed = sum(1 for row in findings if row["result"] == "PASS")
    print(f"RUN: {failed} failed, {looks} to look at, {passed} passed, {len(not_run)} gates not run"
          + (f" ({', '.join(not_run)})" if not_run else "") + (f"; BROKE: {', '.join(broke)}" if broke else ""))
    return 1 if failed or broke else 0


if __name__ == "__main__":
    sys.exit(main())

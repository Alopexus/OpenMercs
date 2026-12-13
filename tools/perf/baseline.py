"""The standard performance run (the Enhanced world and VR plan's B3).

One scripted Catapult flight on sig2scn1 (`crates/mercs-client/src/
standard_run.rs`), recorded once per preset and committed in
`tools/perf/standard-run/`, is replayed under the profile
(`mercs-client --selftest sig2scn1 --replay <flight>` with
`MERCS_SELFTEST_PROFILE`) at each resolution and preset, and the per-pass
GPU timers and the CPU's phases are written to one summary. Every stream
reports against it (`docs/perf/baseline.md`).

    python tools/perf/baseline.py run --exe <mercs-client.exe> --out <new folder>
        [--label <commit or note>] [--resolutions 3840x2160,2016x2240]
        [--presets classic,enhanced,classic-rules] [--repeats 2] [--ground-detail off]
        [--flights tools/perf/standard-run | --record] [--scene sig2scn1]
        [--world-renderer default|cpu|gpu] [--world-fan default|original|faces]
        [--views 1|2]
        [--texture-mips default|off|on|trilinear] [--light-space default|srgb|linear]
        [--lever MERCS_<NAME>=<value>]...
        [--world-assets default|original|remade] [--world-assets-dir <folders>]
        [--world-assets-sheets default|always|relief|never]
        [--textures default|original|remade]

    python tools/perf/baseline.py record --exe <mercs-client.exe> --out <new folder>
        [--presets classic,enhanced,classic-rules] [--ground-detail off] [--scene sig2scn1]

`--scene` flies the same script on another map (F3 measured lut4scn1 and
bet1scn1, whose flights are committed beside sig2scn1's), and
`--world-renderer` sets the world renderer's lever for every run, checked
against the client's own line saying the world is resident; unset, the
build's default draws, which is the GPU world since F3b (the stage before
it), so an A/B against an older build names the renderer. `--world-fan`
sets whose triangles the GPU world draws a non-affine face with (ADR 0045):
unset, each preset's own, the original's fan under Classic and the faces'
own triangles under Enhanced; the client's line names the one drawn.
`--texture-mips` and `--light-space` set the images' Enhanced look (F4,
ADR 0045 section 8) for every run; unset, the build's (mips on since F3b,
off before it; light srgb). Both
reach the linear filter alone, so under the Classic presets (the nearest
fetch) they change nothing, and the client's start-up line says so.
`--textures remade` dresses the world's images with the remade textures
(T4, ADR 0047; `MERCS_TEXTURES`), all made before the world goes up
(`MERCS_TEXTURES_WAIT=1`) so every frame measured holds them; they need the
linear filter and select the GPU world unless `--world-renderer cpu`
explicitly requests the diagnostic CPU stage (A3). A GPU/linear run whose
client dressed none is refused.

`--world-assets remade` draws the world's remade packages (W4,
`crates/mercs-client/src/world_assets.rs`) found in `--world-assets-dir`
(`;`-separated folders, `MERCS_WORLD_ASSETS_DIR`); only the GPU world draws
them. They select GPU unless `--world-renderer cpu` explicitly requests
the diagnostic stage. Each GPU run must confirm they are drawn; explicit
CPU runs keep archive geometry even where remade sheet collision is active. `--world-assets-sheets` is the terrain
sheets' lever (`always`, `relief`, `never`).

`--views 2` draws every frame for two views (F5, `crates/mercs-client/src/
views.rs`): the stereo preview, two eyes side by side, `MERCS_VIEWS=2`. Each
`--resolutions` entry is then one view's size and the frame is twice as
wide, so `--resolutions 2016x2240 --views 2` measures a headset's two eyes
at their per-eye size against `--views 1` at the same entry. The client's
own line saying so is checked in each run's log.
`--lever` sets one more lever for every run, over the preset's (F6
measured the relief's debug view with `--ground-detail on --lever
MERCS_RELIEF_VIEW=1`); the summary names it.

The third column, `classic-rules` (the owner's answer to wave 1's Q13), is
the Classic presentation over the Classic rules. It flies its own script
(`MERCS_STANDARD_RUN_SCRIPT=classic-rules` when recording), shaped to keep
the Catapult alive under the Classic rules, so its checkpoints are its own.

    python tools/perf/baseline.py compare <before/summary.json> <after/summary.json>

`run` takes the build to measure as `--exe`, so any commit that carries the
standard run's hook (`--record-standard-run` and `--selftest --replay`) can
be measured. Per configuration it runs the profile's `parts` and `frame`
levels alternately, `--repeats` times each (hold on), then one run with the
hold off for the CPU's phases and the whole frames, as
`tools/profile/gpu_passes.py` does. Each replay must match every checkpoint
of its recording; a build whose simulation has changed drifts, and its
figures are flown over a different flight, so the run says so and exits 2.
`--record` records the flights with the measured build first and replays
those instead (same script, its own checkpoints).

The environment is the run's own: every `MERCS_` variable inherited is
dropped and the preset's levers set (`MERCS_PRJ` from the environment or
`--prj`). While it runs the machine's CPU is sampled once a second and the
processes that would load it (cargo, rustc, the linker, Blender, another
client) are counted; a run with a build going (cargo, rustc, the linker),
or with more than `--quiet-threshold` per cent of the machine busy outside
the client, is marked "under load" in the summary.

`--out` must not exist yet (a file open in a viewer will not overwrite).
Run it from the project root, with nothing else running for figures to
quote.
"""
import argparse
import ctypes
import datetime
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT / "tools" / "profile"))
import gpu_passes  # noqa: E402  B1's parsers and the presets' levers

SCENE = "sig2scn1"
# **Another map** (F3): `record --scene <name>` flies the same script there
# (`MERCS_STANDARD_RUN_SCENE`, read by `standard_run::scene`), and its
# flights are named `<scene>-<preset>.flight.json` beside sig2scn1's.
SCENE_LEVER = "MERCS_STANDARD_RUN_SCENE"
FLIGHTS = HERE / "standard-run"
# **The world renderer** (F3, ADR 0045): the stage on the CPU or the world
# the device holds. `--world-renderer` sets the Graphics option's lever for
# every run; unset, the build's default draws it, as it flies: the GPU world
# since F3b, the stage before it.
WORLD_LEVER = "MERCS_WORLD_RENDERER"
WORLD_RENDERERS = ("default", "cpu", "gpu")
RESIDENT = re.compile(r"^(selftest: |)renderer: the world is resident")
# **Whose triangles a non-affine face takes on the GPU path** (F2b, ADR
# 0045): `--world-fan` sets the lever for every run; unset, the preset's
# (`gpu_passes.PRESETS`). The resident line says which was drawn.
FAN_LEVER = "MERCS_WORLD_FAN"
WORLD_FANS = ("default", "original", "faces")
# **The images' Enhanced look** (F4): their mips and the light's space.
MIPS_LEVER = "MERCS_TEXTURE_MIPS"
TEXTURE_MIPS = ("default", "off", "on", "trilinear")
LIGHT_LEVER = "MERCS_LIGHT_SPACE"
LIGHT_SPACES = ("default", "srgb", "linear")
# **The remade textures** (T4): the lever, and the line the GPU world prints
# with how many images it dressed.
TEXTURES_LEVER = "MERCS_TEXTURES"
TEXTURES = ("default", "original", "remade")
DRESSED = re.compile(r"renderer: materials: (?P<n>\d+) of the world's \d+ images dressed")
FAN_DRAWN = (("original", "through the original's fan"), ("faces", "keeps its own triangles"))
# **The world's remade assets** (W4): drawn by the GPU world alone, and the
# client says so once they are held.
ASSETS_LEVER = "MERCS_WORLD_ASSETS"
ASSETS_DIR_LEVER = "MERCS_WORLD_ASSETS_DIR"
ASSETS_SHEETS_LEVER = "MERCS_WORLD_ASSETS_SHEETS"
WORLD_ASSETS = ("default", "original", "remade")
ASSETS_SHEETS = ("default", "always", "relief", "never")
ASSETS_DRAWN = re.compile(r"^(selftest: |)renderer: the world's remade assets are drawn .*: (?P<runs>\d+) runs, (?P<faces>\d+) faces")
# **How many views a frame is drawn for** (F5): `--views 2` sets the stereo
# preview's lever, and the client says so once.
VIEWS_LEVER = "MERCS_VIEWS"
VIEWS_LINE = "views: the frame is drawn for two eyes"
# The remade Catapult on the hardware device; the presets' levers are B1's
# (`gpu_passes.PRESETS`), so the two scripts measure the same settings.
COMMON = {
    "MERCS_MECHS": "remade",
    "MERCS_RENDERER": "hardware",
}
# **The presets are presentations; the rules stay Enhanced.** B1's Classic
# preset also sets the ruleset's levers (`campaign::overrides_from`), and
# under the Classic durability the scripted Catapult is destroyed 25 s in,
# which would measure a wreck for the rest of the run. With the rules held,
# both presets fly the same flight (the same checkpoints), so the two
# columns differ only in how it is drawn.
RULE_LEVERS = {
    "MERCS_DURABILITY",
    "MERCS_LEG_LOSS",
    "MERCS_ARMOUR_FACING",
    "MERCS_CONVERGENCE",
    "MERCS_AI_LINE_OF_FIRE",
    "MERCS_AI_WRECKS",
    "MERCS_FLYERS",
    "MERCS_RETICLE",
    "MERCS_AUDIO_PAN",
}
PRESETS = {
    name: {k: v for k, v in preset.items() if k not in RULE_LEVERS}
    for name, preset in gpu_passes.PRESETS.items()
}
# **The Classic rules too** (the owner's answer to wave 1's Q13): B1's
# Classic preset whole, rules and presentation. The standard script dies
# under these rules, so this preset is recorded from the Classic-rules
# script (`standard_run::Script::ClassicRules`), named by the lever below.
PRESETS["classic-rules"] = dict(gpu_passes.PRESETS["classic"])
assert RULE_LEVERS <= PRESETS["classic-rules"].keys()
SCRIPT_LEVER = "MERCS_STANDARD_RUN_SCRIPT"
SCRIPTS = {"classic-rules": "classic-rules"}
DEFAULT_PRESETS = "classic,enhanced,classic-rules"
# **Ground detail on and off** (the plan's "every time"). Off is the
# original's flat floor, every preset's default. On is the ground relief at
# its starting strength (G3, ADR 0048): `MERCS_RELIEF=1`. The relief is a
# `Rules` field, so it is recorded in a flight and pinned on replay: each
# state needs its own recordings (`record --ground-detail on`), named by
# `flight_name`.
GROUND_DETAIL = {"off": {}, "on": {"MERCS_RELIEF": "1"}}
BUILDS = ("cargo.exe", "rustc.exe", "link.exe", "cl.exe", "c1.exe", "c1xx.exe",
          "msbuild.exe", "ninja.exe", "cmake.exe", "gcc.exe", "g++.exe",
          "cc1.exe", "cc1plus.exe", "clang.exe", "clang++.exe", "csc.exe")
BUSY_IMAGES = (*BUILDS, "blender.exe", "mercs-client.exe")
CRASH = (3221225477, -1073741819)  # 0xC0000005, seen intermittently by B2
# The longest one client run may take, seconds: a 70 s flight with its
# load and its device's set-up, many times over.
CLIENT_TIMEOUT = 900

OK = re.compile(r"^flight: the replay is over at (?P<s>\d+) s, every one of its (?P<n>\d+) checkpoints matched")
DRIFT = re.compile(r"^flight: the replay (has drifted|is over; it drifted)")
PROBE = re.compile(r"^selftest: renderer probe: (?P<text>.*)$")


def flight_name(preset, ground, scene=SCENE):
    name = f"{preset}.flight.json" if ground == "off" else f"{preset}-ground-{ground}.flight.json"
    return name if scene == SCENE else f"{scene}-{name}"


def flight_scene(path):
    """The scene a recorded flight was flown on (its first argument)."""
    header = json.loads(Path(path).read_text(encoding="utf-8"))["header"]
    return (header.get("arguments") or [SCENE])[0]


def world_levers(renderer, fan="default", mips="default", light="default", assets="default", assets_dir=None, sheets="default", textures="default"):
    levers = {} if renderer == "default" else {WORLD_LEVER: renderer}
    if assets != "default":
        levers[ASSETS_LEVER] = assets
    if assets_dir:
        levers[ASSETS_DIR_LEVER] = assets_dir
    if sheets != "default":
        levers[ASSETS_SHEETS_LEVER] = sheets
    if fan != "default":
        levers[FAN_LEVER] = fan
    if mips != "default":
        levers[MIPS_LEVER] = mips
    if light != "default":
        levers[LIGHT_LEVER] = light
    if textures != "default":
        levers[TEXTURES_LEVER] = textures
        if textures == "remade":
            levers["MERCS_TEXTURES_WAIT"] = "1"
    return levers


def fan_drawn(text):
    """Whose triangles the resident world drew, from its line; None for the stage."""
    for line in text.splitlines():
        if RESIDENT.match(line):
            return next((name for name, words in FAN_DRAWN if words in line), "?")
    return None


def sha(path, n=16):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()[:n]


def environment(prj, *extra):
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("MERCS_")}
    env["MERCS_PRJ"] = prj
    env.update(COMMON)
    for e in extra:
        env.update(e)
    return env


def levers(env):
    return " ".join(f"{k}={v}" for k, v in sorted(env.items()) if k.startswith("MERCS_") and k != "MERCS_PRJ")


# ---- the machine's load -------------------------------------------------

class _FileTime(ctypes.Structure):
    _fields_ = [("lo", wintypes.DWORD), ("hi", wintypes.DWORD)]

    def value(self):
        return (self.hi << 32) | self.lo


def _system_times():
    idle, kernel, user = _FileTime(), _FileTime(), _FileTime()
    ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
    # Kernel time includes idle time.
    return idle.value(), kernel.value() + user.value()


def _process_time(handle):
    c, e, k, u = _FileTime(), _FileTime(), _FileTime(), _FileTime()
    if not ctypes.windll.kernel32.GetProcessTimes(wintypes.HANDLE(handle), ctypes.byref(c), ctypes.byref(e), ctypes.byref(k), ctypes.byref(u)):
        return None
    return k.value() + u.value()


def busy_processes():
    try:
        text = subprocess.run(["tasklist", "/FO", "CSV", "/NH"], capture_output=True, text=True, timeout=30).stdout
    except (OSError, subprocess.SubprocessError):
        return {}
    counts = {}
    for line in text.splitlines():
        name = line.split('","')[0].strip('"').lower()
        if name in BUSY_IMAGES:
            counts[name] = counts.get(name, 0) + 1
    return counts


class LoadSampler:
    """The machine's CPU once a second, the client's own share taken out,
    and the busy processes every ten seconds, while one run lasts."""

    def __init__(self, process):
        self.process = process
        self.samples = []  # (machine busy %, others busy %)
        self.census = []
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True)

    def __enter__(self):
        self._thread.start()
        return self

    def __exit__(self, *exc):
        self._stop.set()
        self._thread.join()

    def _run(self):
        handle = int(self.process._handle)
        idle0, total0 = _system_times()
        own0 = _process_time(handle) or 0
        tick = 0
        while not self._stop.wait(1.0):
            idle1, total1 = _system_times()
            own1 = _process_time(handle)
            if own1 is None:
                own1 = own0
            span = total1 - total0
            if span > 0:
                busy = 100.0 * (span - (idle1 - idle0)) / span
                own = 100.0 * (own1 - own0) / span
                self.samples.append((busy, max(0.0, busy - own)))
            idle0, total0, own0 = idle1, total1, own1
            if tick % 10 == 0:
                census = busy_processes()
                census["mercs-client.exe"] = census.get("mercs-client.exe", 0) - 1  # this run's
                self.census.append({k: v for k, v in census.items() if v > 0})
            tick += 1

    def report(self, threshold):
        if not self.samples:
            return {"machine": 0.0, "others": 0.0, "others_max": 0.0, "busy": [], "under_load": False}
        machine = sum(s[0] for s in self.samples) / len(self.samples)
        others = sum(s[1] for s in self.samples) / len(self.samples)
        worst = max(s[1] for s in self.samples)
        seen = sorted({name for c in self.census for name in c})
        return {
            "machine": round(machine, 1),
            "others": round(others, 1),
            "others_max": round(worst, 1),
            "busy": seen,
            # A build running is load whatever its share this second; an
            # open Blender or another client is load only by what it uses.
            "under_load": any(name in BUILDS for name in seen) or others > threshold,
        }


# ---- one run --------------------------------------------------------------

def profile_run(exe, env, log, threshold, expected_checkpoints, attempts=3):
    """One profiled replay; its parsed figures, checkpoints and load."""
    for attempt in range(1, attempts + 1):
        started = time.time()
        with open(log, "w", encoding="utf-8", errors="replace") as out:
            process = subprocess.Popen([exe, "--selftest", env["_SCENE"], "--replay", env["_FLIGHT"]], env={k: v for k, v in env.items() if not k.startswith("_")}, stdout=out, stderr=subprocess.STDOUT)
            with LoadSampler(process) as sampler:
                # Bounded, as every client run is: a client stalled on the
                # GPU is killed rather than holding the machine.
                try:
                    status = process.wait(timeout=CLIENT_TIMEOUT)
                except subprocess.TimeoutExpired:
                    process.kill()
                    status = process.wait()
                    print(f"  no exit in {CLIENT_TIMEOUT} s; killed", flush=True)
        load = sampler.report(threshold)
        if status in CRASH and attempt < attempts:
            os.replace(log, f"{log[:-4]}-crashed-{attempt}.txt")
            print(f"  exit {status:#x}, retried", flush=True)
            continue
        break
    text = Path(log).read_text(encoding="utf-8", errors="replace")
    if status != 0:
        sys.exit(f"{log}: exit status {status}")
    rows, timers, cpu, whole, matched, drifted, probe = {}, None, None, None, None, False, None
    for line in text.splitlines():
        if m := gpu_passes.ROW.match(line):
            rows[m["label"]] = (float(m["mean"]), float(m["p95"]), float(m["max"]))
        elif m := gpu_passes.TIMERS.match(line):
            timers = m["text"]
        elif m := gpu_passes.CPU.match(line):
            phases = {p["name"]: (float(p["mean"]), float(p["worst"])) for p in gpu_passes.PHASE.finditer(m["rest"])}
            cpu = {"steps": float(m["steps"]), "hooks": float(m["hooks"]), "frames": int(m["frames"]), "frame": float(m["frame"]), "phases": phases}
        elif m := gpu_passes.WHOLE.match(line):
            whole = m["text"]
        elif m := OK.match(line):
            matched = int(m["n"])
        elif DRIFT.match(line):
            drifted = True
        elif m := PROBE.match(line):
            probe = m["text"]
    if timers is None:
        sys.exit(f"{log}: no GPU timer report; is this a build with hardware/gpu_timer.rs?")
    # **Which world was drawn**, from the client's own line, not the lever:
    # a GPU run whose world stayed with the stage measures the stage.
    resident = any(RESIDENT.match(line) for line in text.splitlines())
    if env.get(WORLD_LEVER) == "gpu" and not resident:
        sys.exit(f"{log}: {WORLD_LEVER}=gpu, but the world was not made resident")
    # A3: explicit CPU diagnosis wins over both remade-content requests.
    explicit_cpu = env.get(WORLD_LEVER) == "cpu"
    if explicit_cpu and resident:
        sys.exit(f"{log}: {WORLD_LEVER}=cpu, but the world was made resident")
    if env.get(TEXTURES_LEVER) == "remade" and not explicit_cpu and not resident:
        sys.exit(f"{log}: {TEXTURES_LEVER}=remade, but the world was not made resident")
    stereo = VIEWS_LINE in text
    if bool(env.get(VIEWS_LEVER)) != stereo:
        sys.exit(f"{log}: {VIEWS_LEVER}={env.get(VIEWS_LEVER)}, but the client {'drew' if stereo else 'did not draw'} two views")
    fan = fan_drawn(text)
    if resident and env.get(FAN_LEVER) and fan not in ("?", env[FAN_LEVER]):
        sys.exit(f"{log}: {FAN_LEVER}={env[FAN_LEVER]}, but the world drew {fan}")
    assets = next((m for m in map(ASSETS_DRAWN.match, text.splitlines()) if m), None)
    if env.get(ASSETS_LEVER) == "remade" and not explicit_cpu and not assets:
        sys.exit(f"{log}: {ASSETS_LEVER}=remade, but the client did not say the remade assets are drawn")
    dressed = max((int(m["n"]) for m in DRESSED.finditer(text)), default=0)
    if env.get(TEXTURES_LEVER) == "remade" and resident and env.get("MERCS_TEXTURE_FILTER") != "nearest" and dressed == 0:
        sys.exit(f"{log}: {TEXTURES_LEVER}=remade on the GPU world, but no image was dressed")
    checkpoints = "matched" if matched == expected_checkpoints and not drifted else ("DRIFTED" if drifted else f"INCOMPLETE ({matched} of {expected_checkpoints})")
    return {
        "rows": rows,
        "timers": timers,
        "cpu": cpu,
        "whole": whole,
        "checkpoints": checkpoints,
        "load": load,
        "seconds": round(time.time() - started, 1),
        "attempts": attempt,
        "probe": probe,
        "atlas_filled": text.count("glyph atlas filled"),
        "errors": text.count("reported an error"),
        "world": "gpu" if resident else "cpu",
        "fan": fan or "stage",
        "assets": f"{assets['runs']} runs, {assets['faces']} faces" if assets else "original",
        "dressed": dressed,
    }


def whole_numbers(text):
    """median, p95 and the share over 16.7 ms from a `whole frames` line."""
    if not text:
        return None
    m = re.search(r"median (?P<med>[\d.]+) ms, p95 (?P<p95>[\d.]+), p99 (?P<p99>[\d.]+), worst (?P<worst>[\d.]+); (?P<over>\d+) over 16.7 ms \((?P<share>[\d.]+)%\)", text)
    return {k: float(v) for k, v in m.groupdict().items()} if m else None


def record(exe, prj, presets, ground, folder, scene=SCENE, world=None, extra=None):
    folder.mkdir(parents=True, exist_ok=False)
    written = {}
    for preset in presets:
        flight = folder / flight_name(preset, ground, scene)
        script = SCRIPTS.get(preset, "standard")
        # Record the same geometry/rules as the measured replay. In particular,
        # a recording without remade sheets pins original collision forever;
        # enabling packages only during profiling cannot change its header.
        env = environment(prj, PRESETS[preset], GROUND_DETAIL[ground], world or {}, extra or {},
                          {SCENE_LEVER: scene, SCRIPT_LEVER: script})
        log = folder / f"record-{flight_name(preset, ground, scene).removesuffix('.flight.json')}.txt"
        with open(log, "w", encoding="utf-8", errors="replace") as out:
            status = subprocess.run([exe, "--record-standard-run", str(flight)], env=env,
                                    stdout=out, stderr=subprocess.STDOUT, timeout=CLIENT_TIMEOUT).returncode
        if status != 0 or not flight.is_file():
            sys.exit(f"{log}: the recording failed, exit status {status}")
        # A build from before the scene lever records sig2scn1 whatever it
        # is asked.
        if flight_scene(flight) != scene:
            sys.exit(f"{flight}: recorded on {flight_scene(flight)}, not {scene}; does this build read {SCENE_LEVER}?")
        summary = [line for line in log.read_text(encoding="utf-8", errors="replace").splitlines() if line.startswith("standard run:")]
        # A build from before the script lever records the standard script
        # whatever it is asked, and under the Classic rules that one dies.
        if script != "standard" and not any(f"recording the {script} script" in line for line in summary):
            sys.exit(f"{log}: no line saying the {script} script was recorded; does this build read {SCRIPT_LEVER}?")
        # A wreck for the rest of the run would measure a different frame.
        if summary and "destroyed" in summary[-1].rsplit(";", 1)[-1]:
            sys.exit(f"{log}: the Catapult was destroyed in {flight}; the run would measure a wreck")
        print(f"{preset}: {flight} ({flight.stat().st_size} bytes, sha256 {sha(flight)})")
        for line in summary[-2:]:
            print(f"  {line}")
        written[preset] = flight
    return written


def machine():
    info = {"os": platform.platform(), "python": platform.python_version()}
    try:
        info["cpu"] = subprocess.run(["powershell", "-NoProfile", "-Command", "(Get-CimInstance Win32_Processor).Name"], capture_output=True, text=True, timeout=60).stdout.strip()
        ram = subprocess.run(["powershell", "-NoProfile", "-Command", "(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory"], capture_output=True, text=True, timeout=60).stdout.strip()
        info["ram_gb"] = round(int(ram) / 2**30)
    except (OSError, ValueError, subprocess.SubprocessError):
        pass
    try:
        gpu = subprocess.run(["nvidia-smi", "--query-gpu=name,driver_version,pcie.link.gen.max,power.limit", "--format=csv,noheader"], capture_output=True, text=True, timeout=60).stdout.strip()
        info["gpu"] = gpu
    except (OSError, subprocess.SubprocessError):
        info["gpu"] = "nvidia-smi unavailable"
    info["logical_cpus"] = os.cpu_count()
    return info


def fmt_row(r, label):
    v = r["rows"].get(label)
    return f"{v[0]:.3f}" if v else ""


def run(args):
    prj = args.prj
    if not prj:
        sys.exit("MERCS_PRJ is not set and --prj was not given")
    exe = str(Path(args.exe).resolve())
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=False)
    presets = args.presets.split(",")
    resolutions = args.resolutions.split(",")
    extra = dict(lever.split("=", 1) for lever in args.lever)
    if any(not k.startswith("MERCS_") for k in extra):
        sys.exit(f"--lever takes MERCS_<NAME>=<value>: {args.lever}")
    selected_world = world_levers(args.world_renderer, args.world_fan, args.texture_mips,
                                  args.light_space, args.world_assets, args.world_assets_dir,
                                  args.world_assets_sheets, args.textures)
    if args.record:
        flights = record(exe, prj, presets, args.ground_detail, out / "flights", args.scene,
                         selected_world, extra)
    else:
        flights = {p: Path(args.flights) / flight_name(p, args.ground_detail, args.scene) for p in presets}
        for p, f in flights.items():
            if not f.is_file():
                sys.exit(f"{f}: no recording for {p} on {args.scene} with ground detail {args.ground_detail}; record one (`record`)")
            if flight_scene(f) != args.scene:
                sys.exit(f"{f}: a flight on {flight_scene(f)}, not {args.scene}")
    checkpoints = {p: len(json.loads(Path(f).read_text(encoding="utf-8"))["checkpoints"]) for p, f in flights.items()}
    report = {
        "date": f"{datetime.datetime.now():%Y-%m-%d %H:%M}",
        "label": args.label,
        "exe": exe,
        "exe_sha256": sha(exe),
        "machine": machine(),
        "ground_detail": args.ground_detail,
        "scene": args.scene,
        "world_renderer": args.world_renderer,
        "world_fan": args.world_fan,
        "views": args.views,
        "texture_mips": args.texture_mips,
        "light_space": args.light_space,
        "levers": extra,
        "world_assets": args.world_assets,
        "world_assets_sheets": args.world_assets_sheets,
        "textures": args.textures,
        "repeats": args.repeats,
        "flights": {p: {"path": str(f), "sha256": sha(f), "checkpoints": checkpoints[p]} for p, f in flights.items()},
        "command": f"{exe} --selftest {args.scene} --replay <flight>",
        "configs": {},
    }
    begun = time.time()
    for resolution in resolutions:
        for preset in presets:
            name = f"{preset}-{resolution}"
            # One view's size; the frame holds `--views` of them side by side.
            width, height = resolution.split("x")
            frame = f"{int(width) * args.views}x{height}"
            views = {VIEWS_LEVER: "2"} if args.views == 2 else {}
            base = environment(prj, PRESETS[preset], GROUND_DETAIL[args.ground_detail], selected_world, views, extra, {"MERCS_RESOLUTION": frame, "MERCS_SELFTEST_PROFILE": "1", "_FLIGHT": str(flights[preset]), "_SCENE": args.scene})
            parts, frames = [], []
            for k in range(args.repeats):
                for level, into in (("parts", parts), ("frame", frames)):
                    stem = out / f"{name}-{level}-{k + 1}"
                    env = {**base, "MERCS_SELFTEST_PROFILE_GPU": level, "MERCS_SELFTEST_PROFILE_CSV": str(stem) + ".csv"}
                    print(f"{name}: {level} run {k + 1}", flush=True)
                    r = profile_run(exe, env, str(stem) + ".txt", args.quiet_threshold, checkpoints[preset])
                    print(f"  {r['seconds']} s, checkpoints {r['checkpoints']}, others' CPU {r['load']['others']}%{' UNDER LOAD' if r['load']['under_load'] else ''}", flush=True)
                    into.append(r)
            stem = out / f"{name}-holdoff"
            env = {**base, "MERCS_SELFTEST_PROFILE_HOLD": "0", "MERCS_SELFTEST_PROFILE_CSV": str(stem) + ".csv"}
            print(f"{name}: hold off", flush=True)
            hold_off = profile_run(exe, env, str(stem) + ".txt", args.quiet_threshold, checkpoints[preset])
            print(f"  {hold_off['seconds']} s, checkpoints {hold_off['checkpoints']}, others' CPU {hold_off['load']['others']}%{' UNDER LOAD' if hold_off['load']['under_load'] else ''}", flush=True)
            every = parts + frames + [hold_off]
            report["configs"][name] = {
                "preset": preset,
                "resolution": resolution,
                "frame": frame,
                "levers": levers(base),
                "rows": {label: list(v[:3]) + [v[3]] for label, v in gpu_passes.merge(parts).items()},
                "frame_span": list(gpu_passes.merge(frames)["frame span"][:3]),
                "frame_repeats": [list(r["rows"]["frame span"][:3]) for r in frames],
                "hold_off": {"cpu": hold_off["cpu"], "whole": hold_off["whole"], "whole_numbers": whole_numbers(hold_off["whole"]), "rows": hold_off["rows"]},
                "timers": [r["timers"] for r in parts + frames],
                "checkpoints": sorted({r["checkpoints"] for r in every}),
                "load": [r["load"] for r in every],
                "under_load": any(r["load"]["under_load"] for r in every),
                "retries": sum(r["attempts"] - 1 for r in every),
                "atlas_filled": sum(r["atlas_filled"] for r in every),
                "errors": sum(r["errors"] for r in every),
                "probe": every[0]["probe"],
                "world": sorted({r["world"] for r in every}),
                "fan": sorted({r["fan"] for r in every}),
                "assets": sorted({r["assets"] for r in every}),
                "dressed": sorted({r["dressed"] for r in every}),
            }
    report["minutes"] = round((time.time() - begun) / 60, 1)
    (out / "summary.json").write_text(json.dumps(report, indent=1), encoding="utf-8")
    (out / "summary.md").write_text(summary_md(report), encoding="utf-8")
    print(f"wrote {out / 'summary.md'}")
    drift = [n for n, c in report["configs"].items() if c["checkpoints"] != ["matched"]]
    if drift:
        print(f"the replay did not match its recording in {', '.join(drift)}: these figures fly a different flight")
        sys.exit(2)


HEADLINE = [
    ("GPU frame (frame runs)", lambda c: c["frame_span"][0]),
    ("GPU frame p95", lambda c: c["frame_span"][1]),
    ("interior opaque", lambda c: c["rows"].get("interior: opaque (lights per fragment)", [0])[0]),
    ("world fans", lambda c: c["rows"].get("world: fans", [0])[0]),
    ("CPU compose (hold off)", lambda c: (c["hold_off"]["cpu"] or {}).get("frame", 0.0)),
    ("CPU cockpit phase", lambda c: (c["hold_off"]["cpu"] or {}).get("phases", {}).get("cockpit", (0.0,))[0]),
    ("CPU steps", lambda c: (c["hold_off"]["cpu"] or {}).get("steps", 0.0)),
    ("whole frame median", lambda c: (c["hold_off"]["whole_numbers"] or {}).get("med", 0.0)),
    ("whole frame p95", lambda c: (c["hold_off"]["whole_numbers"] or {}).get("p95", 0.0)),
]


def summary_md(r):
    m = r["machine"]
    lines = [
        "# The standard run",
        "",
        f"{r['date']}, {r['label'] or 'no label'}. `{r['exe']}` (sha256 {r['exe_sha256']}), {r['repeats']} of each level, ground detail {r['ground_detail']}, {r.get('minutes', '?')} minutes.",
        "",
        f"Scene {r.get('scene', SCENE)}; {r.get('views', 1)} view(s) a frame, each at the configuration's resolution; world renderer {r.get('world_renderer', 'default')}, fan {r.get('world_fan', 'default')} (drawn: " + "; ".join(f"{n} {'/'.join(c.get('world', ['?']))} {'/'.join(c.get('fan', ['?']))}" for n, c in r["configs"].items()) + ")"
        + ("; levers " + " ".join(f"{k}={v}" for k, v in r["levers"].items()) if r.get("levers") else "") + ".",
        "",
        f"World assets {r.get('world_assets', 'default')}, sheets {r.get('world_assets_sheets', 'default')} (drawn: " + "; ".join(f"{n} {'/'.join(c.get('assets', ['original']))}" for n, c in r["configs"].items()) + ").",
        "",
        f"Machine: {m.get('cpu', '?')}, {m.get('logical_cpus')} logical CPUs, {m.get('ram_gb', '?')} GB; GPU {m.get('gpu')}; {m.get('os')}.",
        "",
        "Flights: " + "; ".join(f"{p} `{f['path']}` (sha256 {f['sha256']}, {f['checkpoints']} checkpoints)" for p, f in r["flights"].items()) + ".",
        "",
        f"Each run: `{r['command']}`.",
        "",
        "## Headline, milliseconds",
        "",
        "| configuration | " + " | ".join(h for h, _ in HEADLINE) + " | checkpoints | load |",
        "| --- | " + " | ".join("---:" for _ in HEADLINE) + " | --- | --- |",
    ]
    for name, c in r["configs"].items():
        load = "under load" if c["under_load"] else "quiet"
        lines.append(f"| {name} | " + " | ".join(f"{f(c):.3f}" if f(c) < 10 else f"{f(c):.2f}" for _, f in HEADLINE) + f" | {', '.join(c['checkpoints'])} | {load} |")
    for name, c in r["configs"].items():
        lines += ["", f"## {name}", "", f"Levers: `{c['levers']}`.", "", f"Adapter: {c['probe']}.", ""]
        for t in c["timers"]:
            lines.append(f"- {t}")
        lines += ["", "| GPU row (hold on) | mean ms | p95 ms | worst ms |", "| --- | ---: | ---: | ---: |"]
        for label, v in c["rows"].items():
            if label in ("hold (not in the frame)", "CPU recording (beside the hold)"):
                continue
            lines.append(f"| {label} | {v[0]:.3f} | {v[1]:.3f} | {v[2]:.3f} |")
        s = c["frame_span"]
        lines.append(f"| **independent: frame span, `frame` runs** | {s[0]:.3f} | {s[1]:.3f} | {s[2]:.3f} |")
        cpu = c["hold_off"]["cpu"]
        if cpu:
            phases = ", ".join(f"{n} {v[0]:.2f}" for n, v in cpu["phases"].items() if v[0] >= 0.005)
            lines += ["", f"CPU, hold off ({cpu['frames']} frames): steps {cpu['steps']:.2f} ms, hooks {cpu['hooks']:.2f} ms, compose {cpu['frame']:.2f} ms: {phases}."]
        lines += [f"Whole frames, hold off: {c['hold_off']['whole']}."]
        loads = "; ".join(f"{l['others']}% (max {l['others_max']}%){' with ' + ', '.join(l['busy']) if l['busy'] else ''}" for l in c["load"])
        lines += ["", f"Others' CPU per run (the machine's busy share less the client's): {loads}. Retries after a crash: {c['retries']}. 'glyph atlas filled' {c['atlas_filled']}, 'reported an error' {c['errors']}."]
    return "\n".join(lines) + "\n"


def compare(args):
    a = json.loads(Path(args.before).read_text(encoding="utf-8"))
    b = json.loads(Path(args.after).read_text(encoding="utf-8"))
    print(f"before: {a['label']} ({a['date']}); after: {b['label']} ({b['date']})\n")
    print("| configuration | figure | before | after | change |")
    print("| --- | --- | ---: | ---: | ---: |")
    for name, cb in b["configs"].items():
        ca = a["configs"].get(name)
        if not ca:
            continue
        for label, f in HEADLINE:
            x, y = f(ca), f(cb)
            change = f"{100 * (y - x) / x:+.0f}%" if x else ""
            print(f"| {name} | {label} | {x:.3f} | {y:.3f} | {change} |")
    for side, r in (("before", a), ("after", b)):
        loaded = [n for n, c in r["configs"].items() if c["under_load"]]
        if loaded:
            print(f"\n{side}: taken under load in {', '.join(loaded)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("run")
    p.add_argument("--exe", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--label", default="")
    p.add_argument("--prj", default=os.environ.get("MERCS_PRJ"))
    p.add_argument("--resolutions", default="3840x2160,2016x2240")
    p.add_argument("--presets", default=DEFAULT_PRESETS)
    p.add_argument("--repeats", type=int, default=2)
    p.add_argument("--ground-detail", default="off", choices=sorted(GROUND_DETAIL))
    p.add_argument("--flights", default=str(FLIGHTS))
    p.add_argument("--scene", default=SCENE, help="the map; its flights are <scene>-<preset>.flight.json")
    p.add_argument("--world-renderer", default="default", choices=WORLD_RENDERERS, help=f"sets {WORLD_LEVER}; default leaves it to the build (gpu since F3b, cpu before)")
    p.add_argument("--world-fan", default="default", choices=WORLD_FANS, help=f"sets {FAN_LEVER}; default leaves it to each preset")
    p.add_argument("--views", type=int, default=1, choices=(1, 2), help=f"2 sets {VIEWS_LEVER}: two views side by side, each at the resolution")
    p.add_argument("--texture-mips", default="default", choices=TEXTURE_MIPS, help=f"sets {MIPS_LEVER}; default leaves it to the build (on since F3b, off before)")
    p.add_argument("--light-space", default="default", choices=LIGHT_SPACES, help=f"sets {LIGHT_LEVER}; default leaves it to the build (srgb)")
    p.add_argument("--lever", action="append", default=[], help="MERCS_<NAME>=<value>, set for every run over the preset's; repeatable")
    p.add_argument("--world-assets", default="default", choices=WORLD_ASSETS, help=f"sets {ASSETS_LEVER}; default leaves it to the build (original)")
    p.add_argument("--world-assets-dir", default=None, help=f"sets {ASSETS_DIR_LEVER}: the packages' folders, ';'-separated")
    p.add_argument("--world-assets-sheets", default="default", choices=ASSETS_SHEETS, help=f"sets {ASSETS_SHEETS_LEVER}")
    p.add_argument("--textures", default="default", choices=TEXTURES, help=f"sets {TEXTURES_LEVER}; remade makes them before the world goes up; default leaves it to the build (original)")
    p.add_argument("--record", action="store_true", help="record the flights with this build first")
    p.add_argument("--quiet-threshold", type=float, default=5.0, help="per cent of the machine others may use")
    r = sub.add_parser("record")
    r.add_argument("--exe", required=True)
    r.add_argument("--out", required=True)
    r.add_argument("--prj", default=os.environ.get("MERCS_PRJ"))
    r.add_argument("--presets", default=DEFAULT_PRESETS)
    r.add_argument("--ground-detail", default="off", choices=sorted(GROUND_DETAIL))
    r.add_argument("--scene", default=SCENE)
    c = sub.add_parser("compare")
    c.add_argument("before")
    c.add_argument("after")
    args = parser.parse_args()
    if args.command == "run":
        run(args)
    elif args.command == "record":
        if not args.prj:
            sys.exit("MERCS_PRJ is not set and --prj was not given")
        record(str(Path(args.exe).resolve()), args.prj, args.presets.split(","), args.ground_detail, Path(args.out), args.scene)
    else:
        compare(args)


if __name__ == "__main__":
    main()

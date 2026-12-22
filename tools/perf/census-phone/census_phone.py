"""The phone's frame census (android lane, phase B), modelled on the GTX 960's
(tools/perf/census960): the client's cockpit self-test under
MERCS_SELFTEST_PROFILE with the GPU's timers one row a pass, on the owner's
phone over adb, the phone's temperatures and battery current sampled beside
every run.

    python -I census_phone.py plan  --cases city --variants high
    python -I census_phone.py run   --cases city,desert --variants low,medium,high,max --tag levels1
    python -I census_phone.py sum   <results folder>...            (a table per run, then means)
    python -I census_phone.py table <results folder>...            (the means as Markdown)

A run, one case under one variant:
  1. **the rest**: the phone left idle until its CPU and battery are back
     under `--cool-cpu` / `--cool-battery` (degrees C; the owner's active
     cooler is on, so this is quick), at least `--rest` seconds; a Shift key
     every minute keeps the screen from timing out (it renews the user's
     activity and nothing reads it on the launcher);
  2. `env.txt` written into the client's external files folder: the case's
     arguments (`MERCS_ARGS`), the self-test's levers (census960.ps1's), the
     variant's levers, every output under `files/census/`;
  3. the client force-stopped, logcat cleared and read live (`adb.exe`
     itself, so stopping it stops it), a sampler started on the phone (one
     `adb shell` loop: the thermal HAL's temperatures and status, the
     battery's current and charge counter, the CPU clusters' clocks, every
     2 s while the client runs; about 35 ms of the phone's time a sample),
     then the activity launched;
  4. the client runs its self-test and ends its own process; the run waits
     for that (`--limit` seconds at most, then force-stops it);
  5. the client's lines (logcat's prefix taken off) become `stdout.log`, the
     form census960.py reads, beside `profile.csv`, `client.log`,
     `env.txt`, `thermal.txt` (the sampler's lines) and `run.json`.

Variants are names (`low`, `medium`, `high`, `max`: MERCS_QUALITY; `s50`,
`s67`, `s80`: High at that render scale; `r1080`: High at 1920x1080, the
GTX 960's pixels; `xground`, `xdressing`, `xshadows`, `xlights`, `xvariety`:
High with that part off) or `label:K=V;K=V`.

**Mali times whole render passes only.** The timers' marks inside a pass
resolve to its edges on a tiler, so the world's pass is one row (`world:
fans`: the relief ground, the plants, the sky, the Mechs and the cockpit);
the shadow map, post and the HUD are passes of their own. The `x` variants
split the world's pass by difference. With `--repeats 2` the second pass
runs the cases and the variants in reverse order, as census960.ps1 does.

The phone draws what a phone player gets: the client's own defaults under
the level, the archive's install tree in the app's storage, no remade data
(phase C), at the screen's 2772x1272 unless a variant says otherwise.
"""
import argparse
import csv
import json
import os
import re
import statistics as st
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "census960"))
import census960  # noqa: E402  (its functions only; it runs nothing on import)

SERIAL = os.environ.get("ANDROID_SERIAL") or subprocess.run(
    ["adb", "get-serialno"], capture_output=True, text=True).stdout.strip()
# The developer app (`tools/android/build-apk.ps1`), which installs beside a
# player's own. **The packaged apps cannot be measured this way**: a
# launcher-managed game ignores `env.txt` (`android.rs`), so every lever and
# the frame log would silently be left out. MERCS_CENSUS_PKG names another
# developer build.
PKG = os.environ.get("MERCS_CENSUS_PKG") or "com.openmercs.client"
FILES = f"/sdcard/Android/data/{PKG}/files"
OUT = f"{FILES}/census"
SCREEN = "2772x1272"

# census960.ps1's self-test levers (fly960.ps1's), and its CPU split.
SELFTEST = {
    "MERCS_SELFTEST_DAMAGE": "1", "MERCS_SELFTEST_EXPLOSION": "0,0,-100000",
    "MERCS_SELFTEST_LOCK": "scanned", "MERCS_SELFTEST_PROFILE": "1",
    "MERCS_SELFTEST_PROFILE_GPU": "on", "MERCS_SELFTEST_PROFILE_HOLD": "0",
    "MERCS_LIT_SPLIT": "1000", "MERCS_COCKPIT_SCREEN_PROFILE": "1",
}
# census960.ps1's Classic preset (its look and its rules).
CLASSIC = {
    "MERCS_EIGHT_BIT": "on", "MERCS_ENHANCED_HUD": "0", "MERCS_FADES": "classic", "MERCS_CORNER_MARKS": "classic",
    "MERCS_DEATH_CARD": "classic", "MERCS_LIGHT_FALLOFF": "off", "MERCS_MECHS": "archive", "MERCS_ROTOR": "flipbook",
    "MERCS_SKY": "original", "MERCS_THERMAL": "whole", "MERCS_VIEW_PITCH": "level",
    "MERCS_WORLD_EFFECT_CARDS": "recovered", "MERCS_WORLD_FAN": "original", "MERCS_FALLS": "recovered",
    "MERCS_RELIEF": "classic", "MERCS_MECH_GAIT": "classic", "MERCS_ROOF_TIERS": "classic",
    "MERCS_WEAPON_PACE": "classic", "MERCS_WALKOFF_PUSH": "classic", "MERCS_MISSILE_LET_GO": "classic",
    "MERCS_MISSILE_LEAD": "classic", "MERCS_SPLASH_CROWD": "classic", "MERCS_SHOT_GROUND": "classic",
    "MERCS_ACTOR_GROUND": "classic", "MERCS_TANK_DRIVE": "classic", "MERCS_TANK_ARMOUR": "classic",
    "MERCS_LEG_LOSS": "classic", "MERCS_ARMOUR_FACING": "classic", "MERCS_CONVERGENCE": "classic",
    "MERCS_AI_LINE_OF_FIRE": "classic", "MERCS_AI_WRECKS": "classic", "MERCS_FLYERS": "classic",
    "MERCS_RETICLE": "classic", "MERCS_MISSILE_LOCK": "classic", "MERCS_DISABLE_ON_LEG": "classic",
    "MERCS_MISSILE_AIM": "classic", "MERCS_RELIEF_AI": "classic", "MERCS_AI_PROBE": "classic",
    "MERCS_AI_STEERING": "classic",
}
# The staged heavy fight's cost run (census960.ps1's `$cost`).
COST = {"MERCS_DEBRIS_REVIEW_COST": "1", "MERCS_DEBRIS_REVIEW_COST_FIRE": "1", "MERCS_LIT_SPLIT_EVERY": "120"}

CASES = {
    "city": {"args": "--selftest bet1scn1 --mech catapult"},
    "desert": {"args": "--selftest gra3scn1 --mech catapult"},
    "dunes": {"args": "--selftest tra1scn1 --mech catapult"},
    "hills": {"args": "--selftest dou1scn1 --mech catapult"},
    "canyon": {"args": "--selftest sig2scn1 --mech catapult"},
    "base": {"args": "--selftest lut4scn1 --mech catapult"},
    "city-classic": {"args": "--selftest bet1scn1 --mech catapult", "levers": CLASSIC},
    "fight": {"args": "--probe debris-review bet1scn1", "levers": COST},
    # **A flight in the real window** (the GTX 960 census's window cases):
    # the owner's recorded bet1 flight (Enhanced, relief), 60 s from its
    # start, the cockpit, presented to the screen, every frame logged
    # (`MERCS_FRAME_LOG`). Presenting matters on this phone: MediaTek's frame
    # governor (fpsgo) sets the CPU's clocks from the frames an app queues,
    # and an off-screen self-test queues none.
    "city-win": {"args": f"--scene {FILES}/census-scene-bet1-cockpit.json", "window": True},
    # **A heavy remade scene in the window** (the Mali lane's third session,
    # after the Mac's tour: the remade sheets' geometry is 3 to 6 ms on the
    # M2's heavy scenes, and bet1 has none): `standard_run.rs`'s script
    # recorded on sig2scn1 against the flight package's roots the phone holds
    # (93 remade blocks, 1,594,671 faces), 70 s, the cockpit.
    "sig2-win": {"args": f"--scene {FILES}/census-scene-sig2-cockpit.json", "window": True,
                 "flight": "sig2scn1-standard-remade.flight.json",
                 "scene": "census-scene-sig2-cockpit.json", "end": 70},
}
# **The standard run under ruleset 146** (2026-12-22): the same script on three
# maps, recorded on the PC with the shipped world packages, so its replay
# collides with and draws the terrain a player gets now. The two window cases
# above pin the ground of November and early December. Every platform computes
# the same flight (ADR 0317), so one recording serves them all.
#
# **A remade sheet is drawn only where the flight collides with it**, so a
# recording made without the packages draws the original's terrain and says
# nothing: check `remade_sheets` in its header. bet1 has none to draw.
for _map, _kind in (("bet1", "standard"), ("sig2", "standard-remade"), ("lut4", "standard-remade")):
    _scene = f"census-scene-{_map}-r146.json"
    CASES[f"{_map}-r146-win"] = {"args": f"--scene {FILES}/{_scene}", "window": True, "scene": _scene, "end": 70,
                                 "flight": f"{_map}scn1-{_kind}-r146.flight.json"}
NAMED = {
    "low": {"MERCS_QUALITY": "low"}, "medium": {"MERCS_QUALITY": "medium"},
    "high": {"MERCS_QUALITY": "high"}, "max": {"MERCS_QUALITY": "max"},
    "s50": {"MERCS_QUALITY": "high", "MERCS_RENDER_SCALE": "50"},
    "s67": {"MERCS_QUALITY": "high", "MERCS_RENDER_SCALE": "67"},
    "s80": {"MERCS_QUALITY": "high", "MERCS_RENDER_SCALE": "80"},
    "r1080": {"MERCS_QUALITY": "high", "MERCS_RESOLUTION": "1920x1080"},
    "none": {},
}
# **The world's pass split by difference**: Mali times a render pass whole
# (its marks inside a pass all resolve to the pass's edges), so the world's
# parts are read as High less High with one part off, as the GTX 960's
# census read its levers (*What moves them*).
for _label, _lever in [("xground", "MERCS_RELIEF_GROUND=off"), ("xdressing", "MERCS_DRESSING=off"),
                       ("xshadows", "MERCS_SHADOWS=off"), ("xlights", "MERCS_LIGHTS=off"),
                       ("xvariety", "MERCS_TERRAIN_VARIETY=off")]:
    _k, _v = _lever.split("=")
    NAMED[_label] = {"MERCS_QUALITY": "high", _k: _v}

# The sampler, one `adb shell` loop: waits up to 40 s for the client's
# process, samples every 2 s while it lives (and once after), ends by itself
# after LIMIT seconds whatever happens.
SAMPLER = r"""
P=%(pkg)s; end=$(( $(date +%%s) + %(limit)d )); seen=0; wait=$(( $(date +%%s) + 40 ))
while [ $(date +%%s) -lt $end ]; do
  pid=$(pidof $P)
  if [ -n "$pid" ]; then seen=1; elif [ $seen = 0 ] && [ $(date +%%s) -gt $wait ]; then echo "end no process"; break; fi
  d=$(dumpsys thermalservice)
  echo "t $(date +%%s%%N) pid ${pid:-none}"
  echo "$d" | sed -n '/Current temperatures from HAL/,/Current cooling/p' | grep mName | sed 's/.*mValue=\([^,]*\), mType=[0-9]*, mName=\([A-Z_]*\).*/temp \2 \1/'
  echo "$d" | grep 'Thermal Status' | sed 's/Thermal Status: /status /'
  echo "current $(cmd battery get current_now)"
  echo "counter $(cmd battery get counter)"
  for th in /proc/${pid:-0}/task/*; do [ "$(cat $th/comm 2>/dev/null)" = android_main ] && s=$(cat $th/stat) && set -- ${s#*) } && shift 11 && u=$(($1+$2)) && shift 25 && echo "main $1 $u"; done
  echo "freq $(cat /sys/devices/system/cpu/cpufreq/policy0/scaling_cur_freq) $(cat /sys/devices/system/cpu/cpufreq/policy4/scaling_cur_freq) $(cat /sys/devices/system/cpu/cpufreq/policy7/scaling_cur_freq)"
  if [ -z "$pid" ] && [ $seen = 1 ]; then echo "end process gone"; break; fi
  sleep 2
done
"""


def adb(*args, check=False, capture=True, timeout=120):
    r = subprocess.run(["adb", "-s", SERIAL, *args], capture_output=capture, text=True,
                       encoding="utf-8", errors="replace", timeout=timeout)
    if check and r.returncode != 0:
        raise RuntimeError(f"adb {' '.join(args)}: exit {r.returncode}: {r.stderr.strip()}")
    return r.stdout if capture else ""


def shell(cmd, **kw):
    return adb("shell", cmd, **kw)


def now():
    return datetime.now().strftime("%H:%M:%S")


def temps():
    """The thermal HAL's current temperatures and the thermal status, now."""
    text = shell("dumpsys thermalservice")
    block = text.split("Current temperatures from HAL:", 1)[-1].split("Current cooling", 1)[0]
    out = {m[2]: float(m[1]) for m in re.finditer(r"mValue=([-\d.]+), mType=\d+, mName=(\w+)", block)}
    if m := re.search(r"Thermal Status: (\d+)", text):
        out["status"] = int(m[1])
    return out


def keyguard():
    return "isKeyguardShowing=true" in shell("dumpsys window | grep isKeyguardShowing")


def poke():
    """The user's activity renewed (the screen's timeout counted again) with
    a key nothing on the launcher reads. **Never near a launch**: a key
    waiting while the client's window comes up, which the self-test never
    reads, raises Android's "isn't responding" (`am_anr`, "Input dispatching
    timed out", 2026-11-27): [`rest`] keeps the last one `QUIET` s back."""
    shell("input keyevent KEYCODE_SHIFT_LEFT")


QUIET = 12.0


def rest(args, log):
    """Idle until the phone is back under the cooling targets (at least
    `--rest` s, at most `--rest-limit` s). Returns the seconds and the
    temperatures it ended on."""
    start = time.time()
    last_poke = 0.0
    while True:
        if time.time() - last_poke > 60:
            poke()
            last_poke = time.time()
        t = temps()
        waited = time.time() - start
        cool = t.get("CPU", 99) <= args.cool_cpu and t.get("BATTERY", 99) <= args.cool_battery
        if (cool and waited >= args.rest) or waited >= args.rest_limit:
            log(f"   rest {waited:.0f} s: CPU {t.get('CPU', 0):.1f}, GPU {t.get('GPU', 0):.1f}, "
                f"skin {t.get('SKIN', 0):.1f}, battery {t.get('BATTERY', 0):.1f} C"
                + ("" if cool else " (not cool: the rest's limit)"))
            quiet = QUIET - (time.time() - last_poke)
            if quiet > 0:
                time.sleep(quiet)
            return waited, t
        time.sleep(5)


def battery():
    """The battery's level, percent (None where the phone does not say)."""
    m = re.search(r"^\s*level: (\d+)", shell("dumpsys battery"), re.M)
    return int(m[1]) if m else None


def plan_of(args):
    cases = [c for c in args.cases.split(",") if c]
    for c in cases:
        if c not in CASES:
            raise SystemExit(f"no case {c} (cases: {', '.join(CASES)})")
    variants = []
    for v in [v for v in args.variants.split("|" if "|" in args.variants or ":" in args.variants else ",") if v]:
        label, _, rest_ = v.partition(":")
        if rest_:
            # High unless the variant names a level: the named variants
            # are High, and a self-test without MERCS_QUALITY runs the
            # client's default, without the dressing (2026-11-29). The
            # window case reads the phone's saved settings (High there).
            levers = {"MERCS_QUALITY": "high"}
            levers.update(dict(p.split("=", 1) for p in rest_.split(";") if p))
        elif label in NAMED:
            levers = NAMED[label]
        else:
            raise SystemExit(f"no variant {label} (named: {', '.join(NAMED)}; or label:K=V;K=V)")
        # Uncapped unless the variant names a cap: Android's default cap is
        # 60 since 2026-11-29 for a run without a settings file (a
        # self-test), and the census measures at full clocks.
        levers = {"MERCS_FRAME_CAP": "off", **levers}
        variants.append((label, levers))
    plan = []
    for r in range(1, args.repeats + 1):
        cs, vs = list(cases), list(variants)
        if r % 2 == 0:
            cs.reverse()
            vs.reverse()
        plan += [(c, v, r) for c in cs for v in vs]
    return plan


def environment(case, levers, seconds):
    env = {"MERCS_ARGS": CASES[case]["args"], "MERCS_RESOLUTION": SCREEN}
    if CASES[case].get("window"):
        env["MERCS_GPU_TIMERS"] = "parts"
        env["MERCS_LIT_SPLIT"] = "1000"
    else:
        env.update(SELFTEST)
        env["MERCS_SELFTEST_SECONDS"] = str(seconds)
    env.update(CASES[case].get("levers", {}))
    env.update(levers)
    if CASES[case].get("window"):
        env["MERCS_FRAME_LOG"] = f"{OUT}/frames.csv"
    else:
        env["MERCS_SELFTEST_PROFILE_CSV"] = f"{OUT}/profile.csv"
    env["MERCS_LOG"] = f"{OUT}/client.log"
    env["MERCS_RENDER_OUT"] = OUT
    return env


PREFIX = re.compile(r"^\d\d-\d\d [\d:.]+ [VDIWEF]/mercs-client\(\s*\d+\): ?")


FLIGHT = HERE.parent / "census960" / "flights" / "bet1scn1-relief.flight.json"


def push_scene(d, case="city-win"):
    """The window case's flight and scene, straight into the files folder
    (a folder adb makes there belongs to the shell, and the app cannot read
    it): the flight once, the scene each run. A case may name its own flight
    (in `census960/flights`), scene file and end; else bet1's, 60 s."""
    spec = CASES[case]
    flight = FLIGHT.parent / spec["flight"] if "flight" in spec else FLIGHT
    if flight.name not in shell(f"ls {FILES}").split():
        adb("push", str(flight), f"{FILES}/{flight.name}", check=True)
    scene = {"flight": f"{FILES}/{flight.name}", "start": 0, "end": spec.get("end", 60), "hud": True,
             "close": True, "shots": [{"at": 0, "camera": "cockpit"}]}
    (d / "scene.json").write_text(json.dumps(scene), encoding="utf-8")
    adb("push", str(d / "scene.json"), f"{FILES}/{spec.get('scene', 'census-scene-bet1-cockpit.json')}",
        check=True)


def one_run(args, case, label, levers, repeat, n, total, results, log):
    d = results / f"{n:02d}-{case}-{label}-r{repeat}"
    d.mkdir(parents=True)
    log(f"== {n} of {total}: {case} [{label}] repeat {repeat} -> {d.name}")
    if keyguard():
        raise RuntimeError("the phone is locked (keyguard showing): the census stops; unlock it and run again")
    # Below about 20 % the phone throttles and its runs are worth nothing
    # (2026-11-30); a run draws more than this PC's port gives.
    level = battery()
    if level is not None and level < args.battery:
        raise RuntimeError(f"the battery is at {level} % (under --battery {args.battery}): charge it and run again")
    waited, before = rest(args, log)
    env = environment(case, levers, args.seconds)
    (d / "env.txt").write_text("".join(f"{k}={v}\n" for k, v in env.items()), encoding="utf-8")
    shell(f"am force-stop {PKG}; rm -rf {OUT}")
    adb("push", str(d / "env.txt"), f"{FILES}/env.txt", check=True)
    if CASES[case].get("window"):
        push_scene(d, case)
    adb("logcat", "-c")
    with open(d / "logcat-live.txt", "w", encoding="utf-8") as lf, open(d / "thermal.txt", "w", encoding="utf-8") as tf:
        logcat = subprocess.Popen(["adb", "-s", SERIAL, "logcat", "-v", "time", "-s",
                                   "mercs-client:I", "AndroidRuntime:E", "DEBUG:E", "libc:F"],
                                  stdout=lf, stderr=subprocess.STDOUT)
        sampler = subprocess.Popen(["adb", "-s", SERIAL, "shell",
                                    SAMPLER % {"pkg": PKG, "limit": args.limit + 30}],
                                   stdout=tf, stderr=subprocess.STDOUT)
        started = time.time()
        shell(f"am start -n {PKG}/android.app.NativeActivity")
        first, ended = None, "limit"
        while time.time() - started < args.limit:
            time.sleep(2)
            pid = shell(f"pidof {PKG}").strip()
            if pid and first is None:
                first = pid
            elif pid and pid != first:
                # Android brought the activity back in a new process: the
                # run is over, and the new one must not run it again.
                ended = "relaunched"
                break
            elif not pid and first:
                ended = "exited"
                break
            elif not pid and time.time() - started > 40:
                ended = "never started"
                break
        if ended in ("limit", "relaunched"):
            shell(f"am force-stop {PKG}")
        took = time.time() - started
        try:
            sampler.wait(timeout=30)
        except subprocess.TimeoutExpired:
            sampler.kill()
        time.sleep(1)
        logcat.terminate()
        logcat.wait(timeout=10)
    lines = (d / "logcat-live.txt").read_text(encoding="utf-8", errors="replace").splitlines()
    client = [PREFIX.sub("", l) for l in lines if "/mercs-client(" in l]
    (d / "stdout.log").write_text("\n".join(client) + "\n", encoding="utf-8")
    for name in ("profile.csv", "client.log", "frames.csv"):
        adb("pull", f"{OUT}/{name}", str(d / name))
    # The cockpit's still, a half-size copy kept to see what the run drew
    # (every still with --keep-stills: 24 of 14 MB at the screen's size).
    names = [n for n in shell(f"ls {OUT}").split() if n.endswith(".png")]
    if names:
        stills = d / "stills"
        stills.mkdir()
        for name in names if args.keep_stills else [n for n in names if n == "client-Cockpit-hardware.png"]:
            adb("pull", f"{OUT}/{name}", str(stills / name))
        if not args.keep_stills:
            half(stills / "client-Cockpit-hardware.png")
    shell(f"rm -rf {OUT}")
    ok = any(l.startswith("selftest: ok") or (l.startswith("debris cost: ") and " frames; compose" in l) for l in client)
    if CASES[case].get("window"):
        frames = d / "frames.csv"
        ok = ended == "exited" and frames.exists() and frames.stat().st_size > 1000
    rows = sum(1 for l in client if 'gpu row "' in l)
    info = {"case": case, "variant": label, "repeat": repeat, "levers": levers, "ended": ended,
            "seconds": round(took, 1), "rest_seconds": round(waited, 1), "before": before,
            "selftest_ok": ok, "gpu_rows": rows}
    (d / "run.json").write_text(json.dumps(info, indent=1), encoding="utf-8")
    t = thermal(d)
    log(f"   {ended} after {took:.0f} s, {'ok' if ok else 'NOT OK'}, {rows} GPU rows; over the "
        + (f"{t['window']} ({t['samples']} samples): CPU {t['CPU_start']:.1f} to {t['CPU_end']:.1f} (mean "
           f"{t['CPU_mean']:.1f}, peak {t['CPU_peak']:.1f}; the load's peak {t.get('CPU_run_peak', 0):.1f}), "
           f"GPU mean {t['GPU_mean']:.1f}, skin peak {t['SKIN_peak']:.1f}, battery {t['BATTERY_start']:.1f} to "
           f"{t['BATTERY_end']:.1f} C, status {t['status_max']}, current {t['current_mean']:.0f} mA"
           if t else "no thermal samples"))
    if t.get("freq_mean"):
        log("   clocks (MHz, cores 0-3 / 4-6 / 7) " + " / ".join(f"{f:.0f}" for f in t["freq_mean"])
            + (f"; the main thread busy {t['main_busy']:.0%}, on 0-3 {t['main_c0_3']:.0%}, 4-6 "
               f"{t['main_c4_6']:.0%}, 7 {t['main_c7']:.0%}" if "main_busy" in t else ""))
    if not ok:
        for l in [l for l in client if re.search(r"panick|error|FATAL|could not", l, re.I)][-6:]:
            log(f"     {l[:240]}")
    return ok


def half(path):
    """A still made half its size in place (PIL where it is installed)."""
    try:
        from PIL import Image
    except ImportError:
        return
    if path.exists():
        im = Image.open(path).convert("RGB")
        im.thumbnail((im.width // 2, im.height // 2))
        im.save(path)


STAMP = re.compile(r"^(\d\d)-(\d\d) (\d\d):(\d\d):(\d\d)\.(\d\d\d) ")


def frames_window(d):
    """When the self-test drew its timed frames, in the phone's seconds since
    the epoch: from its renderer's line at the load's end to the profile's
    `whole frames` line (logcat's local times, read on this PC, which keeps
    the phone's time zone)."""
    path = d / "logcat-live.txt"
    if not path.exists():
        return None
    start = end = None
    year = datetime.now().year
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        m = STAMP.match(line)
        if not m:
            continue
        mo, dd, hh, mi, ss, ms = (int(x) for x in m.groups())
        t = datetime(year, mo, dd, hh, mi, ss, ms * 1000).timestamp()
        if start is None and ("selftest: hardware frames through" in line or ("debris cost: " in line and "Mechs killed" in line)):
            start = t
        # A window's flight: its five-second frame lines, the first of them
        # five seconds after the frames began.
        if " frame: " in line and " a second over the last " in line:
            start = t - 5 if start is None else start
            end = t
            continue
        if start is not None and end is None and (
                "profile: whole frames" in line or ("debris cost: " in line and " frames; compose" in line)):
            end = t
    return (start, end) if start and end and end > start else None


def thermal(d):
    """The sampler's lines over the timed frames (the whole run where the log
    does not say when they were): each temperature's start, mean, peak and
    end, the thermal status's highest, the battery current's mean (mA; with
    USB power, positive is drawn from the battery beyond what the cable
    gives, negative is charging), the CPU clusters' mean clocks (MHz)."""
    path = d / "thermal.txt"
    if not path.exists():
        return {}
    window = frames_window(d)
    samples, cur = [], None
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        w = line.split()
        if not w:
            continue
        if w[0] == "t" and len(w) >= 4:
            cur = {"t": int(w[1]) / 1e9, "running": w[3] != "none"}
            samples.append(cur)
        elif cur is None:
            continue
        elif w[0] == "temp" and len(w) == 3:
            cur[w[1]] = float(w[2])
        elif w[0] == "status" and len(w) == 2:
            cur["status"] = int(w[1])
        elif w[0] in ("current", "counter") and len(w) == 2 and re.fullmatch(r"-?\d+", w[1]):
            cur[w[0]] = int(w[1])
        elif w[0] == "main" and len(w) == 3 and w[1].isdigit() and w[2].isdigit():
            cur["main"] = (int(w[1]), int(w[2]))
        elif w[0] == "freq" and len(w) == 4 and all(x.isdigit() for x in w[1:]):
            cur["freq"] = [int(x) / 1000 for x in w[1:]]
    if window:
        run = [s for s in samples if window[0] <= s["t"] <= window[1]]
    else:
        run = [s for s in samples if s.get("running")] or samples
    if not run:
        return {}
    out = {"samples": len(run), "status_max": max(s.get("status", 0) for s in run),
           "window": "frames" if window else "run"}
    for k in ("CPU", "GPU", "SOC", "SKIN", "BATTERY"):
        v = [s[k] for s in run if k in s]
        if v:
            out[f"{k}_start"], out[f"{k}_peak"], out[f"{k}_end"] = v[0], max(v), v[-1]
            out[f"{k}_mean"] = st.mean(v)
    whole = [s.get("CPU", 0) for s in samples if s.get("running")]
    if whole:
        out["CPU_run_peak"] = max(whole)
    cur_ = [s["current"] for s in run if "current" in s]
    out["current_mean"] = st.mean(cur_) if cur_ else 0.0
    cnt = [s["counter"] for s in run if "counter" in s]
    if len(cnt) > 1:
        out["counter_drop_mah"] = (cnt[0] - cnt[-1]) / 1000
    mains = [s for s in run if "main" in s]
    if len(mains) > 1:
        cores = [s["main"][0] for s in mains]
        out["main_c0_3"] = sum(c < 4 for c in cores) / len(cores)
        out["main_c4_6"] = sum(4 <= c < 7 for c in cores) / len(cores)
        out["main_c7"] = sum(c == 7 for c in cores) / len(cores)
        out["main_busy"] = (mains[-1]["main"][1] - mains[0]["main"][1]) / 100 / max(mains[-1]["t"] - mains[0]["t"], 1e-9)
    fr = [s["freq"] for s in run if "freq" in s]
    if fr:
        out["freq_mean"] = [st.mean(f[i] for f in fr) for i in range(3)]
    return out


def cmd_run(args):
    plan = plan_of(args)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    results = Path(args.out) / (stamp + (f"-{args.tag}" if args.tag else ""))
    results.mkdir(parents=True)
    console = open(results / "console.txt", "w", encoding="utf-8")

    def log(s):
        line = f"[{now()}] {s}"
        print(line, flush=True)
        console.write(line + "\n")
        console.flush()

    log(f"census on {SERIAL}: {len(plan)} runs, {args.seconds} s each, into {results}")
    for c, (label, _), r in plan:
        log(f"plan: {c} {label} repeat {r}")
    props = shell("getprop ro.product.model; getprop ro.build.version.release; dumpsys package "
                  f"{PKG} | grep -E 'versionName|lastUpdateTime' | head -2").split("\n")
    log("phone: " + "; ".join(p.strip() for p in props if p.strip()))
    failed = ran = 0
    try:
        for n, (case, (label, levers), r) in enumerate(plan, 1):
            ok = one_run(args, case, label, levers, r, n, len(plan), results, log)
            ran += 1
            if not ok:
                failed += 1
    finally:
        shell(f"am force-stop {PKG}")
        short = "" if ran == len(plan) else f" (STOPPED: {ran} of {len(plan)} planned)"
        log(f"done: {ran} runs, {failed} not ok{short}: {results}")
        console.close()
    return 0 if failed == 0 else 1


def gather(folders):
    groups = {}
    for top in folders:
        for d in sorted(Path(top).iterdir()):
            m = re.match(r"\d+-(?P<case>.+)-(?P<var>[^-]+)-r(?P<rep>\d+)$", d.name)
            if not (d.is_dir() and m):
                continue
            r = census960.run(d)
            t = thermal(d)
            info = json.loads((d / "run.json").read_text(encoding="utf-8")) if (d / "run.json").exists() else {}
            if r:
                r.update({f"t_{k}": v for k, v in t.items() if not isinstance(v, list)})
                r["rest"] = info.get("rest_seconds", 0.0)
            groups.setdefault((m["case"], m["var"]), []).append((d.name, r))
    return groups


PASSES = ["ground", "cockpit", "glass", "fans", "shadows", "props", "sky", "hud", "plumes", "mechs", "dash",
          "post", "water", "ck_shadow"]


def top_passes(r, n=6):
    known = {k: r[k] for k in r if k in PASSES or (k not in census960.SHOW and not k.startswith("t_")
             and isinstance(r[k], float) and k not in ("busy", "cpu", "rest", "between", "span", "sum",
                                                       "steps", "compose", "device_wait", "dev_record",
                                                       "whole_med", "whole_p95"))}
    return sorted(known.items(), key=lambda kv: -kv[1])[:n]


def cmd_sum(args):
    groups = gather(args.folders)
    show = ["busy", "cpu", "whole_med", "ground", "cockpit", "glass", "fans", "shadows", "props", "sky", "hud"]
    for (case, var), runs in groups.items():
        for name, r in runs:
            if not r:
                print(f"{name}: nothing")
                continue
            print(f"{name}: " + ", ".join(f"{k} {r[k]:.2f}" for k in show if k in r)
                  + f"; CPU {r.get('t_CPU_start', 0):.1f}->{r.get('t_CPU_peak', 0):.1f} C, battery "
                  f"{r.get('t_BATTERY_start', 0):.1f}->{r.get('t_BATTERY_peak', 0):.1f} C, status "
                  f"{r.get('t_status_max', 0)}, {r.get('t_current_mean', 0):.0f} mA, rest {r.get('rest', 0):.0f} s")
    print()
    print("mean of repeats (spread of busy):")
    for (case, var), runs in groups.items():
        rs = [r for _, r in runs if r and "busy" in r]
        if not rs:
            continue
        busy = [r["busy"] for r in rs]
        mean = {k: st.mean(r[k] for r in rs) for k in rs[0] if all(k in r for r in rs) and isinstance(rs[0][k], (int, float))}
        print(f"{case} [{var}] x{len(rs)} busy {min(busy):.2f}-{max(busy):.2f}: busy {mean['busy']:.2f}, cpu "
              f"{mean.get('cpu', 0):.2f}, whole {mean.get('whole_med', 0):.2f}; top "
              + ", ".join(f"{k} {v:.2f}" for k, v in top_passes(mean)))
    return 0


def cmd_table(args):
    groups = gather(args.folders)
    print("| Case | Variant | GPU busy | spread | CPU | whole | top passes | SoC mean, frames | SoC peak, load | skin / battery peak | status | current, mA |")
    print("| --- | --- | ---: | ---: | ---: | ---: | --- | ---: | ---: | --- | ---: | ---: |")
    for (case, var), runs in groups.items():
        rs = [r for _, r in runs if r and "busy" in r]
        if not rs:
            print(f"| {case} | {var} | (no rows) | | | | | | | | | |")
            continue
        mean = {k: st.mean(r[k] for r in rs) for k in rs[0] if all(k in r for r in rs) and isinstance(rs[0][k], (int, float))}
        busy = [r["busy"] for r in rs]
        peaks = " / ".join(f"{max(r.get(f't_{k}_peak', 0) for r in rs):.1f}" for k in ("SKIN", "BATTERY"))
        soc = f"{mean.get('t_CPU_mean', 0):.1f} | {max(r.get('t_CPU_run_peak', 0) for r in rs):.1f}"
        print(f"| {case} | {var} | **{mean['busy']:.1f}** | {max(busy) - min(busy):.2f} | {mean.get('cpu', 0):.1f} | "
              f"{mean.get('whole_med', 0):.1f} | " + ", ".join(f"{k} {v:.2f}" for k, v in top_passes(mean))
              + f" | {soc} | {peaks} | {max(r.get('t_status_max', 0) for r in rs)} | {mean.get('t_current_mean', 0):.0f} |")
    return 0


FLIGHT_SKIP = 0.2


def flight_window(frames):
    """census960.window over the flight from its own first frame (+
    `FLIGHT_SKIP` s): the frame log's `seconds` count from the process's
    start, and census960's fixed 8 s cut a different stretch of the flight
    from a run whose load is shorter (the pipeline cache's: its flight
    starts 6.5 s sooner, 2026-11-28). With the loads of before (first frame
    at 7.6 to 7.9 s) this is the 8 s cut, to a frame or two."""
    with frames.open(encoding="utf-8", errors="replace") as fh:
        first = next(csv.DictReader(fh), None)
    skip = float(first["seconds"]) + FLIGHT_SKIP if first else 8.0
    return census960.window(frames, skip=skip)


def cmd_wtable(args):
    """The window cases' means as Markdown: frames a second, the interval's
    median and 95th, GPU busy, the CPU's work (compose less the wait for the
    window's image), the SoC's mean and peak over the frames, the thermal
    status, the current, the main thread's share on the prime core, the
    clusters' clocks."""
    groups = {}
    for top in args.folders:
        for d in sorted(Path(top).iterdir()):
            m = re.match(r"\d+-(?P<case>.+)-(?P<var>[^-]+)-r(?P<rep>\d+)$", d.name)
            if not (d.is_dir() and m and (d / "frames.csv").exists()):
                continue
            groups.setdefault((m["case"], m["var"]), []).append((flight_window(d / "frames.csv"), thermal(d)))
    print("| Case | Variant | fps | interval median / p95, ms | GPU busy | CPU work | SoC mean / peak, C "
          "| status | current, mA | main thread on core 7 | clocks 0-3 / 4-6 / 7, MHz |")
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for (case, var), rs in groups.items():
        rs = [(r, t) for r, t in rs if r.get("fps") and t]
        if not rs:
            continue
        mean = lambda f: st.mean(f(r, t) for r, t in rs)  # noqa: E731
        clocks = " / ".join(f"{st.mean(t['freq_mean'][i] for _, t in rs):.0f}" for i in range(3))
        print(f"| {case} | {var} | {mean(lambda r, t: r['fps']):.1f} | {mean(lambda r, t: r['interval_med']):.1f} / "
              f"{mean(lambda r, t: r['interval_p95']):.1f} | {mean(lambda r, t: r.get('busy', 0)):.2f} | "
              f"{mean(lambda r, t: r['work']):.2f} | {mean(lambda r, t: t['CPU_mean']):.1f} / "
              f"{max(t['CPU_peak'] for _, t in rs):.1f} | {max(t['status_max'] for _, t in rs)} | "
              f"{mean(lambda r, t: t['current_mean']):.0f} | {mean(lambda r, t: t.get('main_c7', 0)):.0%} | {clocks} |")
    return 0


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    for name in ("plan", "run"):
        q = sub.add_parser(name)
        q.add_argument("--cases", default="city")
        q.add_argument("--variants", default="high")
        q.add_argument("--repeats", type=int, default=2)
        q.add_argument("--seconds", type=int, default=20)
        q.add_argument("--limit", type=int, default=400, help="seconds a run may take before it is stopped")
        q.add_argument("--cool-cpu", type=float, default=40.0)
        q.add_argument("--cool-battery", type=float, default=32.0)
        q.add_argument("--rest", type=float, default=20.0, help="seconds of rest at least before each run")
        q.add_argument("--rest-limit", type=float, default=600.0)
        q.add_argument("--battery", type=int, default=30, help="percent below which no run starts")
        q.add_argument("--keep-stills", action="store_true")
        q.add_argument("--tag", default="")
        q.add_argument("--out", default=os.environ.get("MERCS_CENSUS_OUT", "census-phone-out"))
    for name in ("sum", "table", "wtable"):
        q = sub.add_parser(name)
        q.add_argument("folders", nargs="+")
    args = p.parse_args()
    if args.cmd == "plan":
        for c, (label, levers), r in plan_of(args):
            print(f"{c} [{label}] repeat {r}: {CASES[c]['args']} {levers}")
        return 0
    return {"run": cmd_run, "sum": cmd_sum, "table": cmd_table, "wtable": cmd_wtable}[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())

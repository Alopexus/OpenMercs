"""Which core the main thread flies on, over many short flights.

    python -I core_trials.py --tag cores1 --rounds 8 --variants "today:|core7:MERCS_ANDROID_CORES=7"

Android sometimes keeps the client's main thread off the fastest core for a
whole flight (three of eighteen on 2026-12-23: the CPU's work 14 to 17 ms a
frame where it is 9 to 11, 5 to 15 % fewer frames). It is settled as the load
ends, so a flight of twelve seconds shows it: each round flies every variant
once, in turn, the next round in reverse. A flight is a line: the share of its
samples on each cluster, the CPU's work and the frames a second, both from its
third second on. `slow` is a flight with under a third of them on the fastest
core. The developer app and its data as census_phone.py wants them.
"""
import argparse
import csv
import json
import re
import statistics as st
import subprocess
import time
from datetime import datetime
from pathlib import Path

import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import census_phone as c  # noqa: E402  (its functions; it runs nothing on import)

SECONDS = 12
# The main thread's core once a second, read by the shell itself: **a sampler
# that starts programs moves what it measures**. The first one ran `cat` and
# `cut` some thirty times a second, and all eight flights under it lost the
# fastest core, where one long flight in six does.
SAMPLER = r"""
P=%s; while [ -z "$(pidof $P)" ]; do sleep 0.5; done; p=$(pidof $P); t=
for i in $(seq 1 120); do
  [ -d /proc/$p ] || break
  if [ -z "$t" ]; then for x in /proc/$p/task/*; do read -r n < $x/comm; [ "$n" = android_main ] && t=${x##*/}; done; fi
  if [ -n "$t" ]; then read -r s < /proc/$p/task/$t/stat; read -r u r < /proc/uptime; set -- ${s#*) }; [ $# -gt 36 ] && shift 36 && echo "$u $1"
    while read -r k q v; do [ "$k $q" = "effective uclamp.max" ] && echo "max ${v##* }"; done < /proc/$p/task/$t/sched; fi
  sleep 1
done
"""


def flight(d, levers, scene_map, log):
    d.mkdir(parents=True)
    files = c.FILES
    name = f"{scene_map}scn1-{'standard' if scene_map == 'bet1' else 'standard-remade'}-r146.flight.json"
    if name not in c.shell(f"ls {files}").split():
        c.adb("push", str(c.FLIGHT.parent / name), f"{files}/{name}", check=True)
    (d / "scene.json").write_text(json.dumps({"flight": f"{files}/{name}", "start": 0, "end": SECONDS, "hud": True,
                                             "close": True, "shots": [{"at": 0, "camera": "cockpit"}]}))
    c.adb("push", str(d / "scene.json"), f"{files}/core-trial.json", check=True)
    env = {"MERCS_ARGS": f"--scene {files}/core-trial.json", "MERCS_RESOLUTION": c.SCREEN, "MERCS_QUALITY": "high",
           "MERCS_FRAME_CAP": "off", "MERCS_TEXTURES_WAIT": "1", "MERCS_DRESSING_WAIT": "1",
           "MERCS_FRAME_LOG": f"{c.OUT}/frames.csv", "MERCS_LOG": f"{c.OUT}/client.log", "MERCS_RENDER_OUT": c.OUT, **levers}
    (d / "env.txt").write_text("".join(f"{k}={v}\n" for k, v in env.items()))
    c.shell(f"am force-stop {c.PKG}; rm -rf {c.OUT}")
    c.adb("push", str(d / "env.txt"), f"{files}/env.txt", check=True)
    c.adb("logcat", "-c")
    with open(d / "cores.txt", "w") as out:
        sampler = subprocess.Popen(["adb", "-s", c.SERIAL, "shell", SAMPLER % c.PKG], stdout=out)
        c.shell(f"am start -n {c.PKG}/android.app.NativeActivity")
        began, seen = time.time(), False
        while time.time() - began < 120:
            time.sleep(1)
            alive = bool(c.shell(f"pidof {c.PKG}").strip())
            if seen and not alive:
                break
            seen = seen or alive
        c.shell(f"am force-stop {c.PKG}")
        try:
            sampler.wait(timeout=10)
        except subprocess.TimeoutExpired:
            sampler.kill()
    c.adb("pull", f"{c.OUT}/frames.csv", str(d / "frames.csv"))
    (d / "client.log").write_text(c.adb("logcat", "-d", "-v", "raw", "-s", "mercs-client:I"), encoding="utf-8")
    c.shell(f"rm -rf {c.OUT}")
    if not (d / "frames.csv").exists():
        log(f"{d.name}: no frame log")
        return None
    rows = list(csv.DictReader(open(d / "frames.csv")))
    first = float(rows[0]["seconds"])
    rows = [r for r in rows if float(r["seconds"]) - first > 2]
    cores = [int(m[1]) for m in re.finditer(r"^[\d.]+ (\d+)$", (d / "cores.txt").read_text(), re.M)]
    # The flight's own samples: its last seconds, less the first two.
    flown = cores[-(SECONDS - 2):]
    # What the system lets the scheduler believe the thread needs, of 1024:
    # MediaTek's frame governor held it at 493 where the fastest core was lost.
    clamp = [int(m[1]) for m in re.finditer(r"^max (\d+)$", (d / "cores.txt").read_text(), re.M)][-(SECONDS - 2):]
    share = lambda low, high: sum(low <= x <= high for x in flown) / max(1, len(flown))
    work = st.median(float(r["compose_ms"]) - float(r["acquire_ms"] or 0) for r in rows)
    fps = 1000 / st.mean(float(r["interval_ms"]) for r in rows)
    late = sum(float(r["interval_ms"]) > 20 for r in rows) / len(rows)
    log(f"{d.name:22} cores 0-3 {share(0, 3):4.0%}, 4-6 {share(4, 6):4.0%}, 7 {share(7, 7):4.0%}; work {work:5.1f} ms, "
        f"{fps:5.1f} fps, {late:4.0%} over 20 ms; ceiling {st.median(clamp) if clamp else 0:4.0f}{'  slow' if share(7, 7) < 1 / 3 else ''}")
    return share(7, 7), work, fps, late, st.median(clamp) if clamp else 0


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--variants", default="today:")
    p.add_argument("--rounds", type=int, default=6)
    p.add_argument("--map", default="sig2")
    p.add_argument("--tag", default="cores")
    p.add_argument("--rest", type=float, default=8.0)
    p.add_argument("--cool", action="store_true", help="cool as census_phone.py does before each flight")
    p.add_argument("--out", default=None)
    a = p.parse_args()
    out = Path(a.out or c.os.environ.get("MERCS_CENSUS_OUT", "census-phone-out"))
    top = out / f"{datetime.now():%Y%m%d-%H%M%S}-{a.tag}"
    top.mkdir(parents=True)
    console = open(top / "console.txt", "w")

    def log(s):
        print(s, flush=True)
        console.write(s + "\n")
        console.flush()

    variants = []
    for v in a.variants.split("|"):
        label, _, rest = v.partition(":")
        variants.append((label, dict(x.split("=", 1) for x in rest.split(";") if x)))
    results = {label: [] for label, _ in variants}
    for r in range(a.rounds):
        for label, levers in variants if r % 2 == 0 else variants[::-1]:
            if c.keyguard():
                raise SystemExit("the phone is locked: unlock it and run again")
            if a.cool:
                c.rest(argparse.Namespace(cool_cpu=40.0, cool_battery=32.0, rest=a.rest, rest_limit=600.0), log)
            else:
                c.poke()
                time.sleep(max(a.rest, c.QUIET))
            before = c.temps()
            log(f"   starts at CPU {before.get('CPU', 0):.1f}, skin {before.get('SKIN', 0):.1f}, battery "
                f"{before.get('BATTERY', 0):.1f} C, status {before.get('status', 0)}")
            got = flight(top / f"{r + 1:02d}-{label}", levers, a.map, log)
            if got:
                results[label].append(got)
    for label, got in results.items():
        if got:
            log(f"{label}: {len(got)} flights, {sum(g[0] < 1 / 3 for g in got)} slow; median share on 7 "
                f"{st.median(g[0] for g in got):.0%}, work {st.median(g[1] for g in got):.1f} ms, "
                f"{st.median(g[2] for g in got):.1f} fps (least {min(g[2] for g in got):.1f}), "
                f"{st.median(g[3] for g in got):.0%} over 20 ms, ceiling {st.median(g[4] for g in got):.0f}")


if __name__ == "__main__":
    main()

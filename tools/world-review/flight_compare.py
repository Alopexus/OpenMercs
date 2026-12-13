"""Compare owner flights' traces on the yardsticks of perf/owner-flight-2026-10-11.md."""
import csv
import sys
from collections import Counter


def f(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return None


def pct(xs, p):
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return None
    k = min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))
    return xs[k]


def run(path):
    rows = []
    with open(path, newline="") as fh:
        for r in csv.DictReader(fh):
            rows.append(r)
    n = len(rows)
    period = Counter(r["period_ns"] for r in rows)
    hud = Counter(r.get("hud_distance_m") for r in rows)
    busy = [f(r["gpu_busy_ms"]) for r in rows]
    world = [f(r["gpu_world"]) for r in rows]
    parts = [f(r["cpu_particles_ms"]) for r in rows]
    glows = [f(r["cpu_glows_ms"]) for r in rows]
    exceeded = 0
    stalls = []  # (frame, ms, steps, tick)
    skipped = 0
    for r in rows:
        pr = f(r["period_ns"])
        we, hb = f(r["wait_end_ns"]), f(r["end_done_ns"])
        if pr and we and hb and hb - we > pr:
            exceeded += 1
        st = f(r["stepped_ns"])
        steps = int(r["steps"] or 0)
        if st and we and steps > 0:
            ms = (st - we) / 1e6
            if ms >= 5:
                stalls.append((int(r["frame"]), round(ms, 1), steps, r["tick"]))
        d = f(r["display_delta_ns"])
        if d and pr and d > 1.5 * pr:
            skipped += 1
    print(f"== {path}")
    print(f"frames {n}; period_ns {period.most_common(5)}; hud_distance_m {hud.most_common(5)}")
    print(f"gpu busy p50/p95/p99/max {pct(busy,50)} / {pct(busy,95)} / {pct(busy,99)} / {max(b for b in busy if b is not None)}")
    print(f"gpu busy > 9 ms: {sum(1 for b in busy if b and b > 9)}; > 11.1: {sum(1 for b in busy if b and b > 11.1)}")
    print(f"work exceeded period: {exceeded} ({100*exceeded/n:.2f}%); display advanced >1 period: {skipped} ({100*skipped/n:.2f}%)")
    wv = [w for w in world if w is not None]
    print(f"world row mean {sum(wv)/len(wv):.2f}")
    print(f"particles cpu p99/max {pct(parts,99)} / {max(p for p in parts if p is not None)}")
    print(f"glows cpu p99/max {pct(glows,99)} / {max(p for p in glows if p is not None)}")
    print(f"step stalls >=5 ms on stepping frames: {len(stalls)}")
    for s in sorted(stalls, key=lambda s: -s[1])[:15]:
        print("   frame %d  %.1f ms  steps %d  tick %s" % s)
    # where the busy > 9 ms frames fall
    over = [int(r["frame"]) for r, b in zip(rows, busy) if b and b > 9]
    if over:
        print(f"busy>9 frames span {over[0]}..{over[-1]}; first 30: {over[:30]}")


for p in sys.argv[1:]:
    run(p)

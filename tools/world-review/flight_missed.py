"""Attribute each missed frame of a flight trace: which phase took the time."""
import csv
import sys
from collections import Counter


def f(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return None


path = sys.argv[1]
skip = int(sys.argv[2]) if len(sys.argv) > 2 else 300
rows = list(csv.DictReader(open(path, newline="")))
t0 = f(rows[0]["wait_end_ns"])
causes = Counter()
by_10s = Counter()
missed_by_10s = Counter()
busy9_by_10s = Counter()
hud_busy = {}
examples = []
for r in rows:
    fr = int(r["frame"])
    we = f(r["wait_end_ns"])
    sec = int((we - t0) / 1e9) // 10 * 10
    by_10s[sec] += 1
    busy = f(r["gpu_busy_ms"]) or 0
    hd = r["hud_distance_m"]
    hud_busy.setdefault(hd, []).append(busy)
    if busy > 9 and fr > skip:
        busy9_by_10s[sec] += 1
    pr = f(r["period_ns"])
    d = f(r["display_delta_ns"])
    if fr <= skip or not d or d < 1.5 * 11111100:
        continue
    missed_by_10s[sec] += 1
    step = ((f(r["stepped_ns"]) or we) - we) / 1e6
    comp = ((f(r["composed_ns"]) or 0) - (f(r["compose_ns"]) or 0)) / 1e6
    handed = ((f(r["end_done_ns"]) or 0) - (f(r["end_start_ns"]) or 0)) / 1e6
    work = ((f(r["end_done_ns"]) or 0) - we) / 1e6
    phases = {k: f(r[k]) or 0 for k in r if k.startswith("cpu_") and k.endswith("_ms") and not k.startswith("cpu_pass")}
    top = max(phases, key=phases.get)
    if step >= 5:
        c = "step"
    elif busy > 9:
        c = "gpu>9"
    elif comp > 9:
        c = "compose:" + top
    elif work < 11.1:
        c = "work fit, still missed"
    else:
        c = "other"
    causes[c] += 1
    examples.append((sec, fr, round(work, 1), round(step, 1), round(comp, 1), round(busy, 1), round(handed, 1), top, round(phases[top], 1), c))

print("missed frames (display advanced >1.5 periods) after frame", skip, ":", sum(causes.values()))
print("causes:", causes.most_common())
print("by 10 s: sec frames missed gpu>9")
for s in sorted(by_10s):
    print(f"  {s:4d} {by_10s[s]:5d} {missed_by_10s[s]:4d} {busy9_by_10s[s]:4d}")
print("gpu busy mean by hud distance:", {k: round(sum(v) / len(v), 2) for k, v in hud_busy.items()})
print("sample (sec, frame, work, step, compose, gpu, handing_back, top phase, ms, cause):")
for e in sorted(examples, key=lambda e: -e[2])[:25]:
    print("  ", e)

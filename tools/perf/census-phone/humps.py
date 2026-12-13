"""A window block's variants in the smoke humps and the quiet seconds: the
owner's replayed flight is the same every run, so a second of it is the
same view in every run. A hump second is one where the `high` runs' mean
GPU busy is over 16 ms, a quiet one under 10.
    python -I humps.py <block folder> [control variant]"""
import csv
import glob
import os
import sys
from collections import defaultdict


def per_second(path):
    rows = list(csv.DictReader(open(path, encoding="utf-8")))[30:]
    f0 = float(rows[0]["seconds"])
    busy, frames = defaultdict(list), defaultdict(int)
    for r in rows:
        s = int(float(r["seconds"]) - f0)
        frames[s] += 1
        if r["gpu_busy_ms"]:
            busy[s].append(float(r["gpu_busy_ms"]))
    return {s: sum(v) / len(v) for s, v in busy.items()}, frames


top = sys.argv[1]
control = sys.argv[2] if len(sys.argv) > 2 else "high"
runs = defaultdict(list)
for d in sorted(glob.glob(os.path.join(top, "*-city-win-*-r*"))):
    var = d.rsplit("-city-win-", 1)[1].rsplit("-r", 1)[0]
    runs[var].append(per_second(os.path.join(d, "frames.csv")))
pooled = defaultdict(list)
for b, _ in runs[control]:
    for s, v in b.items():
        pooled[s].append(v)
ref = {s: sum(v) / len(v) for s, v in pooled.items()}
hump = sorted(s for s, v in ref.items() if v > 16)
quiet = sorted(s for s, v in ref.items() if v < 10)
print(f"hump seconds ({control} over 16 ms): {hump}")
print(f"{'variant':12s} {'hump busy':>10s} {'quiet busy':>11s} {'hump fps':>9s} {'runs':>5s}")
for var, rs in runs.items():
    hv, qv, fv = [], [], []
    for b, n in rs:
        hv += [b[s] for s in hump if s in b]
        qv += [b[s] for s in quiet if s in b]
        fv += [n[s] for s in hump if s in n]
    print(f"{var:12s} {sum(hv) / len(hv):10.2f} {sum(qv) / len(qv):11.2f} {sum(fv) / len(fv):9.1f} {len(rs):5d}")

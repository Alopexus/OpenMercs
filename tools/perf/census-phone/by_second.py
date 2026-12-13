"""A window run's frames by the second of the flight: frames, mean GPU busy,
the worst interval. Prints every second, a bar for GPU busy.
    python -I by_second.py <frames.csv> [<frames.csv> ...]"""
import csv
import sys
from collections import defaultdict

for path in sys.argv[1:]:
    rows = list(csv.DictReader(open(path, encoding="utf-8")))[30:]
    t0 = float(rows[0]["seconds"])
    secs = defaultdict(list)
    for r in rows:
        secs[int(float(r["seconds"]) - t0)].append(r)
    print(path)
    for s in sorted(secs):
        rs = secs[s]
        vals = [float(r["gpu_busy_ms"]) for r in rs if r["gpu_busy_ms"]]; busy = sum(vals) / max(len(vals), 1)
        worst = max(float(r["interval_ms"]) for r in rs)
        print(f"{s:3d} s  {len(rs):3d} frames  busy {busy:5.1f}  worst {worst:6.1f}  {'#' * int(busy)}")

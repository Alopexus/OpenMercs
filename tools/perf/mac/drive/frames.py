"""frames.py <frames.csv> [label]: a frame log's frames after its first 3 s (the flight's first frame on), by how many
60 Hz refreshes each took; the intervals' p50/p95/p99/worst; the CPU's
compose (p50/p95); and the seconds of the run whose frames missed a refresh
most, as "second:count". One line, for comparing runs."""
import csv, sys, statistics as st

P = 1000 / 60
rows = list(csv.DictReader(open(sys.argv[1])))
# The log's clock starts before the flight's first frame, by the load.
t0 = float(rows[0]['seconds'])
for r in rows:
    r['seconds'] = float(r['seconds']) - t0
rows = [r for r in rows if r['seconds'] > 3]
iv = [float(r['interval_ms']) for r in rows]
cm = sorted(float(r['compose_ms']) for r in rows)
n = len(iv)
refreshes = [max(1, round(v / P)) for v in iv]
held = sum(1 for k in refreshes if k == 1)
slow = n - held
by_second = {}
for r, k in zip(rows, refreshes):
    if k > 1:
        s = int(float(r['seconds']))
        by_second[s] = by_second.get(s, 0) + 1
worst_seconds = sorted(by_second.items(), key=lambda kv: -kv[1])[:6]
q = sorted(iv)
pc = lambda xs, p: xs[min(len(xs) - 1, int(p * len(xs)))]
buckets = {}
for k in refreshes:
    buckets[k] = buckets.get(k, 0) + 1
label = sys.argv[2] if len(sys.argv) > 2 else sys.argv[1]
print(f"{label}: {n} frames, {held} held ({100 * held / n:.1f}%), {slow} slow {dict(sorted(buckets.items()))}; "
      f"interval p50 {st.median(q):.1f} p95 {pc(q, .95):.1f} p99 {pc(q, .99):.1f} worst {q[-1]:.1f}; "
      f"compose p50 {st.median(cm):.1f} p95 {pc(cm, .95):.1f}; slowest seconds {' '.join(f'{s}:{c}' for s, c in sorted(worst_seconds))}")

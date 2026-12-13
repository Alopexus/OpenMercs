"""stepdist.py <frames.csv>: intervals' median, the vsync buckets, the image wait and steps a frame after 3 s."""
import csv, sys, statistics as st
rows = [r for r in csv.DictReader(open(sys.argv[1])) if float(r['seconds']) > 3]
iv = sorted(float(r['interval_ms']) for r in rows); a = sorted(float(r['acquire_ms']) for r in rows)
b = {}
for v in iv:
    k = max(1, round(v / 16.667)); b[k] = b.get(k, 0) + 1
off = sum(1 for v in iv if abs(v - 16.667 * max(1, round(v / 16.667))) > 2.5)
s = {}
for r in rows: s[r['steps']] = s.get(r['steps'], 0) + 1
print(f"{len(iv)} frames: interval median {st.median(iv):.1f}, {off} ({100*off/len(iv):.0f}%) more than 2.5 ms off a refresh; acquire median {st.median(a):.1f}; steps {dict(sorted(s.items(), key=lambda kv: int(kv[0])))}")

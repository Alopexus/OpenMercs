"""phases.py <run dir>...: each run's frame log split by the standard run's
stretches (quiet 3-30 s, weapons 30-60 s, after 60 s; from the first
frame logged, the flight's): the share of frames
held to one 60 Hz refresh, and the intervals' median and p95. With vsync off
the intervals are the frame's own time, so the medians compare levers."""
import csv, sys, statistics as st

P = 1000 / 60
STRETCHES = [('quiet', 3, 30), ('weapons', 30, 60), ('after', 60, 1e9)]
for d in sys.argv[1:]:
    rows = list(csv.DictReader(open(d.rstrip('/') + '/frames.csv')))
    # The log's clock starts before the flight's first frame, by the load.
    t0 = float(rows[0]['seconds'])
    for r in rows:
        r['seconds'] = float(r['seconds']) - t0
    out = []
    for name, a, b in STRETCHES:
        iv = sorted(float(r['interval_ms']) for r in rows if a < float(r['seconds']) <= b)
        if not iv:
            continue
        held = sum(1 for v in iv if round(v / P) <= 1)
        out.append(f"{name} {100 * held / len(iv):5.1f}% p50 {st.median(iv):5.1f} p95 {iv[int(.95 * len(iv))]:5.1f}")
    print(f"{d.rstrip('/').split('/')[-1]:28s} " + ' | '.join(out))

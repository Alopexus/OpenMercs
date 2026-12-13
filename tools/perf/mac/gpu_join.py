"""Join metal-gpu-intervals to encoder labels and sum GPU time per pass.

python3 -I gpu_join.py <gpu-intervals.xml> <encoders.xml> <seconds at the end to keep>
"""
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict


def rows_of(path):
    ids = {}
    cols = []
    for _, el in ET.iterparse(path, events=("end",)):
        if el.tag == "schema":
            cols = [c.findtext("mnemonic") for c in el.findall("col")]
        elif el.tag == "row":
            rec = {}
            for name, child in zip(cols, list(el)):
                ref = child.get("ref")
                if ref is not None:
                    fmt, raw = ids.get(ref, ("", ""))
                else:
                    fmt = child.get("fmt") or "".join(child.itertext())
                    raw = (child.text or "").strip()
                    if child.get("id") is not None:
                        ids[child.get("id")] = (fmt, raw)
                    for sub in child.iter():
                        if sub is not child and sub.get("id") is not None and sub.get("id") not in ids:
                            ids[sub.get("id")] = (sub.get("fmt") or "".join(sub.itertext()), (sub.text or "").strip())
                rec[name] = (fmt, raw)
            yield rec
            el.clear()


labels = {}
for r in rows_of(sys.argv[2]):
    if "mercs-client" not in r.get("process", ("", ""))[0]:
        continue
    labels[r["encoder-id"][0]] = (r["encoder-label"][0], r["cmdbuffer-label"][0])

keep_s = float(sys.argv[3])
gpu = [r for r in rows_of(sys.argv[1]) if "mercs-client" in r.get("process", ("", ""))[0]]
end = max(int(r["start"][1]) for r in gpu)
start = end - keep_s * 1e9
gpu = [r for r in gpu if int(r["start"][1]) >= start]
by = defaultdict(lambda: [0, 0])
chan = defaultdict(int)
for r in gpu:
    d = int(r["duration"][1])
    enc = labels.get(r["encoder-id"][0], ("?" + r["encoder-id"][0], ""))[0]
    by[(r["channel-name"][0], enc)][0] += d
    by[(r["channel-name"][0], enc)][1] += 1
    chan[r["channel-name"][0]] += d
print(f"last {keep_s:.0f} s: {len(gpu)} intervals")
for c, ns in sorted(chan.items(), key=lambda kv: -kv[1]):
    print(f"  {c:<9} {ns / 1e6 / keep_s:7.1f} ms per second")
print("by pass (ms per second of flight):")
for (c, enc), (ns, n) in sorted(by.items(), key=lambda kv: -kv[1][0])[:45]:
    print(f"  {ns / 1e6 / keep_s:7.2f}  {n:6d}x  {c:<9} {enc[:100]}")

"""Item 1's census: the R2 census's environment against the owner's flight's.

    python -I r2env.py <environment.txt of an R2 census run> <levers.tsv> <out env.json>

Says which levers only one of them sets and which values differ (paths
aside), and writes the R2's environment as JSON for the leave-one-out run.
"""
import json
import sys

text = open(sys.argv[1], encoding="utf-8-sig").read().replace("\r", "")
r2 = {}
for line in text.split("\n"):
    if "=" in line:
        k, v = line.split("=", 1)
        r2[k.strip()] = v.strip()
flight = {}
for line in open(sys.argv[2], encoding="utf-8"):
    name, enhanced, _classic = line.rstrip("\n").split("\t")
    if enhanced != "(unset)":
        flight[name] = enhanced


def path(v):
    return ":\\" in v or v.startswith("\\\\")


print(len(r2), "on the R2;", len(flight), "in the flight")
print("only on the R2:", sorted(k for k in r2 if k not in flight))
print("only in the flight:", sorted(k for k in flight if k not in r2))
print("differ:")
for k in sorted(r2):
    if k in flight and flight[k] != r2[k] and not path(r2[k]) and not path(flight[k]):
        print("   ", k, "flight", repr(flight[k]), "R2", repr(r2[k]))
json.dump(r2, open(sys.argv[3], "w", encoding="utf-8"), indent=1, sort_keys=True)
print("written", sys.argv[3])

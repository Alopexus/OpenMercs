"""Item 1's census, step one: the levers the owner's flights set.

    python -I levers.py <launch.json of an Enhanced flight> <launch.json of a Classic flight> <out.tsv>

Prints each MERCS_ name with its value under Enhanced and under Classic
(a tab-separated file), paths shortened to their kind.
"""
import json
import sys


def env(path):
    data = json.load(open(path, encoding="utf-8-sig"))
    e = data.get("environment") or data.get("Environment") or {}
    return {k: str(v) for k, v in e.items() if k.startswith("MERCS_")}


e, c = env(sys.argv[1]), env(sys.argv[2])
names = sorted(set(e) | set(c))
with open(sys.argv[3], "w", encoding="utf-8", newline="\n") as out:
    for n in names:
        out.write(f"{n}\t{e.get(n, '(unset)')}\t{c.get(n, '(unset)')}\n")
print(len(names), "levers;", len(e), "under Enhanced,", len(c), "under Classic;",
      sum(1 for n in names if e.get(n) != c.get(n)), "differ between them")

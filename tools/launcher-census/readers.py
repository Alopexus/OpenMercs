"""Item 1's census, step two: where the client reads each lever.

    python -I readers.py <levers.tsv> <repo root> <out.txt>

For each lever: the lines in crates/ (Rust sources, tests left out where
they can be told) that name it as a string, up to four, each with the
three lines after it, so the default can be read off.
"""
import os
import re
import sys

names = [line.split("\t")[0] for line in open(sys.argv[1], encoding="utf-8")]
root = sys.argv[2]
files = []
for base, _, fs in os.walk(os.path.join(root, "crates")):
    if os.sep + "tests" in base or os.sep + "target" in base:
        continue
    for f in fs:
        if f.endswith(".rs"):
            files.append(os.path.join(base, f))
texts = {}
for f in files:
    try:
        texts[f] = open(f, encoding="utf-8").read().split("\n")
    except OSError:
        pass

with open(sys.argv[3], "w", encoding="utf-8", newline="\n") as out:
    for n in names:
        quoted = '"' + n + '"'
        hits = []
        for f, lines in texts.items():
            for i, line in enumerate(lines):
                if quoted in line:
                    hits.append((f, i))
        # A constant holding the name counts as its reader's definition.
        hits.sort(key=lambda h: ("const" not in texts[h[0]][h[1]], "//" in texts[h[0]][h[1]].split(quoted)[0], h[0]))
        out.write(f"=== {n}: {len(hits)} places\n")
        for f, i in hits[:2]:
            rel = os.path.relpath(f, root).replace(os.sep, "/")
            lines = texts[f]
            # Any doc comment straight above a constant says what unset means.
            j = i
            doc = []
            while j > 0 and lines[j - 1].lstrip().startswith("///") and len(doc) < 6:
                j -= 1
                doc.insert(0, lines[j].strip())
            for d in doc:
                out.write(f"    {d[:200]}\n")
            out.write(f"  {rel}:{i + 1}\n")
            for k in range(i, min(i + 4, len(lines))):
                out.write(f"    {lines[k].strip()[:200]}\n")
print("written", sys.argv[3])

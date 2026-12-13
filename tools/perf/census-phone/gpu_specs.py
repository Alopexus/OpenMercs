"""The GPU counters a producer offers, from `perfetto --query-raw`'s bytes
(a TracingServiceState): a generic protobuf wire walk that prints each
GpuCounterSpec's id and name. A spec is a message holding field 1 (a
varint: the counter's id) and field 2 (a string: its name); the walk finds
every message of that shape that also has a field 3 string (its
description), so other messages are left out.
    python -I gpu_specs.py <query-raw.bin>"""
import sys


def varint(b, i):
    v = s = 0
    while True:
        c = b[i]
        i += 1
        v |= (c & 0x7F) << s
        s += 7
        if c < 0x80:
            return v, i


def fields(b):
    i, out = 0, []
    while i < len(b):
        key, i = varint(b, i)
        f, t = key >> 3, key & 7
        if t == 0:
            v, i = varint(b, i)
        elif t == 1:
            v, i = b[i:i + 8], i + 8
        elif t == 2:
            n, i = varint(b, i)
            v, i = b[i:i + n], i + n
        elif t == 5:
            v, i = b[i:i + 4], i + 4
        else:
            raise ValueError("wire type")
        out.append((f, t, v))
    return out


def walk(b, found):
    try:
        fs = fields(b)
    except (ValueError, IndexError):
        return
    d = {}
    for f, t, v in fs:
        d.setdefault(f, (t, v))
    if (1 in d and d[1][0] == 0 and 2 in d and d[2][0] == 2 and 3 in d and d[3][0] == 2):
        try:
            name = d[2][1].decode("utf-8")
            desc = d[3][1].decode("utf-8")
            if name.isprintable() and name:
                found.append((d[1][1], name, desc))
                return
        except UnicodeDecodeError:
            pass
    for f, t, v in fs:
        if t == 2 and len(v) > 2:
            walk(v, found)


data = open(sys.argv[1], "rb").read()
found = []
walk(data, found)
for cid, name, desc in found:
    print(f"{cid}\t{name}\t{desc[:90]}")
print(f"{len(found)} counters", file=sys.stderr)

"""How many pixels two PNG frames differ in, and by how much (no PIL needed).

python3 -I pngdiff.py <a.png> <b.png>
"""
import sys, zlib, struct
def load(path):
    data = open(path, 'rb').read()
    pos, chunks = 8, []
    while pos < len(data):
        n = struct.unpack('>I', data[pos:pos+4])[0]; t = data[pos+4:pos+8]; body = data[pos+8:pos+8+n]
        if t == b'IHDR': w, h, depth, ctype = struct.unpack('>IIBB', body[:10])
        if t == b'IDAT': chunks.append(body)
        pos += 12 + n
    raw = zlib.decompress(b''.join(chunks))
    bpp = {6: 4, 2: 3}[ctype]; stride = w * bpp
    out = bytearray(h * stride); prev = bytearray(stride); i = 0
    for y in range(h):
        f = raw[i]; i += 1; line = bytearray(raw[i:i+stride]); i += stride
        for x in range(stride):
            a = line[x-bpp] if x >= bpp else 0; b = prev[x]; c = prev[x-bpp] if x >= bpp else 0
            if f == 1: line[x] = (line[x] + a) & 255
            elif f == 2: line[x] = (line[x] + b) & 255
            elif f == 3: line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c; pa, pb, pc = abs(p-a), abs(p-b), abs(p-c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        out[y*stride:(y+1)*stride] = line; prev = line
    return w, h, bpp, out
wa, ha, ba, a = load(sys.argv[1]); wb, hb, bb, b = load(sys.argv[2])
diff = 0; worst = 0; hist = {}
for p in range(wa * ha):
    d = max(abs(a[p*ba+k] - b[p*bb+k]) for k in range(3))
    if d:
        diff += 1; worst = max(worst, d); hist[min(d, 16)] = hist.get(min(d, 16), 0) + 1
print(f"{sys.argv[2].split('/')[-1]}: {diff} of {wa*ha} pixels differ, worst {worst}, by size {dict(sorted(hist.items()))}")

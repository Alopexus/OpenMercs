"""sheet.py <dir of bmp> <first> <last> <out.bmp>: thumbnails in a 4-wide grid, labelled by order."""
import sys, struct, os, numpy as np
d, a, b, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
def load(p):
    data = open(p, 'rb').read()
    off, = struct.unpack_from('<I', data, 10); w, h = struct.unpack_from('<ii', data, 18); bpp, = struct.unpack_from('<H', data, 28)
    n = bpp // 8; stride = (w * n + 3) & ~3
    arr = np.frombuffer(data, np.uint8, stride * abs(h), off).reshape(abs(h), stride)[:, :w * n].reshape(abs(h), w, n)
    return (arr[::-1] if h > 0 else arr)[..., :3]
names = [f's{i:02d}.bmp' for i in range(a, b + 1)]
tiles = [load(os.path.join(d, n)) for n in names]
th, tw, _ = tiles[0].shape; cols = 4; rows = (len(tiles) + cols - 1) // cols
sheet = np.full((rows * (th + 6), cols * (tw + 6), 3), 255, np.uint8)
for k, t in enumerate(tiles):
    r, c = divmod(k, cols); sheet[r*(th+6):r*(th+6)+th, c*(tw+6):c*(tw+6)+tw] = t
H, W, _ = sheet.shape
rowsb = np.ascontiguousarray(sheet[::-1]).reshape(H, W * 3); pad = (4 - (W * 3) % 4) % 4
body = np.hstack([rowsb, np.zeros((H, pad), np.uint8)]).tobytes()
open(out, 'wb').write(b'BM' + struct.pack('<IHHI', 54 + len(body), 0, 0, 54) + struct.pack('<IiiHHIIiiII', 40, W, H, 1, 24, 0, len(body), 2835, 2835, 0, 0) + body)

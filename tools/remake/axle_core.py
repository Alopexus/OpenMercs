"""A core along a hip axle, through the thigh's hub to the arm's drum, added to an exported package.

For a Mech whose arms hang outside its legs on the hips' axle (the Nova; `gait` `hips_lock`): the thigh turns between the
axle's end and the arm's drum, and turned it opened a gap at each face ("connect the gap between the two ends of the
cylinders on either side of the leg", the owner, 2026-12-23). The core belongs to the hips' part, lies hidden in the hub
while the leg faces ahead, and wears the axle's own texels, so nothing is baked again. Run after EVERY export:

  python axle_core.py <package folder> --part NV1_HIPS --node 0,676.5,-46.4 --axis 666.9,-69.3 --from 286 --to 396 --radii 58,43 --waist 40 --wear 268,205
"""
import argparse, json, struct, sys
from pathlib import Path
import numpy as np
ap = argparse.ArgumentParser(); ap.add_argument("package"); ap.add_argument("--part", required=True)
three = lambda s: [float(v) for v in s.split(",")]
ap.add_argument("--node", type=three, required=True, help="the part's own origin in the model, x,y,z")
ap.add_argument("--axis", type=three, required=True, help="the axle's height and depth in the model, y,z")
ap.add_argument("--from", dest="start", type=float, required=True); ap.add_argument("--to", type=float, required=True)
ap.add_argument("--radii", type=three, required=True, help="at the axle's end and at the arm's")
ap.add_argument("--waist", type=float, required=True, help="its radius through the hub's middle: thin enough that the thigh, turned as far as it goes either way, does not show it through its own face")
ap.add_argument("--wear", type=three, required=True, help="the stretch of the axle whose texels it wears, from its end inward")
ap.add_argument("--sides", type=int, default=24); ap.add_argument("--rings", type=int, default=5)
a = ap.parse_args(); folder = Path(a.package); path = folder / "model.glb"; raw = path.read_bytes()
n = struct.unpack("<I", raw[12:16])[0]; j = json.loads(raw[20:20 + n]); blob = bytearray(raw[28 + n:])
if j["asset"].get("extras", {}).get("axle_core"): sys.exit("this package has its core already")
KIND = {5126: "<f4", 5125: "<u4", 5123: "<u2"}; WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}
def read(i):
    c = j["accessors"][i]; v = j["bufferViews"][c["bufferView"]]; w = WIDE[c["type"]]; assert "byteStride" not in v
    return np.frombuffer(bytes(blob), KIND[c["componentType"]], c["count"] * w, v.get("byteOffset", 0) + c.get("byteOffset", 0)).reshape(-1, w)
node = next(x for x in j["nodes"] if x["name"] == a.part); prim = j["meshes"][node["mesh"]]["primitives"][0]; at = prim["attributes"]
assert set(at) == {"POSITION", "NORMAL", "TEXCOORD_0"}, at
P, N, U, I = read(at["POSITION"]), read(at["NORMAL"]), read(at["TEXCOORD_0"]), read(prim["indices"]).reshape(-1, 3).astype(np.int64)
cy, cz = a.axis[0] - a.node[1], a.axis[1] - a.node[2]; T = P[I].astype(np.float64); TU = U[I].astype(np.float64)
def hit(x, ang):
    """The outermost axle surface at x, out from the axis at an angle: its triangle and the point's weights in it."""
    o = np.array([x, cy, cz]); d = np.array([0.0, np.sin(ang), np.cos(ang)]); e1, e2 = T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]
    h = np.cross(d, e2); det = (e1 * h).sum(1); ok = np.abs(det) > 1e-9; f = np.where(ok, 1 / np.where(ok, det, 1), 0); s = o - T[:, 0]
    u = f * (s * h).sum(1); q = np.cross(s, e1); v = f * (q @ d); t = f * (e2 * q).sum(1); good = ok & (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6) & (t > 0) & (t < a.radii[0] * 1.3)
    if not good.any(): return None
    return int(np.where(good, t, -1).argmax())
def texel(tri, x, ang, r):
    p = np.array([x, cy + r * np.sin(ang), cz + r * np.cos(ang)]); A, B, C = T[tri]; m = np.stack([B - A, C - A], 1); (u, v), *_ = np.linalg.lstsq(m, p - A, rcond=None)
    w = np.clip([1 - u - v, u, v], 0, 1); return (w / w.sum()) @ TU[tri]
vp, vn, vu, vi = [], [], [], []; missed = 0
for side in (1, -1):
    prof = []   # (x along the axle, radius): a taper with raised bands
    for k in range(a.rings):
        s0, s1 = k / a.rings, (k + 1) / a.rings; r = lambda s: a.waist + (a.radii[0 if s < 0.5 else 1] - a.waist) * abs(2 * s - 1) ** 6
        prof += [(s0, r(s0)), (s0 + (s1 - s0) * 0.62, r(s0 + (s1 - s0) * 0.62)), (s0 + (s1 - s0) * 0.68, r(s0 + (s1 - s0) * 0.68) * 0.93), (s1 - (s1 - s0) * 0.06, r(s1) * 0.93)]
    prof.append((1.0, a.radii[1]))
    for (s0, r0), (s1, r1) in zip(prof, prof[1:]):
        x0, x1 = (a.start + (a.to - a.start) * s for s in (s0, s1)); slope = np.array([-(r1 - r0), x1 - x0]); slope = slope / np.linalg.norm(slope)
        wx = lambda s: side * (a.wear[0] + (a.wear[1] - a.wear[0]) * s)
        for k in range(a.sides):
            g0, g1 = (2 * np.pi * (k + q) / a.sides for q in (0, 1)); mid = (g0 + g1) / 2; tri = hit(wx((s0 + s1) / 2), mid)
            if tri is None: missed += 1; tri = hit(wx(0.3), mid) or hit(wx(0.6), mid)
            base = len(vp)
            rr = np.linalg.norm(T[tri].mean(0)[1:] - [cy, cz])
            for (x, r, s) in ((x0, r0, s0), (x1, r1, s1)):
                for g in (g0, g1):
                    vp.append([side * x, cy + r * np.sin(g), cz + r * np.cos(g)]); vn.append([side * slope[0], slope[1] * np.sin(g), slope[1] * np.cos(g)]); vu.append(texel(tri, wx(s), g, rr))
            q = [base, base + 1, base + 3, base, base + 3, base + 2]
            A, B, C = (np.array(vp[i]) for i in q[:3]); vi += q if np.cross(B - A, C - A) @ np.array(vn[base]) > 0 else [q[0], q[2], q[1], q[3], q[5], q[4]]
old = len(P); P2 = np.concatenate([P, np.array(vp)]).astype("<f4"); N2 = np.concatenate([N, np.array(vn)]).astype("<f4"); U2 = np.concatenate([U, np.array(vu)]).astype("<f4")
I2 = np.concatenate([I.ravel(), np.array(vi) + old]); I2 = I2.astype("<u2" if len(P2) < 65535 else "<u4"); assert np.isfinite(U2).all() and U2[old:].min() >= 0 and U2[old:].max() <= 1
def store(i, data, target):
    while len(blob) % 4: blob.append(0)
    c = j["accessors"][i]; j["bufferViews"].append({"buffer": 0, "byteLength": data.nbytes, "byteOffset": len(blob), "target": target}); blob.extend(data.tobytes())
    c.update(bufferView=len(j["bufferViews"]) - 1, count=data.size // WIDE[c["type"]]); c.pop("byteOffset", None)
    c["componentType"] = {"<f4": 5126, "<u2": 5123, "<u4": 5125}[data.dtype.str]
    if "min" in c: c.update(min=[float(v) for v in data.min(0)], max=[float(v) for v in data.max(0)])
for key, data in (("POSITION", P2), ("NORMAL", N2), ("TEXCOORD_0", U2)): store(at[key], data, 34962)
store(prim["indices"], I2, 34963)
while len(blob) % 4: blob.append(0)
j["buffers"][0]["byteLength"] = len(blob); j["asset"].setdefault("extras", {})["axle_core"] = " ".join(sys.argv[2:])
text = json.dumps(j, separators=(",", ":")).encode(); text += b" " * (-len(text) % 4)
path.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob))
added = len(vi) // 3; mp = folder / "remake.json"; s = mp.read_bytes().decode(); m = json.loads(s); was, total = m["parts"][a.part]["triangles"], m["triangles"]
import re
s, k1 = re.subn(rf'("{a.part}":\s*\{{[^{{}}]*?"triangles":\s*){was}\b', rf"\g<1>{was + added}", s); s, k2 = re.subn(rf'(?m)^(\s*"triangles":\s*){total}\b', rf"\g<1>{total + added}", s)
m2 = json.loads(s); assert m2["parts"][a.part]["triangles"] == was + added and m2["triangles"] == total + added and (k1, k2) == (1, 1), (k1, k2)
mp.write_bytes(s.encode()); print(f"added {added} triangles to {a.part}: {was + added}, the package {total + added}; {missed} faces wore a neighbour's texels")

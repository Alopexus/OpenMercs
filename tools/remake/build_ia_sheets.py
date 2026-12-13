"""Stage portable IA profiles. Use --preview <seven-block export> for review only.

The pilot is the output of build_ia_mesas.py. Never ship the export.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import tempfile

import numpy as np

from terrain_synth import blocks, package


MESAS = {"TLBMESAA", "TMBMESAE", "TMBMESAF", "TMBMESAG"}
STRIPS = {"TL1LINEB", "TL1LINEC", "TL1STRPQ", "TL1STRPR", "TL1STRPS"}
PLATES = {"T_1ABTRA", "T_1ABTRB"}


def make_mesh(export, poly):
    """Synthesize two uplands or lay out a flat strip from its site dimensions."""
    source = export.triangles(poly)
    if poly in STRIPS:
        # Both long edges are parallel. Preserve the two widths, offsets and
        # the constant support height. Tile the new paving in 12 m courses.
        low, high = source[:, :, 2].min(), source[:, :, 2].max()
        height, = np.unique(source[:, :, 1])
        rows = []
        for z in (low, high):
            x = source[:, :, 0][source[:, :, 2] == z]
            rows.append([x.min(), x.max()])
        u, v = np.meshgrid(np.linspace(0, 1, 17), np.linspace(0, 1, 7))
        x0, x1 = [a + (b - a) * u for a, b in rows]
        x = x0 + v * (x1 - x0)
        y = np.full_like(x, height)
        z = low + v * (high - low)
        keep = np.ones_like(x, dtype=bool)
        repeat = 12
    else:
        # Sample the occupied ground on a fresh, regular lattice. The
        # border of every connected patch meets the floor, including the
        # source plates' open elevated edges. Round terraces and add scree.
        from scipy.ndimage import gaussian_filter

        lo, hi = source.min(axis=(0, 1)), source.max(axis=(0, 1))
        step = (hi[0] - lo[0]) / 96
        x, z = np.meshgrid(np.linspace(lo[0], hi[0], 97),
                           np.linspace(lo[2], hi[2], 1 + round((hi[2] - lo[2]) / step)))
        height = np.zeros_like(x)
        keep = np.zeros_like(x, dtype=bool)
        for a, b, c in source:
            (i, j, k), (l, m, n) = b - a, c - a
            determinant = i * n - k * l
            u = ((x - a[0]) * n - (z - a[2]) * l) / determinant
            v = ((z - a[2]) * i - (x - a[0]) * k) / determinant
            inside = (u >= -1e-8) & (v >= -1e-8) & (u + v <= 1.00000001)
            keep |= inside
            height[inside] = (a[1] + j * u + m * v)[inside]
        y = gaussian_filter(height, 1.35)
        y += 0.42 * np.sin(0.4 * y) + 0.23 * np.cos(0.31 * x + 0.21 * z)
        y = np.maximum(0, y)
        repeat = 16

    grid = np.arange(x.size).reshape(x.shape)
    a, b, c, d = (grid[:-1, :-1], grid[1:, :-1], grid[1:, 1:], grid[:-1, 1:])
    faces = np.stack([[a, b, c], [a, c, d]]).reshape(2, 3, -1).transpose(0, 2, 1).reshape(-1, 3)
    faces = faces[keep.ravel()[faces].all(axis=1)]
    used, remap = np.unique(faces.ravel(), return_inverse=True)
    faces = remap.reshape(-1, 3)
    pos = np.column_stack([t.ravel()[used] for t in (x, y, z)])
    if poly in PLATES:
        edges = np.concatenate([faces[:, [i, (i + 1) % 3]] for i in range(3)])
        edges, counts = np.unique(np.sort(edges, axis=1), axis=0, return_counts=True)
        # Remove stair steps from the exposed contour, rounding the
        # shoulders into the ground. Keep each outer vertex on the floor.
        border = edges[counts == 1].ravel()
        pos[border, 1] = 0
        both = np.concatenate([edges, edges[:, ::-1]])
        neighbours = np.bincount(both[:, 0])
        for _ in range(4):
            total = np.zeros_like(pos)
            np.add.at(total, both[:, 0], pos[both[:, 1]])
            target = total / neighbours[:, None]
            contour = np.zeros_like(pos)
            np.add.at(contour, border, pos[border.reshape(-1, 2)[:, ::-1].ravel()])
            target[border] = contour[border] / 2
            pos += 0.42 * (target - pos)
        pos[:, 1] *= hi[1] / pos[:, 1].max()
    pos = np.round(pos * 100)
    if poly in STRIPS:
        # A tapered end can terminate in one point. Weld that row and
        # discard its collapsed triangles before calculating normals.
        pos, indices = np.unique(pos, axis=0, return_inverse=True)
        faces = indices.reshape(-1)[faces]
        faces = faces[np.all(np.diff(np.sort(faces, axis=1), axis=1) > 0, axis=1)]
    normals = np.zeros_like(pos)
    for column in faces.T:
        np.add.at(normals, column, directions(pos, faces))
    normals /= np.linalg.norm(normals, axis=1)[:, None]
    return pos, normals, pos[:, (0, 2)] / (100 * repeat), faces


def directions(pos, faces):
    a, b, c = pos[faces].transpose(1, 0, 2)
    direction = np.cross(b - a, c - a)
    if not (direction[:, 1] > 0).all():
        raise ValueError("Degenerate or folded surface")
    return direction / np.linalg.norm(direction, axis=1)[:, None]


def encode(doc, binary):
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    header = struct.pack("<4sIII4s", b"glTF", 2, 28 + len(text) + len(binary), len(text), b"JSON")
    return header + text + struct.pack("<I4s", len(binary), b"BIN\0") + binary


def paving_material(export, tmp):
    # The untextured line has no pixel key. Give the generic writer the
    # client's flat binding name, retaining the actual surface word.
    poly = "TL1LINEB"
    doc, raw = blocks.read_glb(export.path(poly))
    mat, = doc["materials"]
    extras = mat["extras"]
    if "pixel_key" not in extras:
        extras["pixel_key"] = f"flat.{extras['surface_word']:04x}"
        path = Path(tmp) / export.path(poly).name
        path.write_bytes(encode(doc, raw))
        export.blocks[poly]["file"] = str(path.resolve())


def stage(source, root, ground):
    doc, raw = blocks.read_glb(source / "model.glb")
    manifest = json.loads((source / "remake.json").read_text(encoding="utf-8"))
    manifest["provenance"].pop("export", None)
    poly = manifest["poly"]
    if poly in STRIPS:
        manifest["dressing"] = "bare"
        material, = manifest["materials"].values()
        if material["image"]:
            manifest["road"] = {"image": material["image"]}
    if poly in MESAS and manifest["ground_profile"]["class"] != ground:
        raise ValueError(f"{poly}: wrong class")
    if doc.get("images") or doc.get("textures") or any("uri" in b for b in doc["buffers"]):
        raise ValueError(f"{poly}: unexpected external or embedded assets")
    primitive, = doc["meshes"][0]["primitives"]
    pos = blocks.accessor(doc, raw, primitive["attributes"]["POSITION"])
    indices = blocks.accessor(doc, raw, primitive["indices"]).reshape(-1, 3)
    digest = hashlib.sha256(np.ascontiguousarray(pos[indices], dtype="<f4").tobytes()).hexdigest()
    if digest != manifest["collision"]["relief_rule_on_w5"]["positions_sha256"]:
        raise ValueError(f"{poly}: collision digest mismatch")
    normal_id = primitive["attributes"]["NORMAL"]
    normals = blocks.accessor(doc, raw, normal_id).copy()
    geom = directions(pos.astype(float), indices)
    # Bias only the conflicting corners toward the upper hemisphere.
    # Each pass halves horizontal components, retaining the cliff bearing.
    for _ in range(24):
        bad = np.sum(geom * normals[indices].mean(axis=1), axis=1) <= 0
        if not bad.any():
            break
        vertices = np.unique(indices[bad])
        normals[vertices, 1] += 1
        normals[vertices] /= np.linalg.norm(normals[vertices], axis=1)[:, None]
    else:
        raise ValueError(f"{poly}: opposing normals")
    binary = bytearray(raw)
    view = doc["bufferViews"][doc["accessors"][normal_id]["bufferView"]]
    offset = view["byteOffset"]
    if view["byteLength"] != normals.nbytes or not np.isfinite(normals).all():
        raise ValueError("Unexpected normal data")
    binary[offset:offset + normals.nbytes] = normals.tobytes()
    out = root / ground / "packages" / source.name
    out.mkdir(parents=True)
    (out / "model.glb").write_bytes(encode(doc, binary))
    (out / "remake.json").write_bytes((json.dumps(manifest, indent=2) + "\n").encode())
    print(ground, poly, len(indices), digest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pilot", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--preview", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        extras = []
        if args.preview:
            export = blocks.Export(args.preview)
            paving_material(export, tmp)
            for poly in sorted(PLATES | STRIPS):
                mesh = make_mesh(export, poly)
                extras.append(package.write(tmp, export, poly, *mesh,
                                            {"kind": "upland" if poly in PLATES else "paving"}, {}, {}))
        for ground in (["snow", "dirt", "grass", "rock", "sand"] if extras else ["snow", "dirt"]):
            sources = sorted((args.pilot / ground / "packages").iterdir())
            if {p.name.split("-")[0].upper() for p in sources} != MESAS:
                raise ValueError(f"Unexpected pilot set for {ground}")
            for src in sources + extras:
                stage(src, args.output, ground)


if __name__ == "__main__":
    main()

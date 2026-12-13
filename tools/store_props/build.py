"""Material derivatives of the owner's five static GLBs; originals are read-only.

Deliberately accepts only the observed single-mesh, rotation-node, embedded GLB
subset. A different export fails explicitly instead of dropping transforms/skins.
glTF specification: https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html
"""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import struct

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets/store-assets"
NAMES = ["01-laser", "02-ballistic", "03-missile", "04-ammunition", "05-equipment"]


def load_glb(blob):
    if len(blob) < 28 or struct.unpack_from("<4sII", blob) != (b"glTF", 2, len(blob)):
        raise ValueError("invalid GLB header")
    chunks = {}
    at = 12
    while at < len(blob):
        length, kind = struct.unpack_from("<II", blob, at)
        if length % 4 or at + 8 + length > len(blob) or kind in chunks:
            raise ValueError("invalid GLB chunk")
        chunks[kind] = blob[at + 8:at + 8 + length]
        at += 8 + length
    doc = json.loads(chunks[0x4E4F534A])
    data = chunks[0x004E4942]
    if (doc.get("extensionsRequired") or doc.get("skins") or doc.get("animations")
            or len(doc["meshes"]) != 1 or len(doc["nodes"]) != 1
            or len(doc["buffers"]) != 1 or "uri" in doc["buffers"][0]):
        raise ValueError("requires one static embedded mesh with no extensions")
    if doc.get("materials") or doc.get("textures"):
        raise ValueError("authored materials present: update material import before applying temporary finish")
    node = doc["nodes"][0]
    if node.get("mesh") != 0 or any(k in node for k in ("matrix", "translation", "scale", "children")):
        raise ValueError("node transforms/hierarchies must be baked before conversion")
    primitives = doc["meshes"][0]["primitives"]
    if len(primitives) != 1 or primitives[0].get("mode", 4) != 4 or "targets" in primitives[0]:
        raise ValueError("requires one triangle primitive without morph targets")

    def read(index, kind, component=None):
        a = doc["accessors"][index]
        if a["type"] != kind or "sparse" in a or a.get("normalized"):
            raise ValueError("unsupported accessor")
        if component is not None and a["componentType"] != component:
            raise ValueError("unexpected component type")
        dtype = {5126: "<f4", 5123: "<u2", 5125: "<u4"}[a["componentType"]]
        channels = {"VEC3": 3, "VEC2": 2, "SCALAR": 1}[kind]
        view = doc["bufferViews"][a["bufferView"]]
        if view["buffer"] != 0 or not 0 < a["count"] <= 1_000_000:
            raise ValueError("accessor buffer/count")
        width = np.dtype(dtype).itemsize
        stride = view.get("byteStride", width * channels)
        offset = a.get("byteOffset", 0)
        if stride < width * channels or offset + (a["count"] - 1) * stride + width * channels > view["byteLength"]:
            raise ValueError("accessor exceeds its buffer view")
        offset += view.get("byteOffset", 0)
        values = np.ndarray((a["count"], channels), dtype=dtype, buffer=data,
                            offset=offset, strides=(stride, width)).copy()
        if not np.isfinite(values).all():
            raise ValueError("nonfinite geometry")
        return values

    p = primitives[0]
    if doc["accessors"][p["indices"]]["componentType"] not in (5123, 5125):
        raise ValueError("requires unsigned integer triangle indices")
    vertices = read(p["attributes"]["POSITION"], "VEC3", 5126)
    normals = read(p["attributes"]["NORMAL"], "VEC3", 5126)
    uv = read(p["attributes"]["TEXCOORD_0"], "VEC2", 5126)
    if len(vertices) != len(normals) or len(vertices) != len(uv):
        raise ValueError("attribute counts differ")
    indices = read(p["indices"], "SCALAR").reshape(-1, 3).astype("<u4")
    if int(indices.max()) >= len(vertices):
        raise ValueError("invalid triangle index")
    rotation = np.array(node.get("rotation", [0, 0, 0, 1]), dtype=float)
    if rotation.shape != (4,) or not np.isfinite(rotation).all() or abs(np.linalg.norm(rotation) - 1) > .001:
        raise ValueError("invalid node rotation")
    return doc, data, vertices, normals, uv, indices


def linear(channel):
    c = channel / 255
    return c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4


def convert(name, palette):
    source = ASSETS / f"{name}.glb"
    blob = source.read_bytes()
    doc, data, vertices, normals, uv, triangles = load_glb(blob)
    source_counts = (len(vertices), len(triangles))
    normal_lengths = np.linalg.norm(normals, axis=1)
    if (normal_lengths < 1e-6).any():
        raise ValueError("zero source normal")
    normals = normals / normal_lengths[:, None]
    assignments = np.zeros(len(triangles), dtype="<u4")
    colours = bytes(c for m in palette for c in [*m["rgb"], 255])
    # Bake the scene node's rotation for native import; the viewer then selects
    # its own display orientation, just as it selects a camera for archive Mechs.
    rotation = np.array(doc["nodes"][0].get("rotation", [0, 0, 0, 1]), dtype=float)
    rotation /= np.linalg.norm(rotation)
    xyz, w = rotation[:3], rotation[3]
    rotate = lambda v: v + 2 * np.cross(xyz, np.cross(xyz, v) + w * v)
    vertex_bytes = np.concatenate([rotate(vertices), rotate(normals), uv], axis=1).astype("<f4").tobytes()
    faces = np.column_stack([triangles, assignments]).astype("<u4").tobytes()
    native = struct.pack("<4sIII", b"SPM1", len(vertices), len(triangles), len(palette)) + colours + vertex_bytes + faces
    # Review GLBs retain the source topology. Colours are linear in glTF,
    # sRGB in the native UI. The owner will supply authored materials later.
    derived = copy.deepcopy(doc)
    binary = bytearray()
    derived["bufferViews"] = []
    derived["accessors"] = []
    attributes = {}
    for label, values, kind in [("POSITION", vertices, "VEC3"), ("NORMAL", normals, "VEC3"), ("TEXCOORD_0", uv, "VEC2")]:
        values = values.astype("<f4")
        buffer_view = len(derived["bufferViews"])
        derived["bufferViews"].append({"buffer": 0, "byteOffset": len(binary), "byteLength": values.nbytes, "target": 34962})
        binary.extend(values.tobytes())
        attributes[label] = len(derived["accessors"])
        derived["accessors"].append({"bufferView": buffer_view, "componentType": 5126, "count": len(values), "type": kind, "min": values.min(axis=0).tolist(), "max": values.max(axis=0).tolist()})
    derived["materials"] = [{"name": m["name"], "doubleSided": True,
        "pbrMetallicRoughness": {"baseColorFactor": [*[linear(c) for c in m["rgb"]], 1],
            "metallicFactor": m["metallic"], "roughnessFactor": m["roughness"]}} for m in palette]
    primitives = []
    for material in sorted(set(assignments.tolist())):
        selected = triangles[assignments == material].reshape(-1)
        binary.extend(b"\0" * (-len(binary) % 4))
        buffer_view = len(derived["bufferViews"])
        derived["bufferViews"].append({"buffer": 0, "byteOffset": len(binary), "byteLength": selected.nbytes, "target": 34963})
        binary.extend(selected.tobytes())
        index = len(derived["accessors"])
        derived["accessors"].append({"bufferView": buffer_view, "componentType": 5125, "count": len(selected), "type": "SCALAR", "min": [int(selected.min())], "max": [int(selected.max())]})
        primitives.append({"attributes": attributes, "indices": index, "material": material, "mode": 4})
    derived["meshes"][0]["primitives"] = primitives
    derived["buffers"][0]["byteLength"] = len(binary)
    encoded = json.dumps(derived, separators=(",", ":")).encode()
    encoded += b" " * (-len(encoded) % 4)
    glb = struct.pack("<4sII", b"glTF", 2, 28 + len(encoded) + len(binary)) + struct.pack("<II", len(encoded), 0x4E4F534A) + encoded + struct.pack("<II", len(binary), 0x004E4942) + binary
    report = {"source": source.name, "sha256": hashlib.sha256(blob).hexdigest(), "source_vertices": source_counts[0], "source_triangles": source_counts[1], "vertices": len(vertices), "triangles": len(triangles), "materials": {palette[i]["name"]: int((assignments == i).sum()) for i in sorted(set(assignments.tolist()))}, "native_sha256": hashlib.sha256(native).hexdigest()}
    return native, glb, report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    palette = json.loads((ASSETS / "materials.json").read_text())["palette"]
    outputs = {}
    reports = []
    for name in NAMES:
        native, glb, report = convert(name, palette)
        outputs[ASSETS / "runtime" / f"{name}.spm"] = native
        outputs[ASSETS / "coloured" / f"{name}.glb"] = glb
        reports.append(report)
    outputs[ASSETS / "runtime" / "manifest.json"] = (json.dumps(reports, indent=2) + "\n").encode()
    for path, contents in outputs.items():
        if args.check:
            if path.read_bytes() != contents:
                raise ValueError(f"stale derivative: {path}")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            temporary = path.with_suffix(path.suffix + ".tmp")
            temporary.write_bytes(contents)
            temporary.replace(path)
    print(f"{'Checked' if args.check else 'Built'} {len(NAMES)} material GLBs and native meshes; originals unchanged")


if __name__ == "__main__":
    main()

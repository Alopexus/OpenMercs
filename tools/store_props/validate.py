"""Independent derivative invariants: source hashes, surface area, bounds and UVs."""
import hashlib
import json
import struct

import numpy as np
from build import ASSETS, load_glb


def area(vertices, triangles):
    p = vertices[triangles].astype(float)
    return np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1).sum() / 2


def main():
    for report in json.loads((ASSETS / "runtime/manifest.json").read_text()):
        source = ASSETS / report["source"]
        blob = source.read_bytes()
        assert hashlib.sha256(blob).hexdigest() == report["sha256"]
        original, _, positions, _, uv, triangles = load_glb(blob)
        blob = (ASSETS / "coloured" / source.name).read_bytes()
        assert struct.unpack_from("<4sII", blob) == (b"glTF", 2, len(blob))
        json_length = struct.unpack_from("<I", blob, 12)[0]
        doc = json.loads(blob[20:20 + json_length])
        data = blob[28 + json_length:]
        assert doc["nodes"] == original["nodes"]
        assert doc["buffers"][0]["byteLength"] == len(data)
        def read(index):
            a = doc["accessors"][index]
            v = doc["bufferViews"][a["bufferView"]]
            channels = {"SCALAR": 1, "VEC3": 3, "VEC2": 2}[a["type"]]
            dtype = {5126: "<f4", 5125: "<u4"}[a["componentType"]]
            return np.frombuffer(data, dtype=dtype, count=a["count"] * channels, offset=v["byteOffset"]).reshape(-1, channels)
        primitives = doc["meshes"][0]["primitives"]
        attrs = primitives[0]["attributes"]
        p = read(attrs["POSITION"])
        n = read(attrs["NORMAL"])
        t = read(attrs["TEXCOORD_0"])
        faces = np.concatenate([read(prim["indices"]).reshape(-1, 3) for prim in primitives])
        assert len(faces) == report["triangles"]
        assert np.allclose(np.linalg.norm(n, axis=1), 1, atol=1e-5)
        assert np.allclose(p.min(axis=0), positions.min(axis=0), atol=1e-6)
        assert np.allclose(p.max(axis=0), positions.max(axis=0), atol=1e-6)
        assert (t.min(axis=0) >= uv.min(axis=0) - 1e-6).all()
        assert (t.max(axis=0) <= uv.max(axis=0) + 1e-6).all()
        assert abs(area(p, faces) - area(positions, triangles)) < area(positions, triangles) * 1e-5
        assert all(0 <= prim["material"] < len(doc["materials"]) for prim in primitives)
        native = (ASSETS / "runtime" / source.with_suffix(".spm").name).read_bytes()
        assert hashlib.sha256(native).hexdigest() == report["native_sha256"]
        print(f"{source.name}: source unchanged; bounds, surface area, UV range, normals and material indices valid")


if __name__ == "__main__":
    main()

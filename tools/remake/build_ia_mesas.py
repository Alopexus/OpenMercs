"""Build the Instant Action mesa pilot from a mercs-remake world export.

python tools/remake/build_ia_mesas.py <export directory> <new output directory>

The output has one opt-in packages root per generated ground class. The
classes share geometry and collision. Each binds a representative floor
image, with the original surface word as the client's fallback.
"""
import argparse
import csv
import json
from pathlib import Path
import struct

from terrain_synth import blocks
from terrain_synth import build

HERE = Path(__file__).resolve().parent
RECIPE = HERE / "world_detail/instant-action-mesas-anew.json"
GROUND_TABLE = HERE.parents[1] / "crates/mercs-terrain/data/ground-classes.csv"


def write_json(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def write_area_anchors(path, placements):
    """The areas consist of unrotated kind-5 placements and have no fixed markers."""
    path.mkdir()
    for area, sheets in placements.items():
        facts = {}
        for poly, (placement, x, z) in sheets.items():
            facts[poly] = {
                "points": [
                    {
                        "placement": placement,
                        "resource": area,
                        "model": [dx, 0, dz],
                        "world": [x + dx, z + dz],
                        "over": False,
                    }
                    for dx, dz in [(0, 0), (100, 0), (0, 100)]
                ]
            }
        write_json(path / f"markers-{area}.json", facts)


def write_variant(source, dest, floor, slope_band):
    doc, payload = blocks.read_glb(source / "model.glb")
    material, = doc["materials"]
    extras = material["extras"]
    extras.pop("placeholder")
    extras.update(image=floor["name"], pixel_key=floor["key"])
    material["name"] = floor["key"]
    metadata = json.loads((source / "remake.json").read_text(encoding="utf-8"))
    metadata["materials"] = {floor["key"]: extras}
    metadata["slope_band_degrees"] = slope_band
    metadata["ground_profile"] = {
        "class": floor["class"],
        "representative": floor["scene"],
        "fallback": "original surface-word binding",
    }
    encoded = json.dumps(doc, separators=(",", ":")).encode("utf-8")
    encoded += b" " * (-len(encoded) % 4)
    header = struct.pack("<4sIII4s", b"glTF", 2, 28 + len(encoded) + len(payload), len(encoded), b"JSON")
    bin_header = struct.pack("<I4s", len(payload), b"BIN\0")
    dest.mkdir(parents=True)
    (dest / "model.glb").write_bytes(header + encoded + bin_header + payload)
    write_json(dest / "remake.json", metadata)


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("export", type=Path)
    args.add_argument("output", type=Path)
    args = args.parse_args()
    recipe = json.loads(RECIPE.read_text(encoding="utf-8"))
    with GROUND_TABLE.open(encoding="utf-8", newline="") as table:
        floors = {row["scene"]: row for row in csv.DictReader(table)
                  if row["role"] == "floor" and row["scene"].startswith("random:")}
    profiles = recipe["ground_profiles"]
    if profiles.keys() != {row["class"] for row in floors.values()}:
        raise ValueError("The recipe must cover every generated floor class.")
    for ground, profile in profiles.items():
        if floors[profile["floor"]]["class"] != ground:
            raise ValueError(f"{profile['floor']} does not have the requested class {ground}.")
    args.output.mkdir(parents=True)
    anchors = args.output / "anchors"
    write_area_anchors(anchors, recipe["area_placements"])
    base = args.output / "base"
    status = build.main([str(p) for p in (RECIPE, args.export, anchors, base)])
    if status:
        return status
    for profile in profiles.values():
        floor = floors[profile["floor"]]
        root = args.output / floor["class"] / "packages"
        for source in sorted((base / "packages").iterdir()):
            write_variant(source, root / source.name, floor, profile["slope_band_degrees"])
        match_count = sum(row["key"] == floor["key"] for row in floors.values())
        print(f"{root}: representative floor {floor['name']} is the floor in {match_count} environments")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

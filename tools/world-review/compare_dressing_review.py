"""Require 104 exact dressing-off RGB controls and a real nearest-filter control."""
import json
import sys
from pathlib import Path
from compare_slope_review import compare

root = Path(sys.argv[1])
records = {}
for renderer in ("cpu", "gpu"):
    for preset in ("Classic", "Enhanced"):
        for relief in ("off", "1"):
            name = f"{renderer}-{preset}-{relief}"
            record = compare(root / (name + "-base"), root / (name + "-head"))
            assert len(record["frames"]) == 13, name
            records[name] = record
nearest = compare(root / "gpu-Enhanced-1-head", root / "nearest")
(root / "rgb-comparison.json").write_text(json.dumps({"controls": records, "nearest": nearest}, indent=2), encoding="utf-8")
for name, record in records.items():
    print(f"{name}: {len(record['frames'])} frames, {record['changed']} changed RGB pixels")
assert all(r["changed"] == 0 for r in records.values()), "Dressing-off controls changed"
assert nearest["changed"] > 0, "Nearest-filter control is vacuous"
print(f"104 exact controls; nearest positive control {nearest['changed']} changed RGB pixels")

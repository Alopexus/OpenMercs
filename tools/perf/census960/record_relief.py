"""Record the census's relief flights: the standard run's script on a map,
headless (`--record-standard-run`), under census960.ps1's Enhanced flight
environment, so its replay builds the relief ground a flight draws.

    python -I record_relief.py --exe <mercs-client.exe> --out <folder> [--remake <assets/remake>] [scene...]

A replay builds its mission under the recording's own ruleset and relief
recipe (`campaign::pin_ruleset`, `relief_recipe::pin`), never the
environment's; the standard-run recordings in `tools/perf/standard-run`
were made before the relief and so pin the flat floor (flight6,
2026-11-04). These are the same script recorded today: the ruleset in the
header is this build's Enhanced, its `relief_recipe` the environment's (7).
The archive comes from MERCS_PRJ. Writes `<scene>-standard-relief.flight.json` and
its log beside it; refuses a recording without a relief recipe or whose
Catapult was destroyed. Lane cpu960, fleet round six.
"""
import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
# census960.ps1's $base, less the paths to packages that draw and do not
# step (the city's props and roofs, the shipped textures).
BASE = {
    "MERCS_COCKPIT_MODE": "active", "MERCS_DRAPE_LOCAL": "on", "MERCS_DRESSING": "on",
    "MERCS_DRESSING_BUDGET": "2000000", "MERCS_EIGHT_BIT": "off", "MERCS_ENHANCED_HUD": "1",
    "MERCS_RELIEF_GROUND": "on", "MERCS_RELIEF_RECIPE": "11", "MERCS_RELIEF_STEEP": "map",
    "MERCS_RELIEF_TEXTURING": "5", "MERCS_SCENE_LIGHTS": "authored", "MERCS_SHEET_NORMALS": "smooth",
    "MERCS_SHEET_STEEP": "map", "MERCS_SHEET_VARIETY": "on", "MERCS_SLOPE_MATERIALS": "on",
    "MERCS_TERRAIN_VARIETY": "on", "MERCS_VIEW_PITCH": "centred", "MERCS_VR": "off",
    "MERCS_WORLD_ASSETS": "original", "MERCS_WORLD_ASSETS_SHEETS": "relief", "MERCS_WORLD_FAN": "faces",
    "MERCS_WORLD_RENDERER": "gpu", "MERCS_WORLD_SHEET_LOD": "on",
}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--exe", required=True)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--remake", default=str(HERE.parents[2] / "assets" / "remake"))
    p.add_argument("scenes", nargs="*", default=["lut4scn1", "sig2scn1"])
    a = p.parse_args()
    prj = os.environ.get("MERCS_PRJ")
    if not prj:
        sys.exit("MERCS_PRJ must name the archive")
    a.out.mkdir(parents=True, exist_ok=True)
    for scene in a.scenes:
        flight = a.out / f"{scene}-standard-relief.flight.json"
        if flight.exists():
            sys.exit(f"{flight} exists")
        env = {k: v for k, v in os.environ.items() if not k.startswith("MERCS_")}
        env.update(BASE)
        env.update({"MERCS_PRJ": prj, "MERCS_REMAKE": a.remake, "MERCS_STANDARD_RUN_SCENE": scene})
        log = a.out / f"record-{scene}.txt"
        with open(log, "w", encoding="utf-8", errors="replace") as out:
            status = subprocess.run([a.exe, "--record-standard-run", str(flight)], env=env,
                                    stdout=out, stderr=subprocess.STDOUT, timeout=900).returncode
        if status != 0 or not flight.is_file():
            sys.exit(f"{log}: the recording failed, exit status {status}")
        header = json.loads(flight.read_text(encoding="utf-8"))["header"]
        summary = [l for l in log.read_text(encoding="utf-8", errors="replace").splitlines() if l.startswith("standard run:")]
        if header.get("arguments", [None])[0] != scene:
            sys.exit(f"{flight}: recorded on {header.get('arguments')}, not {scene}")
        if header.get("relief_recipe") is None:
            sys.exit(f"{flight}: no relief recipe in its header: its replay would draw the flat floor")
        if summary and "destroyed" in summary[-1].rsplit(";", 1)[-1]:
            sys.exit(f"{log}: the Catapult was destroyed")
        print(f"{scene}: {flight} ({flight.stat().st_size} bytes), relief recipe {header['relief_recipe']}, ruleset {header['ruleset'][:12]}")
        for line in summary[-2:]:
            print(f"  {line}")


if __name__ == "__main__":
    main()

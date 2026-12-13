"""N10's motion review: run the client harness's camera-approach test for
each prop kind under each way of changing level, then summarise it and make
side-by-side clips (off | dither | morph) from the left eye's crops.

    python tools/world-review/n10_approach.py --tests <client test exe>
        --out <fresh folder> --cache <dressing cache folder>
        [--kinds broadleaf conifer shrub grass rock] [--modes off dither morph]
        [--eye 2364] [--steps 48] [--scene bet1scn1] [--prop snag_burnt_1]

Every run clears inherited MERCS_* variables, sets its own, waits (bounded)
while another mercs-client GPU process runs, and is bounded by timeout.exe.
`summary.json` holds, per kind, change of level, sequence and mode: the most
detached arrivals one frame made and their total, the most pixels one frame
changed, the most levels one copy drew at once and the most triangles.

N21: a mode `morph-<snags>` (`morph-n10`, `morph-kept`, `morph-full`) is
the morph with that snag library (`MERCS_N10_SNAGS`); and each row also
holds what the whole sequence's change of level adds and takes away, first
frame against last (`emerged`, `vanished`, and `emerged_detached`, the
added pixels with none of the first frame's within two), which is what a
branch growing out of its parent makes and the detached count does not see.
"""

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

TIMEOUT = "C:/Program Files/Git/usr/bin/timeout.exe"
TEST = "dressing::approach::stereo_lod_approach"


def gpu_busy() -> bool:
    out = subprocess.run(["tasklist"], capture_output=True, text=True).stdout.lower()
    return "mercs-client.exe" in out or "mercs_client-" in out


def wait_for_gpu(limit_s: int = 1800) -> None:
    start = time.time()
    while gpu_busy():
        if time.time() - start > limit_s:
            raise SystemExit("another mercs-client GPU process ran too long")
        print("waiting: another mercs-client process is running", flush=True)
        time.sleep(30)


def run(args, kind: str, mode: str, out: Path) -> dict:
    env = {k: v for k, v in os.environ.items() if not k.startswith("MERCS_")}
    transitions, _, snags = mode.partition("-")
    if snags:
        env["MERCS_N10_SNAGS"] = snags
    if args.prop:
        env["MERCS_N10_PROP"] = args.prop
    env.update(
        {
            "MERCS_RENDER_OUT": str(out),
            "MERCS_N10_KIND": kind,
            "MERCS_N10_MODE": transitions,
            "MERCS_N10_EYE": str(args.eye),
            "MERCS_N10_STEPS": str(args.steps),
            "MERCS_DRESSING_SCENE": args.scene,
            "MERCS_DRESSING_CACHE": str(args.cache),
            "MERCS_TEXTURES": "original",
        }
    )
    log = out / f"{kind}-{mode}.log"
    wait_for_gpu()
    started = time.time()
    with open(log, "w", encoding="utf-8") as f:
        code = subprocess.run(
            [TIMEOUT, "600", args.tests, TEST, "--ignored", "--exact", "--nocapture", "--test-threads=1"],
            env=env,
            stdout=f,
            stderr=subprocess.STDOUT,
        ).returncode
    text = log.read_text(encoding="utf-8", errors="replace")
    passed = "test result: ok. 1 passed" in text
    print(f"{kind} {mode}: exit {code}, {'passed' if passed else 'FAILED'}", flush=True)
    return {"kind": kind, "mode": mode, "exit": code, "passed": passed, "log": log.name,
            "seconds_wall": round(time.time() - started, 1)}


def summarise(out: Path, kinds, modes) -> dict:
    rows = []
    for kind in kinds:
        for mode in modes:
            path = out / f"{kind}-{mode}" / "approach.json"
            if not path.exists():
                continue
            doc = json.loads(path.read_text())
            for record in doc["records"]:
                frames = record["frames"][1:]
                detached = [max(e["detached"] for e in f["eyes"]) for f in frames]
                changed = [max(e["changed"] for e in f["eyes"]) for f in frames]
                painted = [min(e["painted"] for e in f["eyes"]) for f in record["frames"]]
                levels = [len({d["mesh"] for d in f["drawn"]}) for f in record["frames"]]
                both = [
                    len({round(d["coverage"], 6) for d in f["drawn"]}) > 1 for f in record["frames"]
                ]
                rows.append(
                    {
                        "kind": kind,
                        "prop": doc["prop"],
                        "mode": mode,
                        "boundary": record["boundary"],
                        "change_metres": record["change_metres"],
                        "sequence": record["sequence"],
                        "frames": len(record["frames"]),
                        "detached_most": max(detached),
                        "detached_total": sum(detached),
                        "changed_most": max(changed),
                        "changed_median": sorted(changed)[len(changed) // 2],
                        "painted_least": min(painted),
                        "frames_drawing_two_levels": sum(both),
                        "meshes_most": max(levels),
                        "triangles_most": max(f["triangles"] for f in record["frames"]),
                        "triangles_total": sum(f["triangles"] for f in record["frames"]),
                    }
                )
                whole = record.get("whole")
                if whole:
                    rows[-1].update(
                        {
                            "emerged": max(e["emerged"] for e in whole),
                            "vanished": max(e["vanished"] for e in whole),
                            "emerged_detached": max(e["emerged_detached"] for e in whole),
                        }
                    )
    return {"rows": rows}


def clips(out: Path, kinds, modes, steps: int) -> list:
    from PIL import Image, ImageDraw

    made = []
    clip_dir = out / "clips"
    clip_dir.mkdir(exist_ok=True)
    for kind in kinds:
        first = out / f"{kind}-{modes[0]}"
        if not first.exists():
            continue
        names = sorted({p.name.rsplit("-", 1)[0] for p in first.glob("b*-*.png")})
        for stem in names:
            frames_dir = clip_dir / f"{kind}-{stem}"
            frames_dir.mkdir(exist_ok=True)
            for step in range(steps + 1):
                tiles = []
                for mode in modes:
                    path = out / f"{kind}-{mode}" / f"{stem}-{step:03d}.png"
                    if not path.exists():
                        break
                    tiles.append((mode, Image.open(path).convert("RGB")))
                if len(tiles) != len(modes):
                    break
                size = tiles[0][1].size[0]
                # Shown 1:1 up to 720 px a tile, nearest-neighbour above.
                shown = max(size, 360) if size < 360 else min(size, 720)
                sheet = Image.new("RGB", (shown * len(tiles), shown + 24), (20, 20, 20))
                draw = ImageDraw.Draw(sheet)
                for k, (mode, image) in enumerate(tiles):
                    tile = image.resize((shown, shown), Image.NEAREST if shown > size else Image.LANCZOS)
                    sheet.paste(tile, (k * shown, 24))
                    draw.text((k * shown + 6, 5), f"{mode}  {kind} {stem} {step}/{steps}", fill=(230, 230, 230))
                sheet.save(frames_dir / f"{step:03d}.png")
            video = clip_dir / f"{kind}-{stem}.mp4"
            code = subprocess.run(
                ["ffmpeg", "-y", "-loglevel", "error", "-framerate", "12", "-i", str(frames_dir / "%03d.png"),
                 "-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                 str(video)]
            ).returncode
            made.append({"clip": video.name, "exit": code})
    return made


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--tests", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--cache", required=True)
    parser.add_argument("--kinds", nargs="+", default=["broadleaf", "conifer", "shrub", "grass", "rock"])
    parser.add_argument("--modes", nargs="+", default=["off", "dither", "morph"])
    parser.add_argument("--eye", type=int, default=2364)
    parser.add_argument("--steps", type=int, default=48)
    parser.add_argument("--scene", default="bet1scn1")
    # N21: a prop by its name's start (snag_burnt_1), not the kind's first.
    parser.add_argument("--prop", default="")
    parser.add_argument("--summarise-only", action="store_true")
    args = parser.parse_args()
    out = Path(args.out)
    if not args.summarise_only:
        if out.exists() and any(out.iterdir()):
            raise SystemExit(f"choose a fresh output folder: {out}")
        out.mkdir(parents=True, exist_ok=True)
        runs = [run(args, kind, mode, out) for kind in args.kinds for mode in args.modes]
        (out / "runs.json").write_text(json.dumps(runs, indent=1))
        if not all(r["passed"] and r["exit"] == 0 for r in runs):
            print("a run failed; see runs.json", file=sys.stderr)
    summary = summarise(out, args.kinds, args.modes)
    summary["clips"] = clips(out, args.kinds, args.modes, args.steps)
    (out / "summary.json").write_text(json.dumps(summary, indent=1))
    for r in summary["rows"]:
        print(
            f"{r['kind']:<10} b{r['boundary']} {r['sequence']:<10} {r['mode']:<6} detached most {r['detached_most']:>6} "
            f"total {r['detached_total']:>7}  changed most {r['changed_most']:>7} median {r['changed_median']:>6}  "
            f"two-level frames {r['frames_drawing_two_levels']:>2}  tris most {r['triangles_most']}"
            + (f"  emerged {r['emerged']:>6} vanished {r['vanished']:>6} detached {r['emerged_detached']:>6}"
               if "emerged" in r else "")
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())

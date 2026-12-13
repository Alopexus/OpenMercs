#!/usr/bin/env python3
"""Extract native-timing frame sequences and motion evidence for shell clips."""
import argparse
from fractions import Fraction
import json
from pathlib import Path
import shutil
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageStat
from convert import ROOT, atomic_json, check_paths, digest, discover, run

SCENE_CLIPS = ["DMON", "DROP", "DTHING", "MMON", "MLIGHTA", "MLIGHTB", "MLIGHTC",
               "MLGHTB", "MLGHTC", "MBAY", "OFFDOORA", "OFFDOORB", "OFFDOORC", "OFFDOORD",
               "OMON", "OFFLOGO", "STARMAP", "SDOORA", "SDOORAB", "SDOORB", "SLIGHTB", "SMON"]


def motion(source, row, cache, ffmpeg):
    target = cache / "motion" / row["id"]
    target.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".frames-", dir=cache) as temp:
        work = Path(temp)
        run([ffmpeg, "-v", "error", "-xerror", "-nostdin", "-y", "-i", str(source),
             "-map", "0:v:0", "-fps_mode", "passthrough", str(work / "frame-%05d.png")])
        frames = sorted(work.glob("frame-*.png"))
        if len(frames) != row["frames"]:
            raise ValueError(f"Frame count mismatch for {source}")
        first = Image.open(frames[0]).convert("RGB")
        mask = Image.new("L", first.size)
        measurements = []
        previous = first
        for index, path in enumerate(frames):
            current = Image.open(path).convert("RGB")
            diff = ImageChops.difference(current, first)
            r, g, b = diff.split()
            changed = ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda value: 255 if value > 4 else 0)
            mask = ImageChops.lighter(mask, changed)
            measurements.append({"frame": index, "seconds": float(index / Fraction(row["fps"])),
                                 "mean_luma": ImageStat.Stat(current.convert("L")).mean[0],
                                 "mean_absolute_change_from_previous": sum(ImageStat.Stat(ImageChops.difference(current, previous)).mean) / 3})
            previous = current
        record = {"id": row["id"], "source_sha256": digest(source), "fps": row["fps"],
                  "duration": row["duration"], "frames": len(frames), "width": first.width, "height": first.height,
                  "change_bbox_xyxy": mask.getbbox(), "change_threshold": "any RGB channel > 4 from frame zero",
                  "first_last_mean_absolute_difference": sum(ImageStat.Stat(ImageChops.difference(first, previous)).mean) / 3,
                  "samples": measurements, "loop_policy": "Not inferred from first/last similarity; identify idle versus transition from content."}
        low = min(range(len(frames)), key=lambda i: measurements[i]["mean_luma"])
        high = max(range(len(frames)), key=lambda i: measurements[i]["mean_luma"])
        sheet = Image.new("RGB", (1280, 420), (24, 27, 32))
        draw = ImageDraw.Draw(sheet)
        for i, (label, index) in enumerate([("FIRST", 0), ("DIMMEST", low), ("BRIGHTEST", high), ("LAST", len(frames)-1)]):
            image = Image.open(frames[index]).convert("RGB")
            scale = min(310 / image.width, 350 / image.height)
            image = image.resize((max(1, int(image.width * scale)), max(1, int(image.height * scale))), Image.Resampling.NEAREST)
            sheet.paste(image, (i*320 + (320-image.width)//2, 25))
            draw.text((i*320+8, 382), f"{row['id']} {label} f{index}", fill="white")
        sheet.save(target / "motion.jpg", quality=95)
        for path in frames:
            path.replace(target / path.name)
        # Remove only stale frames from a previously longer import of this clip.
        expected = {path.name for path in frames}
        for old in target.glob("frame-*.png"):
            if old.name not in expected:
                old.unlink()
        atomic_json(target / "motion.json", record)
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=ROOT / "asset-cache" / "smacker")
    parser.add_argument("--select", nargs="+", default=[name + ".SMK" for name in SCENE_CLIPS])
    parser.add_argument("--ffmpeg", default="ffmpeg")
    args = parser.parse_args()
    cache = args.cache.resolve()
    manifest = json.loads((cache / "manifest.json").read_text(encoding="utf-8"))
    source = Path(manifest["source_root"])
    check_paths(source.resolve(), cache)
    ffmpeg = shutil.which(args.ffmpeg)
    if not ffmpeg:
        parser.error("ffmpeg not found")
    results = []
    for path in discover(source, args.select):
        key = path.relative_to(source).with_suffix("").as_posix().lower()
        result = motion(path, manifest["entries"][key], cache, ffmpeg)
        results.append(result)
        print(f"{key}: {result['frames']} frames, {result['duration']:.3f}s, changed box {result['change_bbox_xyxy']}", flush=True)
    atomic_json(cache / "motion" / "summary.json", {"clips": results})


if __name__ == "__main__":
    main()

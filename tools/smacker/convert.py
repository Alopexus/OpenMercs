#!/usr/bin/env python3
"""Import user-owned Smacker media into a local, verified review cache.

Requires Python 3.10+, ffmpeg/ffprobe with Smacker + libx264 support.
Contact sheets additionally require Pillow. No game files are bundled.
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from fractions import Fraction
import fnmatch
import hashlib
import html
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
from urllib.parse import quote

PROFILE = "openmercs-smk-review-v1-h264-crf16-aac192-pad-even-native-timing"
ROOT = Path(__file__).resolve().parents[2]


def run(args: list[str]) -> str:
    result = subprocess.run(args, capture_output=True, text=True, errors="replace",
                            timeout=900, shell=False)
    if result.returncode:
        raise RuntimeError(f"{Path(args[0]).name} failed: {result.stderr[-4000:]}")
    return result.stdout


def digest(path: Path) -> str:
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest() if hasattr(hashlib, "file_digest") else hashlib.sha256(source.read()).hexdigest()


def probe(executable: str, path: Path) -> dict:
    return json.loads(run([executable, "-v", "error", "-count_frames", "-show_streams",
                           "-show_format", "-of", "json", str(path)]))


def video(info: dict) -> dict:
    return next(s for s in info["streams"] if s["codec_type"] == "video")


def audio(info: dict) -> list[dict]:
    return [s for s in info["streams"] if s["codec_type"] == "audio"]


def category(stem: str) -> str:
    import re
    if re.fullmatch(r"[A-Z]{3}\d+BRF\d+", stem.upper()):
        return "briefings"
    if stem.upper().startswith("A"):
        return "catalog-candidates"
    return "shell-and-cinematics"


def discover(source: Path, patterns: list[str]) -> list[Path]:
    files = sorted((p for p in source.rglob("*") if p.is_file() and p.suffix.lower() == ".smk"
                    and any(fnmatch.fnmatch(p.name.upper(), pattern.upper()) for pattern in patterns)),
                   key=lambda p: p.relative_to(source).as_posix().lower())
    keys = [p.relative_to(source).with_suffix("").as_posix().lower() for p in files]
    if len(keys) != len(set(keys)):
        raise ValueError("Case-insensitive output filename collision in source tree")
    return files


def check_paths(source: Path, output: Path) -> None:
    if source == output or source in output.parents or output in source.parents:
        raise ValueError("Source and output directories must be separate, non-overlapping trees")


def atomic_json(path: Path, value: dict) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def validate(before: dict, after: dict) -> None:
    a, b = video(before), video(after)
    if b["codec_name"] != "h264":
        raise ValueError("Converted video is not H.264")
    if (b["width"], b["height"]) != (a["width"] + a["width"] % 2, a["height"] + a["height"] % 2):
        raise ValueError("Dimensions changed beyond the documented even-pixel padding")
    if int(a["nb_read_frames"]) != int(b["nb_read_frames"]):
        raise ValueError("Conversion dropped or duplicated video frames")
    if len(audio(before)) != len(audio(after)):
        raise ValueError("Conversion lost an audio track")
    fps = float(Fraction(a["r_frame_rate"]))
    if abs(float(a["duration"]) - float(b["duration"])) > max(0.002, 1.01 / fps):
        raise ValueError("Video duration changed by more than one source frame")


def make_sheet(ffmpeg: str, path: Path, info: dict, work: Path) -> tuple[Path, list[int]]:
    from PIL import Image, ImageDraw
    count = int(video(info)["nb_read_frames"])
    indices = sorted({round(i * (count - 1) / 5) for i in range(6)})
    select = "+".join(f"eq(n\\,{i})" for i in indices)
    run([ffmpeg, "-v", "error", "-nostdin", "-y", "-i", str(path), "-an",
         "-vf", f"select={select}", "-fps_mode", "vfr", "-frames:v", str(len(indices)),
         str(work / "sample-%02d.png")])
    samples = sorted(work.glob("sample-*.png"))
    if len(samples) != len(indices):
        raise ValueError("Contact-sheet sampling did not return the requested frames")
    sheet = Image.new("RGB", (960, 440), (19, 22, 26))
    draw = ImageDraw.Draw(sheet)
    fps = float(Fraction(video(info)["r_frame_rate"]))
    for i, (sample, frame) in enumerate(zip(samples, indices)):
        with Image.open(sample) as image:
            image = image.convert("RGB")
            image.thumbnail((312, 192))
            x, y = (i % 3) * 320, (i // 3) * 220
            sheet.paste(image, (x + (320 - image.width) // 2, y + (192 - image.height) // 2))
            draw.text((x + 5, y + 195), f"{path.stem}  frame {frame}  {frame / fps:.3f}s", fill="white")
    target = work / "sheet.jpg"
    sheet.save(target, quality=92)
    return target, indices


def import_one(path: Path, source: Path, output: Path, ffmpeg: str, ffprobe: str,
               versions: dict, previous: dict | None, sheets: bool, extract_audio: bool) -> dict:
    relative = path.relative_to(source)
    key = relative.with_suffix("").as_posix().lower()
    source_hash = digest(path)
    signature = {"source_sha256": source_hash, "profile": PROFILE, "tools": versions,
                 "sheets": sheets, "extract_audio": extract_audio}
    if previous and previous.get("signature") == signature and previous.get("status") == "ok":
        assets = previous.get("assets", [])
        if assets and all((output / a["path"]).is_file() and digest(output / a["path"]) == a["sha256"] for a in assets):
            return {**previous, "cached": True}
    info = probe(ffprobe, path)
    stream = video(info)
    with path.open("rb") as file:
        magic, width, height, frames, frame_time, flags = struct.unpack("<4sIIIiI", file.read(24))
    if magic not in (b"SMK2", b"SMK4"):
        raise ValueError("Input has no supported Smacker signature")
    group = category(path.stem)
    target = output / group / (key + ".mp4")
    target.parent.mkdir(parents=True, exist_ok=True)
    assets = []
    with tempfile.TemporaryDirectory(prefix=".convert-", dir=output) as temp:
        work = Path(temp)
        encoded = work / "encoded.mp4"
        run([ffmpeg, "-v", "error", "-xerror", "-nostdin", "-y", "-i", str(path),
             "-map", "0:v:0", "-map", "0:a?", "-map_metadata", "-1",
             "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", "libx264",
             "-threads", "2", "-preset", "medium", "-crf", "16", "-pix_fmt", "yuv420p",
             "-fps_mode", "passthrough", "-c:a", "aac", "-b:a", "192k",
             "-movflags", "+faststart", str(encoded)])
        converted = probe(ffprobe, encoded)
        validate(info, converted)
        run([ffmpeg, "-v", "error", "-xerror", "-nostdin", "-i", str(encoded), "-map", "0",
             "-f", "null", "-"])
        pending = [(encoded, target)]
        sampled = []
        if sheets:
            sheet, sampled = make_sheet(ffmpeg, path, info, work)
            pending.append((sheet, output / "sheets" / (key + ".jpg")))
        tracks = []
        if extract_audio:
            for ordinal, track in enumerate(audio(info)):
                wav = work / f"track-{ordinal}.wav"
                run([ffmpeg, "-v", "error", "-xerror", "-nostdin", "-y", "-i", str(path),
                     "-map", f"0:{track['index']}", "-vn", "-c:a", "pcm_s16le", str(wav)])
                dest = output / "audio" / (key + f"-track{ordinal}.wav")
                tracks.append({"source_stream_index": track["index"], "path": dest.relative_to(output).as_posix(),
                               "sample_rate": track.get("sample_rate"), "channels": track.get("channels")})
                pending.append((wav, dest))
        # Only replace published cache assets after every conversion/validation succeeds.
        for origin, dest in pending:
            dest.parent.mkdir(parents=True, exist_ok=True)
            origin.replace(dest)
            assets.append({"path": dest.relative_to(output).as_posix(), "sha256": digest(dest)})
    return {"id": key, "source": relative.as_posix(), "signature": signature, "status": "ok", "cached": False,
            "category": group, "category_evidence": "filename candidate; consult the visual scene report",
            "bytes": path.stat().st_size, "header": {"magic": magic.decode(), "width": width, "height": height,
            "frames": frames, "frame_time_raw": frame_time, "flags": flags, "ring_frame": bool(flags & 1)},
            "width": stream["width"], "height": stream["height"], "fps": stream["r_frame_rate"],
            "frames": int(stream["nb_read_frames"]), "duration": float(stream["duration"]),
            "source_streams": info["streams"], "converted_streams": converted["streams"],
            "mp4": target.relative_to(output).as_posix(), "wav_tracks": tracks,
            "sample_frames": sampled, "sheet": f"sheets/{key}.jpg" if sheets else None, "assets": assets}


def catalogue(output: Path, entries: dict) -> None:
    cards = []
    for key, row in sorted(entries.items()):
        if row.get("status") != "ok":
            cards.append(f"<article><h2>{html.escape(key)}</h2><pre>{html.escape(row.get('error', 'Failed'))}</pre></article>")
            continue
        image = f'<img loading="lazy" src="{quote(row["sheet"])}">' if row.get("sheet") else ""
        wav_links = " | ".join(f'<a href="{quote(track["path"])}">Audio track {i} (WAV)</a>'
                               for i, track in enumerate(row.get("wav_tracks", [])))
        cards.append(f'<article data-name="{html.escape(key)}"><h2>{html.escape(key.upper())}</h2>'
                     f'<p>{row["category"]} | {row["width"]} x {row["height"]} | {row["duration"]:.3f}s | '
                     f'{row["fps"]} fps | {len(audio({"streams": row["source_streams"]}))} audio track(s)</p>'
                     f'{image}<video controls preload="none" src="{quote(row["mp4"])}"></video>'
                     f'<p><a href="{quote(row["mp4"])}">Open MP4</a> | {wav_links}</p></article>')
    document = '''<!doctype html><meta charset="utf-8"><title>OpenMercs local Smacker review</title>
<style>body{background:#14171c;color:#eee;font:16px system-ui;max-width:1100px;margin:30px auto}input{padding:12px;width:90%}article{border-top:1px solid #58616d;padding:18px 0}img{width:100%}video{display:block;max-width:100%;max-height:500px}a{color:#8dc9ff}pre{white-space:pre-wrap}</style>
<h1>Local Smacker review</h1><p>User-imported game media. Do not distribute this cache. Categories are filename candidates; see the authored scene report.</p>
<input id="filter" placeholder="Filter by filename or category" aria-label="Filter clips">
''' + "\n".join(cards) + '''<script>document.querySelector('#filter').addEventListener('input',e=>{for(const a of document.querySelectorAll('article'))a.hidden=!a.textContent.toLowerCase().includes(e.target.value.toLowerCase());});</script>'''
    (output / "index.html").write_text(document, encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="User's original SMK directory (searched recursively)")
    parser.add_argument("--output", type=Path, default=ROOT / "asset-cache" / "smacker")
    parser.add_argument("--select", nargs="+", default=["*.SMK"], help="Filename glob(s), case insensitive")
    parser.add_argument("--jobs", type=int, choices=range(1, 9), default=2)
    parser.add_argument("--ffmpeg", default="ffmpeg")
    parser.add_argument("--ffprobe", default="ffprobe")
    parser.add_argument("--sheets", action="store_true", help="Six original decoded frames per clip (requires Pillow)")
    parser.add_argument("--audio", action="store_true", help="Also extract each source audio stream to PCM WAV")
    args = parser.parse_args()
    source, output = args.source.resolve(), args.output.resolve()
    check_paths(source, output)
    if not source.is_dir():
        parser.error("Source directory does not exist")
    ffmpeg, ffprobe = shutil.which(args.ffmpeg), shutil.which(args.ffprobe)
    if not ffmpeg or not ffprobe:
        parser.error("Install ffmpeg and ffprobe or provide their executable paths")
    if args.sheets:
        try:
            import PIL  # noqa: F401
        except ImportError:
            parser.error("--sheets requires Pillow: python -m pip install Pillow")
    versions = {"ffmpeg": run([ffmpeg, "-version"]).splitlines()[0], "ffprobe": run([ffprobe, "-version"]).splitlines()[0]}
    files = discover(source, args.select)
    if not files:
        parser.error("No matching SMK files")
    output.mkdir(parents=True, exist_ok=True)
    # Self-protect even when users select a cache directory outside this repository.
    (output / ".gitignore").write_text("*\n", encoding="utf-8")
    manifest_path = output / "manifest.json"
    old = json.loads(manifest_path.read_text(encoding="utf-8")) if manifest_path.exists() else {}
    entries = old.get("entries", {}) if old.get("source_root") == str(source) else {}
    manifest = {"schema": 1, "source_root": str(source), "profile": PROFILE, "entries": entries}
    failures = 0
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = {}
        for path in files:
            key = path.relative_to(source).with_suffix("").as_posix().lower()
            futures[pool.submit(import_one, path, source, output, ffmpeg, ffprobe, versions,
                                entries.get(key), args.sheets, args.audio)] = key
        for number, future in enumerate(as_completed(futures), 1):
            key = futures[future]
            try:
                entries[key] = future.result()
                state = "cached" if entries[key]["cached"] else "converted + verified"
            except Exception as error:
                failures += 1
                entries[key] = {"id": key, "status": "failed", "error": str(error)}
                state = f"FAILED: {error}"
            atomic_json(manifest_path, manifest)
            print(f"[{number}/{len(files)}] {key}: {state}", flush=True)
    catalogue(output, entries)
    print(f"{len(files) - failures}/{len(files)} succeeded. Review: {output / 'index.html'}")
    return 1 if failures else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, RuntimeError) as error:
        print(f"Error: {error}", file=sys.stderr)
        sys.exit(1)

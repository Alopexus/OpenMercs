"""Remux the owner's remade soundtrack from Opus-in-MP4 to Ogg Opus, losslessly.

The owner delivered his remade Mercenaries soundtrack (21 tracks, 2026-10-13)
as Opus inside `.m4a`. The client reads Ogg Opus (`mercs_audio::ogg`), so each
file is **remuxed, never re-encoded**:

    ffmpeg -i <m4a> -map 0:a -c:a copy -map_metadata 0 <opus>

`-map 0:a` leaves the cover image behind; `-c:a copy` moves the Opus packets
unchanged; `-map_metadata 0` keeps the tags. The name is the track tag's number
and the title tag's text, `01 Scalpel.opus`, as the shell beds are named: the
client identifies a track by the number its file name opens with.

**The check, per track.** Both files are decoded to 32-bit float PCM by the same
ffmpeg and compared sample for sample over the Ogg file's declared length (its
final granule position less the pre-skip, which is what the client plays). The
MP4 decode may run on past it, since MP4's edit list ends a packet later than
the Ogg granule does (648 samples on 01 Scalpel); it must never be shorter, and
every sample both decode is held to identity. A track that fails is not
written. The source is opened read-only and never modified.

Usage (from the repository root):

    python -I tools/soundtrack/remux_soundtrack.py <source dir> <output dir> [--manifest <json>] [--control]

The output directory is written fresh: a file already there is replaced only by
a remux that passed its check.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

FFMPEG = shutil.which("ffmpeg") or "ffmpeg"
FFPROBE = shutil.which("ffprobe") or "ffprobe"
CHUNK = 1 << 20


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(CHUNK), b""):
            digest.update(block)
    return digest.hexdigest()


def tags(path: Path) -> dict[str, str]:
    out = subprocess.run(
        [FFPROBE, "-v", "error", "-show_entries", "format_tags", "-of", "json", str(path)],
        check=True,
        capture_output=True,
    ).stdout
    found = json.loads(out.decode("utf-8")).get("format", {}).get("tags", {})
    return {k.lower(): v for k, v in found.items()}


def output_name(source: Path) -> str:
    """`01 Scalpel.opus` from the track and title tags, else from the file name."""
    found = tags(source)
    track = found.get("track", "").split("/")[0].strip()
    title = found.get("title", "").strip()
    stem = source.stem
    match = re.match(r"^(\d+)[ _.-]+(.*)$", stem)
    if not track and match:
        track = match.group(1)
    if not title and match:
        title = match.group(2).replace("_", " ").strip()
    if not track.isdigit() or not title:
        raise SystemExit(f"{source.name}: no track number and title to name it by")
    # Characters Windows will not hold in a file name.
    title = re.sub(r'[<>:"/\\|?*]', "", title)
    return f"{int(track):02d} {title}.opus"


def ogg_opus_length(path: Path) -> tuple[int, int]:
    """(pre-skip, frames played) read from the Ogg pages: the last granule less
    the pre-skip, exactly as `mercs_audio::ogg::OpusStream::samples` reads it."""
    data = path.read_bytes()
    at = 0
    pre_skip = None
    granule = 0
    while at + 27 <= len(data):
        if data[at : at + 4] != b"OggS":
            raise SystemExit(f"{path.name}: lost Ogg sync at byte {at}")
        page_granule = struct.unpack_from("<q", data, at + 6)[0]
        segments = data[at + 26]
        table = data[at + 27 : at + 27 + segments]
        body = at + 27 + segments
        size = sum(table)
        if pre_skip is None and data[body : body + 8] == b"OpusHead":
            pre_skip = struct.unpack_from("<H", data, body + 10)[0]
        if page_granule >= 0:
            granule = max(granule, page_granule)
        at = body + size
    if pre_skip is None:
        raise SystemExit(f"{path.name}: no OpusHead")
    return pre_skip, granule - pre_skip


def decode(path: Path):
    """A pipe of 48 kHz stereo f32 PCM from ffmpeg's own decode."""
    return subprocess.Popen(
        [
            FFMPEG, "-v", "error", "-i", str(path), "-map", "0:a:0",
            "-f", "f32le", "-acodec", "pcm_f32le", "-ar", "48000", "-ac", "2", "-",
        ],
        stdout=subprocess.PIPE,
    )


def compare(source: Path, remux: Path, frames: int) -> dict:
    """Decode both, compare every sample of the first `frames` frames, and count
    what the source decode carries past them."""
    want = frames * 8
    a = decode(source)
    b = decode(remux)
    compared = 0
    first_difference = None
    try:
        while compared < want:
            take = min(CHUNK, want - compared)
            x = a.stdout.read(take)
            y = b.stdout.read(take)
            if len(y) < take:
                raise SystemExit(
                    f"{remux.name}: the remux decodes {(compared + len(y)) // 8} frames, "
                    f"short of the {frames} its pages declare"
                )
            if len(x) < take:
                raise SystemExit(
                    f"{source.name}: the source decodes {(compared + len(x)) // 8} frames, "
                    f"short of the remux's {frames}"
                )
            if x != y and first_difference is None:
                for i in range(0, take, 4):
                    if x[i : i + 4] != y[i : i + 4]:
                        first_difference = (compared + i) // 8
                        break
            compared += take
        source_tail = 0
        while True:
            block = a.stdout.read(CHUNK)
            if not block:
                break
            source_tail += len(block)
        remux_tail = 0
        while True:
            block = b.stdout.read(CHUNK)
            if not block:
                break
            remux_tail += len(block)
    finally:
        a.stdout.close()
        b.stdout.close()
        a.wait()
        b.wait()
    if a.returncode != 0 or b.returncode != 0:
        raise SystemExit(f"{source.name}: ffmpeg failed to decode ({a.returncode}, {b.returncode})")
    if first_difference is not None:
        raise SystemExit(f"{remux.name}: differs from the source at frame {first_difference}")
    return {
        "frames_compared": frames,
        "identical": True,
        "source_decodes_past_by": source_tail // 8,
        "remux_decodes_past_by": remux_tail // 8,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--manifest", type=Path)
    parser.add_argument(
        "--control",
        action="store_true",
        help="also compare the first source with the second remux, which must be refused",
    )
    args = parser.parse_args()
    sources = sorted(p for p in args.source.iterdir() if p.suffix.lower() == ".m4a")
    if not sources:
        print(f"no .m4a in {args.source}", file=sys.stderr)
        return 1
    args.output.mkdir(parents=True, exist_ok=True)
    report = []
    with tempfile.TemporaryDirectory(prefix="remux-") as scratch:
        for source in sources:
            before = sha256(source)
            name = output_name(source)
            staged = Path(scratch) / f"{len(report):02d}.opus"
            subprocess.run(
                [
                    FFMPEG, "-v", "error", "-y", "-i", str(source),
                    "-map", "0:a", "-c:a", "copy", "-map_metadata", "0", str(staged),
                ],
                check=True,
            )
            pre_skip, frames = ogg_opus_length(staged)
            check = compare(source, staged, frames)
            if sha256(source) != before:
                raise SystemExit(f"{source.name}: the source changed while it was read")
            target = args.output / name
            shutil.copyfile(staged, target)
            entry = {
                "source": source.name,
                "source_sha256": before,
                "file": name,
                "sha256": sha256(target),
                "bytes": target.stat().st_size,
                "pre_skip": pre_skip,
                "frames": frames,
                "seconds": round(frames / 48000, 3),
                **check,
            }
            report.append(entry)
            print(
                f"{name}: {frames} frames ({frames / 48000:.2f} s) identical; "
                f"the source decodes {check['source_decodes_past_by']} frames past"
            )
    if args.control and len(report) >= 2:
        # The check must be able to fail: the first source against the second
        # remux is a pair that must differ.
        first = args.source / report[0]["source"]
        second = args.output / report[1]["file"]
        try:
            compare(first, second, min(report[0]["frames"], report[1]["frames"]))
        except SystemExit as refusal:
            print(f"control: {first.name} against {second.name} refused, as it must: {refusal}")
        else:
            print(f"control: {first.name} against {second.name} PASSED, so the check is blind")
            return 1
    if args.manifest:
        args.manifest.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    total = sum(e["bytes"] for e in report)
    print(f"{len(report)} tracks, {total} bytes, every one sample-identical to its source")
    return 0


if __name__ == "__main__":
    sys.exit(main())

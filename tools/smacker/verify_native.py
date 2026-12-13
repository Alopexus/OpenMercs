"""Local libsmacker/FFmpeg parity. No originals or decoded media are published."""
import argparse
import hashlib
import json
import struct
import subprocess
import threading
from pathlib import Path
from PIL import Image


def exact(stream, size):
    data = stream.read(size)
    if len(data) != size:
        raise ValueError(f"Truncated helper/reference: {len(data)}/{size}")
    return data


def verify(helper, path):
    data = path.read_bytes()
    process = subprocess.Popen([str(helper)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    def feed():
        try:
            process.stdin.write(struct.pack('<I', len(data)) + data)
            process.stdin.close()
        except BrokenPipeError:
            pass
    threading.Thread(target=feed, daemon=True).start()
    reference = subprocess.Popen(['ffmpeg', '-v', 'error', '-i', str(path), '-map', '0:v:0', '-vsync', '0', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    try:
        if exact(process.stdout, 4) != b'OMV1':
            raise ValueError('Invalid helper header')
        width, height, frames, micros, scale = struct.unpack('<5I', exact(process.stdout, 20))
        tracks = [struct.unpack('<3I', exact(process.stdout, 12)) for _ in range(7)]
        audio = [bytearray() for _ in range(7)]
        video_hash = hashlib.sha256()
        changed_frames = 0
        changed_bytes = 0
        maximum = 0
        for frame in range(frames):
            palette = exact(process.stdout, 768)
            indices = exact(process.stdout, width * height)
            image = Image.frombytes('P', (width, height), indices)
            image.putpalette(palette)
            rgb = image.convert('RGB').tobytes()
            expected = exact(reference.stdout, width * height * 3)
            video_hash.update(rgb)
            if rgb != expected:
                changed_frames += 1
                differences = [abs(a-b) for a,b in zip(rgb,expected) if a != b]
                changed_bytes += len(differences)
                maximum = max(maximum, max(differences))
            for track in audio:
                size, = struct.unpack('<I', exact(process.stdout, 4))
                track.extend(exact(process.stdout, size))
        if process.stdout.read(1) or reference.stdout.read(1):
            raise ValueError('Extra undeclared frame output')
        if process.wait(timeout=5) or reference.wait(timeout=5):
            raise ValueError('Decoder exited unsuccessfully')
        audio_rows = []
        stream = 0
        for track, (rate, channels, depth) in enumerate(tracks):
            if not rate:
                continue
            fmt = 'u8' if depth == 8 else 's16le'
            decoded = subprocess.run(['ffmpeg', '-v', 'error', '-i', str(path), '-map', f'0:a:{stream}', '-f', fmt, '-acodec', f'pcm_{fmt}', '-'], capture_output=True, check=True, timeout=30).stdout
            stream += 1
            audio_rows.append(dict(track=track, rate=rate, channels=channels, depth=depth, bytes=len(audio[track]), equal=decoded == audio[track], sha256=hashlib.sha256(audio[track]).hexdigest()))
        return dict(file=path.name, frames=frames, micros=micros, scale=scale, video_sha256=video_hash.hexdigest(), changed_frames=changed_frames, changed_bytes=changed_bytes, max_channel_difference=maximum, audio=audio_rows)
    finally:
        for child in (process, reference):
            if child.poll() is None:
                child.kill()
            child.wait()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('helper', type=Path)
    parser.add_argument('source', type=Path)
    parser.add_argument('--output', type=Path, default=Path('out/m7-parity.json'))
    parser.add_argument('--select', default='*')
    args = parser.parse_args()
    rows = []
    for path in sorted(args.source.glob(args.select)):
        if path.suffix.lower() != '.smk':
            continue
        row = verify(args.helper.resolve(), path)
        rows.append(row)
        print(json.dumps(row), flush=True)
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(rows, indent=2), encoding='utf-8')
    return int(any(r['changed_frames'] or any(not a['equal'] for a in r['audio']) for r in rows))


if __name__ == '__main__':
    raise SystemExit(main())

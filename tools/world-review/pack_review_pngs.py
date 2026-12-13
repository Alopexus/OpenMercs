"""Losslessly pack completed evidence PNGs, retaining RGBA and file hashes."""
import argparse
import hashlib
import json
from pathlib import Path
from PIL import Image


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root', type=Path, action='append', required=True)
    p.add_argument('--manifest', type=Path, required=True)
    args = p.parse_args()
    if args.manifest.exists():
        raise ValueError('Use a fresh manifest')
    records = []
    saved = 0
    for folder in args.root:
        for path in sorted(folder.rglob('*.png')):
            before = path.read_bytes()
            with Image.open(path) as source:
                original = source.convert('RGBA')
            raw_hash = hashlib.sha256(original.tobytes()).hexdigest()
            temp = path.with_suffix('.packing.png')
            if temp.exists():
                raise ValueError(f'Temporary file already exists: {temp}')
            original.save(temp, optimize=True)
            with Image.open(temp) as packed:
                if packed.size != original.size or hashlib.sha256(packed.convert('RGBA').tobytes()).hexdigest() != raw_hash:
                    raise AssertionError(f'Packing changed pixels: {path}')
            if temp.stat().st_size < len(before):
                temp.replace(path)
            else:
                temp.unlink()
            after = path.read_bytes()
            saved += len(before) - len(after)
            records.append({'path': str(path.resolve()), 'old_file_sha256': hashlib.sha256(before).hexdigest(),
                            'new_file_sha256': hashlib.sha256(after).hexdigest(), 'rgba_sha256': raw_hash,
                            'before_bytes': len(before), 'after_bytes': len(after)})
        args.manifest.write_text(json.dumps({'saved_bytes': saved, 'images': records}, indent=2), encoding='utf-8')
        print(f'{folder.name}: cumulative {len(records)} PNGs, {saved / 1024**3:.2f} GiB saved', flush=True)


if __name__ == '__main__':
    main()

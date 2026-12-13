"""Side-by-side sheets and RGB counts for capture_sky_modern.py's runs.

For each scene and view in a capture folder, puts the chosen frame of each
sky variant side by side (labelled, half size), and counts the RGB pixel
positions that differ from the first variant (RGB only: an opaque alpha
would hide every difference). Writes sheet-<scene>-<view>.png and
rgb.json into the output folder.

  python tools/world-review/sky_modern_sheet.py --runs <capture folder> \
      --output <folder> --variants original modern march [--frame client-Chase-hardware.png]
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw


def rgb(path):
    return Image.open(path).convert('RGB')


def changed(a, b):
    """RGB pixel positions where any channel differs."""
    diff = np.asarray(ImageChops.difference(a, b))
    return int(np.count_nonzero(diff.max(axis=2)))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--runs', type=Path, nargs='+', required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--variants', nargs='+', required=True)
    p.add_argument('--frame', default='client-Chase-hardware.png')
    p.add_argument('--suffix', default='-reliefoff-gpu')
    p.add_argument('--scale', type=float, default=0.5)
    a = p.parse_args()
    a.output.mkdir(parents=True, exist_ok=True)
    groups = {}
    for run in sorted(r for folder in a.runs for r in folder.iterdir()):
        if not run.is_dir() or not run.name.endswith(a.suffix):
            continue
        stem = run.name[: -len(a.suffix)]
        scene, view, variant = stem.split('-', 2)
        groups.setdefault((scene, view), {})[variant] = run
    report = []
    for (scene, view), runs in sorted(groups.items()):
        present = [v for v in a.variants if v in runs and (runs[v] / a.frame).is_file()]
        if not present:
            continue
        images = [rgb(runs[v] / a.frame) for v in present]
        w, h = images[0].size
        tw, th = int(w * a.scale), int(h * a.scale)
        sheet = Image.new('RGB', (tw * len(images), th + 28), (24, 24, 24))
        draw = ImageDraw.Draw(sheet)
        entry = dict(scene=scene, view=view, frame=a.frame, variants={})
        for i, (variant, image) in enumerate(zip(present, images)):
            sheet.paste(image.resize((tw, th), Image.LANCZOS), (i * tw, 28))
            count = 0 if i == 0 else changed(images[0], image)
            entry['variants'][variant] = dict(directory=str(runs[variant]), changed_rgb_vs_first=count)
            draw.text((i * tw + 8, 6), f'{scene} {view}: {variant}' + ('' if i == 0 else f'  ({count} px differ)'),
                      fill=(240, 240, 240))
        out = a.output / f'sheet-{scene}-{view}.png'
        sheet.save(out)
        entry['sheet'] = str(out)
        report.append(entry)
        print(out, {k: v['changed_rgb_vs_first'] for k, v in entry['variants'].items()})
    (a.output / 'rgb.json').write_text(json.dumps(report, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()

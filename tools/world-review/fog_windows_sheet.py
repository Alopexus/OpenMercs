"""Side-by-side sheets and RGB counts for capture_fog_windows.py's runs.

Groups the runs in one or more capture folders by everything but the
variant, and for each group puts the chosen frame of each variant side by
side (labelled, scaled), counting the RGB pixel positions that differ from
the first variant (RGB only: an opaque alpha would hide every difference).
Writes sheet-<group>.png and rgb.json into the output folder.

  python tools/world-review/fog_windows_sheet.py --runs <folder> [<folder>...] \
      --output <folder> --variants base linear smooth haze \
      [--frame client-Chase-hardware.png] [--crop x0,y0,x1,y1]
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw


def changed(a, b):
    diff = np.asarray(ImageChops.difference(a, b))
    return int(np.count_nonzero(diff.max(axis=2)))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--runs', type=Path, nargs='+', required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--variants', nargs='+', required=True)
    p.add_argument('--frame', default='client-Chase-hardware.png')
    p.add_argument('--scale', type=float, default=0.5)
    p.add_argument('--crop', default='')
    a = p.parse_args()
    a.output.mkdir(parents=True, exist_ok=True)
    groups = {}
    for folder in a.runs:
        for launch in sorted(folder.glob('*/launch.json')):
            plan = json.loads(launch.read_text(encoding='utf-8'))
            key = (plan['scene'], plan['view'], plan['space'], plan['relief'], plan['sky'],
                   plan['renderer'])
            groups.setdefault(key, {})[plan['variant']] = launch.parent
    report = {}
    for key, runs in sorted(groups.items()):
        present = [v for v in a.variants if v in runs and (runs[v] / a.frame).is_file()]
        if len(present) < 2:
            continue
        images = [Image.open(runs[v] / a.frame).convert('RGB') for v in present]
        if a.crop:
            box = tuple(int(x) for x in a.crop.split(','))
            images = [im.crop(box) for im in images]
        w, h = (int(images[0].width * a.scale), int(images[0].height * a.scale))
        sheet = Image.new('RGB', (w * len(images), h + 28), (16, 16, 16))
        draw = ImageDraw.Draw(sheet)
        name = '-'.join(key)
        counts = {}
        for i, (variant, image) in enumerate(zip(present, images)):
            sheet.paste(image.resize((w, h), Image.LANCZOS), (i * w, 28))
            counts[variant] = changed(images[0], image)
            draw.text((i * w + 8, 8), f'{variant}  ({counts[variant]} px differ from {present[0]})',
                      fill=(240, 240, 240))
        sheet.save(a.output / f'sheet-{name}.png')
        report[name] = dict(frame=a.frame, runs={v: str(runs[v]) for v in present}, rgb_changed=counts)
        print(name, counts)
    (a.output / 'rgb.json').write_text(json.dumps(report, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()

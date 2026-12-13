"""One sheet a job from `world_terrain_clay.py`'s renders: a row a column of
the job (the original, as flown, each variant), its views side by side.

    python tools/remake/world_terrain_clay_sheet.py <concept folder> <clay folder> [<width of one view>]

Writes `<clay folder>/sheet-<job>.png` (and a .jpg beside it for a phone).
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def font(size):
    for name in ('segoeui.ttf', 'arial.ttf'):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            pass
    return ImageFont.load_default()


def main():
    src, clay = Path(sys.argv[1]), Path(sys.argv[2])
    width = int(sys.argv[3]) if len(sys.argv) > 3 else 900
    jobs = json.loads((src / 'jobs.json').read_text(encoding='utf-8'))
    rows = json.loads((clay / 'renders.json').read_text(encoding='utf-8'))
    for job, spec in jobs.items():
        mine = [r for r in rows if r['job'] == job]
        views = []
        for r in mine:
            if r['view'] not in views:
                views.append(r['view'])
        labels = [c[0] for c in spec['columns']]
        first = Image.open(clay / mine[0]['file'])
        height = round(first.height * width / first.width)
        band, pad, head = 44, 8, 60
        sheet = Image.new('RGB', (pad + len(views) * (width + pad), head + len(labels) * (band + height + pad)),
                          (24, 24, 24))
        draw = ImageDraw.Draw(sheet)
        draw.text((pad, 12), spec.get('title', job), fill=(235, 235, 235), font=font(30))
        y = head
        for label in labels:
            draw.text((pad, y + 6), label, fill=(255, 214, 120), font=font(26))
            y += band
            for k, view in enumerate(views):
                r = next(r for r in mine if r['label'] == label and r['view'] == view)
                im = Image.open(clay / r['file']).convert('RGB').resize((width, height), Image.LANCZOS)
                sheet.paste(im, (pad + k * (width + pad), y))
            y += height + pad
        sheet.save(clay / f'sheet-{job}.png')
        sheet.save(clay / f'sheet-{job}.jpg', quality=88)
        print(clay / f'sheet-{job}.png', sheet.size)


if __name__ == '__main__':
    main()

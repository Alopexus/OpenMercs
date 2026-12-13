"""Render T6 world-family sheets using the real texture generator and census.

Actor-only recipes are excluded by actual placement use, not family name.
The tool's synthetic lighting panels are material previews; runtime windows
and reflections must be judged in the separately captured client images.
"""
import argparse
import csv
import hashlib
import html
import json
import os
from pathlib import Path
import subprocess

from PIL import Image

WORLD_USES = {'ground', 'terrain', 'structure', 'face-set', 'other-world', 'destroyed'}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_index(folder):
    manifest = json.loads((folder / 'manifest.json').read_text(encoding='utf-8'))
    sections = []
    for run in manifest['runs']:
        if not run.get('verified'):
            continue
        family = run['family']
        report = json.loads((folder / family / 'remake.json').read_text(encoding='utf-8'))
        overview = ''.join(f'<a href="{family}/sheets/{path.name}"><img loading="lazy" src="{family}/sheets/{path.name}" alt="{family}: original left, remake right"></a>'
                           for path in sorted((folder / family / 'sheets').glob('overview_*.png')))
        links = ' '.join(f'<a class="tile" href="{family}/{html.escape(row["sheet"])}">{html.escape(row["name"])}</a>' for row in report['textures'])
        sections.append(f'<section id="{family}"><h2>{family} · {run["count"]} textures</h2>{overview}<details><summary>Full material sheets</summary><div class="links">{links}</div></details></section>')
    page = '''<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>World texture families · Wave 3</title><style>
    body{margin:0 auto;max-width:1440px;padding:32px;background:#14191f;color:#e5eaf0;font:17px/1.6 system-ui}h1{line-height:1.15}a{color:#91dacf}img{width:100%;height:auto;border-radius:6px}section{margin-top:48px}details{padding:16px;background:#202833}.links{display:flex;flex-wrap:wrap;gap:8px;margin-top:16px}.tile{padding:4px 10px;border:1px solid #586473;border-radius:4px}p{max-width:900px}.note{color:#bac6d1}
    </style><h1>World texture families</h1><p>Original on the left, remade on the right. Open an overview for full resolution, or choose an individual material sheet below it. These are candidates for your judgement; the remade appearance has not been approved.</p>'''
    page += f'<p class="note">Generated at {manifest["size"]}², the lower texture tier. Only recipes used by actual world placements are included. Shared world/actor images are shown for their world use; archive actors retain original textures. Sky comparisons are a separate renderer review.</p>'
    page += '<p class="note">Individual sheets include synthetic material lighting previews. They do not reproduce the runtime window reflections or authored night lighting; judge those in the captured mission comparisons.</p>'
    page += '<p><a href="manifest.json">Selection, source hashes and lossless pixel checks</a></p>'
    (folder / 'index.html').write_text(page + ''.join(sections) + '</html>', encoding='utf-8')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--tool', type=Path, required=True)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--recipes', type=Path, required=True)
    p.add_argument('--census', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--families', default='ground,paved,metal-panel,signage,facade')
    p.add_argument('--size', type=int, default=1024)
    args = p.parse_args()
    families = args.families.split(',')
    with args.census.open(encoding='utf-8-sig', newline='') as stream:
        rows = list(csv.DictReader(stream))
    keys = {r['pixel_hash'] for r in rows if any(
        part.split(':', 1)[0] in WORLD_USES for part in r['uses'].split(';'))}
    selected = {}
    excluded = []
    for path in sorted(args.recipes.rglob('*.json')):
        recipe = json.loads(path.read_text(encoding='utf-8-sig'))
        record = {'name': recipe['names'][0], 'key': recipe['key'],
                  'family': recipe['family'], 'recipe_sha256': sha(path)}
        if recipe['key'] in keys:
            selected.setdefault(recipe['family'], []).append(record)
        else:
            excluded.append(record)
    if any(not selected.get(family) for family in families):
        raise ValueError('Requested family has no actual world recipes')
    args.out.mkdir(parents=True, exist_ok=False)
    manifest = {'tool': str(args.tool.resolve()), 'tool_sha256': sha(args.tool),
                'census': str(args.census), 'census_sha256': sha(args.census),
                'archive_sha256': sha(args.archive), 'size': args.size,
                'selected': selected, 'excluded_nonworld': excluded, 'runs': [],
                'note': 'Synthetic lighting previews, not runtime window/reflection evidence. Generation durations are not performance figures.'}
    def save():
        (args.out / 'manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    save()
    for family in families:
        folder = args.out / family
        env = {k:v for k,v in os.environ.items() if not k.upper().startswith('MERCS_')}
        env.update(MERCS_TEXGEN_SIZE=str(args.size), MERCS_TEXGEN_RECIPES=str(args.recipes.resolve()),
                   MERCS_TEXGEN_ONLY=','.join(r['name'] for r in selected[family]))
        command = [str(args.tool.resolve()), 'texture-remake', str(args.archive.resolve()), str(folder.resolve())]
        record = {'family': family, 'command': command, 'environment': {k:v for k,v in env.items() if k.startswith('MERCS_')}}
        manifest['runs'].append(record)
        save()
        with (args.out / (family + '.log')).open('w', encoding='utf-8') as log:
            process = subprocess.run(command, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=3600)
        record['exit'] = process.returncode
        save()
        if process.returncode:
            raise RuntimeError(f'{family}: generator failed; see retained log')
        generated = json.loads((folder / 'remake.json').read_text(encoding='utf-8'))
        expected = {r['key'] for r in selected[family]}
        if {r['key'] for r in generated['textures']} != expected:
            raise AssertionError('Generated review keys differ from selected world recipes')
        pixels = []
        for path in sorted(folder.rglob('*.png')):
            with Image.open(path) as source:
                original = source.convert('RGBA')
                digest = hashlib.sha256(original.tobytes()).hexdigest()
                original.save(path, optimize=True)
            with Image.open(path) as packed:
                if hashlib.sha256(packed.convert('RGBA').tobytes()).hexdigest() != digest:
                    raise AssertionError(f'Lossless packing changed pixels: {path}')
            pixels.append({'path': str(path.relative_to(args.out)), 'rgba_sha256': digest})
        record.update(count=generated['count'], pixels=pixels, verified=True)
        save()
        print(f'{family}: {generated["count"]} world recipes; sheets verified', flush=True)
    write_index(args.out)


if __name__ == '__main__':
    main()

"""A dolly past the distant spires (N17): parallax as a frame sequence.

Runs `--probe shading-review <scene>` twice per sky variant. The first run
reads where the scene's player Mech stands (the overview view's eye, 120 m
over the spawn). The second renders `--frames` fixed cameras
(`MERCS_REVIEW_VIEWS`), a Mech's eye 8 m up sliding `--span` metres across
the line of sight, all looking the same way (`--azimuth` degrees from the
heading the overview faces, `--pitch` degrees up), so the painted range
(which follows the eye) stands still and real geometry shifts against it.
Every lever is pinned as capture_sky_modern.py pins it; one client at a
time, each under a timeout. Writes the frames, a GIF and launch.json into a
fresh folder per variant.

  python tools/world-review/dolly_sky.py --client <exe> --archive <MW2.PRJ> \
      --mech-root <assets/remake> --output <fresh folder> --scenes sig2scn1 \
      --skies modern painted --fog n11
"""
import argparse
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
from capture_sky_modern import TIMEOUT, VARIANTS, base_env, digest, wait_for_gpu  # noqa: E402

VIEW_LINE = re.compile(r'shading review: .*shading-overview\.png from \((-?\d+), (-?\d+), (-?\d+)\) '
                       r'at \((-?\d+), (-?\d+), (-?\d+)\)')


def run(a, scene, sky, out, views=None):
    env, _, _ = base_env(a, scene, 'sun')
    env.pop('MERCS_FREE_LOOK')
    env.pop('MERCS_SELFTEST_FREE')
    env.update(VARIANTS[sky])
    env['MERCS_RENDER_OUT'] = str(out)
    env['MERCS_LOG'] = str(out / 'client.log')
    if views:
        env['MERCS_REVIEW_VIEWS'] = views
    args = ['--probe', 'shading-review', scene, '--mech', 'catapult']
    plan = dict(client=str(a.client), sha256=digest(a.client), arguments=args, environment=env,
                timeout_seconds=a.timeout, scene=scene, sky=sky)
    out.mkdir(parents=True)
    (out / 'launch.json').write_text(json.dumps(plan, indent=2), encoding='utf-8')
    child = {k: v for k, v in os.environ.items() if not k.upper().startswith('MERCS_')}
    child.update(env)
    wait_for_gpu()
    with (out / 'stdout.log').open('wb') as log, (out / 'stderr.log').open('wb') as err:
        result = subprocess.run([TIMEOUT, str(a.timeout), str(a.client), *args],
                                cwd=a.client.parent, env=child, stdout=log, stderr=err)
    logs = '\n'.join(f.read_text(encoding='utf-8-sig', errors='replace') for f in out.glob('*.log'))
    return result.returncode, logs


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--client', type=Path, required=True)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--mech-root', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--scenes', nargs='+', required=True)
    p.add_argument('--skies', nargs='+', default=['modern', 'painted'])
    p.add_argument('--frames', type=int, default=16)
    p.add_argument('--span', type=float, default=2000.0, help='metres slid across the view')
    p.add_argument('--azimuth', type=float, default=0.0)
    p.add_argument('--pitch', type=float, default=6.0)
    p.add_argument('--relief', choices=['off', '1'], default='off')
    p.add_argument('--fog', default='n11')
    p.add_argument('--timeout', type=int, default=900)
    a = p.parse_args()
    a.renderer, a.seconds = 'gpu', 1
    for scene in a.scenes:
        for sky in a.skies:
            name = f'{scene}-dolly-{sky}-relief{a.relief}'
            folder = a.output / name
            assert not folder.exists(), f'fresh output only: {folder}'
            code, logs = run(a, scene, sky, folder / 'find')
            m = VIEW_LINE.search(logs)
            if code != 0 or not m:
                print('FAIL', name, 'no overview view', code, flush=True)
                continue
            ex, ey, ez, tx, ty, tz = (float(v) for v in m.groups())
            me = (ex, ey - 12_000.0, ez)
            heading = math.atan2(tx - ex, tz - ez) + math.radians(a.azimuth)
            look = (math.sin(heading), math.cos(heading))
            across = (look[1], -look[0])
            entries = []
            for k in range(a.frames):
                s = (k / max(a.frames - 1, 1) - 0.5) * a.span * 100.0
                eye = (me[0] + across[0] * s, me[1] + 800.0, me[2] + across[1] * s)
                far = 4_000_000.0
                target = (eye[0] + look[0] * far, eye[1] + far * math.tan(math.radians(a.pitch)),
                          eye[2] + look[1] * far)
                entries.append(f'dolly-{k:02d}:' + ','.join(f'{v:.0f}' for v in (*eye, *target)))
            code, logs = run(a, scene, sky, folder / 'frames', ';'.join(entries))
            frames = sorted((folder / 'frames').glob('shading-dolly-*.png'))
            problems = []
            if code != 0:
                problems.append(f'exit {code}')
            if len(frames) != a.frames:
                problems.append(f'{len(frames)} frames')
            if re.search(r'reported an error|panicked at|will not draw', logs, re.I):
                problems.append('renderer error text')
            if VARIANTS[sky].get('MERCS_SKY') == 'modern' and 'sky: modern terms' not in logs:
                problems.append('modern sky never drew')
            if frames:
                images = [Image.open(f).convert('RGB').resize((960, 540), Image.LANCZOS) for f in frames]
                images[0].save(folder / f'{name}.gif', save_all=True, append_images=images[1:],
                               duration=250, loop=0)
            record = dict(name=name, frames=len(frames), problems=problems, span_m=a.span,
                          azimuth=a.azimuth, pitch=a.pitch, views=entries,
                          spires=[x for x in logs.splitlines() if 'distant spires' in x][:2])
            (folder / 'activation.json').write_text(json.dumps(record, indent=2), encoding='utf-8')
            print('FAIL' if problems else 'PASS', name, len(frames), problems, flush=True)


if __name__ == '__main__':
    main()

"""Motion clips of the modern sky (N13) against the original's.

Runs `--probe shading-review <scene>` with MERCS_REVIEW_CLIP, so one fixed
camera (a Mech's eye, `along-right` or `along-left`) is rendered again and
again as the mission steps, with every lever pinned as capture_sky_modern.py
pins them and only the sky variant changed. Writes the probe's PNGs, a
half-size animated GIF of the clip, and launch.json, into a fresh folder.

  python tools/world-review/clip_sky_modern.py --client <exe> --archive <MW2.PRJ> \
      --mech-root <assets/remake> --output <fresh folder> --scenes sig2scn1 \
      --skies original modern march --frames 24 --ticks 60
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
from capture_sky_modern import TIMEOUT, VARIANTS, base_env, digest, wait_for_gpu  # noqa: E402


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--client', type=Path, required=True)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--mech-root', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--scenes', nargs='+', required=True)
    p.add_argument('--skies', nargs='+', default=['original', 'modern'])
    p.add_argument('--view', default='along-right')
    p.add_argument('--frames', type=int, default=24)
    p.add_argument('--ticks', type=int, default=60)
    p.add_argument('--relief', choices=['off', '1'], default='off')
    p.add_argument('--timeout', type=int, default=900)
    a = p.parse_args()
    a.renderer, a.seconds = 'gpu', 1
    for scene in a.scenes:
        for sky in a.skies:
            env, _, _ = base_env(a, scene, 'sun')
            env.pop('MERCS_FREE_LOOK')
            env.pop('MERCS_SELFTEST_FREE')
            env.update(VARIANTS[sky])
            name = f'{scene}-clip-{a.view}-{sky}-relief{a.relief}'
            out = a.output / name
            assert not out.exists(), f'fresh output only: {out}'
            out.mkdir(parents=True)
            env['MERCS_RENDER_OUT'] = str(out)
            env['MERCS_LOG'] = str(out / 'client.log')
            env['MERCS_REVIEW_CLIP'] = f'{a.view},{a.frames},{a.ticks}'
            args = ['--probe', 'shading-review', scene, '--mech', 'catapult']
            plan = dict(client=str(a.client), sha256=digest(a.client), arguments=args, environment=env,
                        timeout_seconds=a.timeout, scene=scene, sky=sky,
                        clip=dict(view=a.view, frames=a.frames, ticks_apart=a.ticks,
                                  simulated_seconds=a.frames * a.ticks / 181.0))
            (out / 'launch.json').write_text(json.dumps(plan, indent=2), encoding='utf-8')
            child = {k: v for k, v in os.environ.items() if not k.upper().startswith('MERCS_')}
            child.update(env)
            wait_for_gpu()
            with (out / 'stdout.log').open('wb') as log, (out / 'stderr.log').open('wb') as err:
                result = subprocess.run([TIMEOUT, str(a.timeout), str(a.client), *args],
                                        cwd=a.client.parent, env=child, stdout=log, stderr=err)
            logs = '\n'.join(f.read_text(encoding='utf-8-sig', errors='replace') for f in out.glob('*.log'))
            frames = sorted(out.glob(f'shading-clip-{a.view}-*.png'))
            problems = []
            if result.returncode != 0:
                problems.append(f'exit {result.returncode}')
            if len(frames) != a.frames:
                problems.append(f'{len(frames)} clip frames')
            if re.search(r'reported an error|panicked at|will not draw the (remade|modern) sky', logs, re.I):
                problems.append('renderer error text')
            # The probe flies the scene's own player Mech (it takes no
            # --mech), so the clip records which Mechs drew from packages
            # rather than requiring the Catapult.
            packaged = sorted(set(re.findall(r'remake: (\w+) drawn from its package', logs)))
            if env.get('MERCS_SKY') == 'modern' and 'sky: modern terms' not in logs:
                problems.append('modern sky never drew')
            if frames:
                images = [Image.open(f).convert('RGB').resize((960, 540), Image.LANCZOS) for f in frames]
                images[0].save(out / f'{name}.gif', save_all=True, append_images=images[1:],
                               duration=int(1000 * a.ticks / 181.0), loop=0)
            player = re.search(r'Player Mech (\w+)', logs)
            record = dict(name=name, frames=len(frames), problems=problems, packaged=packaged,
                          player=player.group(1) if player else None)
            (out / 'activation.json').write_text(json.dumps(record, indent=2), encoding='utf-8')
            print('FAIL' if problems else 'PASS', name, len(frames), problems,
                  'player', record['player'], 'packaged', packaged, flush=True)


if __name__ == '__main__':
    main()

"""Matched captures for N11 (Enhanced fog to 1.25 km, night window tints).

Runs the real client's --selftest once per (scene, variant, light space,
ground detail, sky, renderer, view), with every MERCS lever pinned and
inherited MERCS values cleared, so two runs that differ in one lever differ
only in it. Writes each run's launch.json, logs and PNGs into a fresh output
folder and checks each log for the package, the fog line, the window line
and renderer errors. One client at a time; every run under a timeout.

  python tools/world-review/capture_fog_windows.py --client <exe> \
      --archive <MW2.PRJ> --mech-root <assets/remake> --output <fresh folder> \
      --scenes sig2scn1 --variants base smooth --spaces srgb linear --relief off 20

Variants:
  base     wave 3's look: MERCS_FOG_TUNING=1.5, MERCS_FOG_CURVE=linear,
           MERCS_WINDOW_TINTS=warm, MERCS_FOG_FAR=record (the lever-off
           control; an older client ignores the new levers, so the same
           variant drives it)
  far750   base with the far raised to the fog (MERCS_FOG_FAR=fog)
  linear   1.25 km, the original's line, mixed tints
  smooth   1.25 km, smoothstep (the default), mixed tints
  haze     1.25 km, ease-out, mixed tints
  default  no N11 lever set at all: what the build does by default
  legacy   MERCS_FOG_TUNING=legacy (500 m, the line)
  nofog    MERCS_FOG=off with smooth's levers (a clear scene must equal it)
  warm     smooth's fog with MERCS_WINDOW_TINTS=warm (the tints' control)
  nearest  base under MERCS_TEXTURE_FILTER=nearest (the must-differ control)
  nearest-smooth  smooth under the nearest filter (Classic: must equal nearest)
  <curve>-d1250   a curve with MERCS_FOG_DISTANCE=125000, which fogs a clear
                  scene on purpose (a night city's windows into the fog)
  smooth-d1250-clear  the same with MERCS_EMISSION_FOG=clear (the control
                  that the fog covers what glows)

Views: chase (the self-test's own frames), horizon (a free look held level
toward the scene's open side, for the fog meeting the sky).
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

from PIL import Image

TIMEOUT = 'C:/Program Files/Git/usr/bin/timeout.exe'

FOG_1_25 = dict(MERCS_FOG_TUNING='2.5', MERCS_FOG_FAR='fog')
WAVE3 = dict(MERCS_FOG_TUNING='1.5', MERCS_FOG_CURVE='linear', MERCS_WINDOW_TINTS='warm',
             MERCS_FOG_FAR='record')
VARIANTS = {
    'base': dict(WAVE3),
    'far750': dict(WAVE3, MERCS_FOG_FAR='fog'),
    'linear': dict(FOG_1_25, MERCS_FOG_CURVE='linear', MERCS_WINDOW_TINTS='mixed'),
    'smooth': dict(FOG_1_25, MERCS_FOG_CURVE='smooth', MERCS_WINDOW_TINTS='mixed'),
    'haze': dict(FOG_1_25, MERCS_FOG_CURVE='haze', MERCS_WINDOW_TINTS='mixed'),
    'default': dict(),
    'legacy': dict(MERCS_FOG_TUNING='legacy', MERCS_FOG_CURVE='linear', MERCS_WINDOW_TINTS='warm'),
    'nofog': dict(FOG_1_25, MERCS_FOG_CURVE='smooth', MERCS_WINDOW_TINTS='mixed', MERCS_FOG='off'),
    'warm': dict(FOG_1_25, MERCS_FOG_CURVE='smooth', MERCS_WINDOW_TINTS='warm'),
    'nearest': dict(WAVE3, MERCS_TEXTURE_FILTER='nearest'),
    # A clear scene fogged on purpose (explicit distance), so a night city's
    # windows can be seen going into the fog under each curve.
    'linear-d1250': dict(FOG_1_25, MERCS_FOG_CURVE='linear', MERCS_WINDOW_TINTS='mixed',
                         MERCS_FOG_DISTANCE='125000'),
    'smooth-d1250': dict(FOG_1_25, MERCS_FOG_CURVE='smooth', MERCS_WINDOW_TINTS='mixed',
                         MERCS_FOG_DISTANCE='125000'),
    'haze-d1250': dict(FOG_1_25, MERCS_FOG_CURVE='haze', MERCS_WINDOW_TINTS='mixed',
                       MERCS_FOG_DISTANCE='125000'),
    'smooth-d1250-clear': dict(FOG_1_25, MERCS_FOG_CURVE='smooth', MERCS_WINDOW_TINTS='mixed',
                               MERCS_FOG_DISTANCE='125000', MERCS_EMISSION_FOG='clear'),
    'nearest-smooth': dict(FOG_1_25, MERCS_FOG_CURVE='smooth', MERCS_WINDOW_TINTS='mixed',
                           MERCS_TEXTURE_FILTER='nearest'),
}
# Free-look yaw (degrees, positive left) and pitch for the horizon view.
HORIZON = {
    'sig2scn1': (0.0, 1.0),
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def clients_running():
    out = subprocess.run(['tasklist', '/FI', 'IMAGENAME eq mercs-client.exe', '/NH'],
                         capture_output=True, text=True).stdout
    return out.lower().count('mercs-client.exe')


def wait_for_gpu(limit=1800):
    waited = 0
    while clients_running() > 0:
        if waited >= limit:
            raise SystemExit('another mercs-client is still running; giving up')
        time.sleep(30)
        waited += 30


def base_env(a, scene, space, relief, sky, renderer, view):
    env = dict(
        MERCS_PRJ=str(a.archive), MERCS_REMAKE=str(a.mech_root), MERCS_MECHS='remade',
        MERCS_WORLD_ASSETS='original', MERCS_WORLD_ASSETS_SHEETS='off',
        MERCS_TEXTURES=a.textures, MERCS_TEXTURES_ACTORS='off', MERCS_TEXTURES_WAIT='1',
        MERCS_TEXTURES_SIZE='1024', MERCS_TEXTURES_BUDGET='3072',
        MERCS_DRESSING='off', MERCS_RELIEF=relief, MERCS_RELIEF_GROUND='on',
        MERCS_RELIEF_RECIPE='2', MERCS_RELIEF_STEEP='5,12', MERCS_SHEET_STEEP='5,12', MERCS_WORLD_RENDERER=renderer,
        MERCS_TEXTURE_MIPS='on', MERCS_TEXTURE_FILTER='linear', MERCS_LIGHT_SPACE=space,
        MERCS_SCENE_LIGHTS='authored', MERCS_LIGHT_EXPOSURE='0', MERCS_EMISSION='on',
        MERCS_EMISSION_FOG='fogged', MERCS_WINDOWS='on', MERCS_RESOLUTION='1920x1080',
        MERCS_SELFTEST_SECONDS='1', MERCS_SELFTEST_EXPLOSION='0,0,-100000',
        MERCS_SELFTEST_LOCK='scanned', MERCS_SELFTEST_DAMAGE='1', MERCS_EIGHT_BIT='off',
        MERCS_WORLD_FAN='faces', MERCS_ENHANCED_HUD='1', MERCS_VIEW_PITCH='centred',
        MERCS_VR='off', MERCS_FOG='world', MERCS_FOG_ALTITUDE='off',
        MERCS_DRAW_DISTANCE='original', MERCS_WORLD_REALIGN='on', MERCS_WORLD_UNBOUND='skip',
        MERCS_TARGET_ANCHOR='origin', MERCS_LIGHT_GATE='mesh', MERCS_LIGHTS='on',
        MERCS_SKY=sky, MERCS_SKY_CLOUDS='layers', MERCS_SKY_WEATHER='auto',
        MERCS_SKY_DISTANT='uplift', MERCS_SKY_WIND='0.25',
    )
    if view == 'horizon':
        yaw, pitch = HORIZON.get(scene, (0.0, 1.0))
        env['MERCS_FREE_LOOK'] = f'{yaw:.1f},{pitch:.1f}'
    return env


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--client', type=Path, required=True)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--mech-root', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--scenes', nargs='+', default=['sig2scn1'])
    p.add_argument('--variants', nargs='+', default=['base', 'smooth'])
    p.add_argument('--spaces', nargs='+', default=['srgb'])
    p.add_argument('--relief', nargs='+', default=['off'])
    p.add_argument('--skies', nargs='+', default=['original'])
    p.add_argument('--renderers', nargs='+', default=['gpu'])
    p.add_argument('--views', nargs='+', default=['chase'])
    p.add_argument('--textures', choices=['original', 'remade'], default='remade')
    p.add_argument('--timeout', type=int, default=600)
    p.add_argument('--label', default='')
    p.add_argument('--extra', nargs='*', default=[],
                   help='KEY=VALUE levers added to every run (e.g. MERCS_SELFTEST_PROFILE=1 for counts)')
    p.add_argument('--sweep', action='store_true',
                   help='run --probe shading-review instead: its 16-frame distance sweep '
                        '(60 m to 2.6 km out from a wall) is the motion evidence for a ramp; '
                        'it flies the scene\'s own Mech, so no Catapult line is required')
    p.add_argument('--dry-run', action='store_true')
    a = p.parse_args()
    assert 1 <= a.timeout <= 900
    assert a.client.is_file() and a.archive.is_file(), 'client and archive'
    assert (a.mech_root / 'catapult/model.glb').is_file(), 'mech root'
    for v in a.variants:
        assert v in VARIANTS, v
    client_hash = digest(a.client)
    results = []
    for scene in a.scenes:
        for view in a.views:
            for sky in a.skies:
                for renderer in a.renderers:
                    for relief in a.relief:
                        for space in a.spaces:
                            for variant in a.variants:
                                env = base_env(a, scene, space, relief, sky, renderer, view)
                                env.update(VARIANTS[variant])
                                env.update(dict(x.split('=', 1) for x in a.extra))
                                name = (f'{scene}-{view}-{variant}-{space}-relief{relief}'
                                        f'-{sky}-{renderer}{a.label}')
                                out = a.output / name
                                env['MERCS_RENDER_OUT'] = str(out)
                                env['MERCS_LOG'] = str(out / 'client.log')
                                args = (['--probe', 'shading-review', scene, '--mech', 'catapult']
                                        if a.sweep else ['--selftest', scene, '--mech', 'catapult'])
                                plan = dict(client=str(a.client), sha256=client_hash, arguments=args,
                                            environment=env, timeout_seconds=a.timeout, scene=scene,
                                            view=view, variant=variant, space=space, relief=relief,
                                            sky=sky, renderer=renderer)
                                if a.dry_run:
                                    print(json.dumps(plan, indent=2))
                                    continue
                                assert not out.exists(), f'fresh output only: {out}'
                                out.mkdir(parents=True)
                                (out / 'launch.json').write_text(json.dumps(plan, indent=2), encoding='utf-8')
                                child = {k: v for k, v in os.environ.items()
                                         if not k.upper().startswith('MERCS_')}
                                child.update(env)
                                wait_for_gpu()
                                with (out / 'stdout.log').open('wb') as log, \
                                        (out / 'stderr.log').open('wb') as err:
                                    result = subprocess.run([TIMEOUT, str(a.timeout), str(a.client), *args],
                                                            cwd=a.client.parent, env=child,
                                                            stdout=log, stderr=err)
                                logs = '\n'.join(f.read_text(encoding='utf-8-sig', errors='replace')
                                                 for f in out.glob('*.log'))
                                problems = []
                                if result.returncode != 0:
                                    problems.append(f'exit {result.returncode}')
                                if re.search(r'reported an error|panicked at|failed while drawing', logs, re.I):
                                    problems.append('renderer error text')
                                if not a.sweep and 'catapult drawn from its package' not in logs:
                                    problems.append('catapult not drawn from its package')
                                pngs = sorted(x.name for x in out.glob('*.png'))
                                if not pngs:
                                    problems.append('no frames')
                                sweep = sorted(out.glob('*sweep*.png'))
                                if a.sweep and sweep:
                                    images = [Image.open(f).convert('RGB').resize((960, 540), Image.LANCZOS)
                                              for f in sweep]
                                    images[0].save(out / f'{name}-sweep.gif', save_all=True,
                                                   append_images=images[1:], duration=500, loop=0)
                                keys = ['fog tuning:', 'reach:', 'fog:', 'window materials:',
                                        'window map:', 'sky: modern terms', 'relief:',
                                        'catapult drawn', 'scene lights:']
                                record = dict(name=name, directory=str(out), scene=scene, view=view,
                                              variant=variant, space=space, relief=relief, sky=sky,
                                              renderer=renderer, returncode=result.returncode,
                                              pngs=len(pngs), problems=problems,
                                              evidence_lines=[x for x in logs.splitlines()
                                                              if any(k in x for k in keys)][:40])
                                (out / 'activation.json').write_text(json.dumps(record, indent=2),
                                                                     encoding='utf-8')
                                results.append(record)
                                print('FAIL' if problems else 'PASS', name, len(pngs), problems, flush=True)
    if not a.dry_run:
        a.output.mkdir(parents=True, exist_ok=True)
        summary = a.output / f'runs{a.label}-{int(time.time())}.json'
        summary.write_text(json.dumps(results, indent=2), encoding='utf-8')
        print('summary', summary)


if __name__ == '__main__':
    main()

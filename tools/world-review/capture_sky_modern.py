"""Matched sky captures for N13's modern-sky prototype (MERCS_SKY=modern).

Runs the real client's --selftest, one run per (scene, view, sky variant),
with every MERCS lever pinned and inherited MERCS values cleared, so two
runs that differ in the sky lever differ only in the sky. Writes each run's
launch.json, logs and PNGs into a fresh output folder, and checks each log
for the package, the sky's activation and renderer errors.

Example (one client at a time; timeout per run):

  python tools/world-review/capture_sky_modern.py --client <exe> \
      --archive <MW2.PRJ> --mech-root <assets/remake> --output <fresh folder> \
      --scenes sig2scn1 gra1scn1 --skies original modern --relief off

Sky variants: original, remade, modern, march (modern with the marched low
layer), storm (modern, MERCS_SKY_WEATHER=storm), taps (modern, sample
counts), taps-march, nodistant (modern, MERCS_SKY_DISTANT=off),
nearest-modern (the Classic fetch with the lever on: must draw the
original's).

N17: modern now draws the weather table and the distant spires (both
pinned on); painted (the spires off: N13's painted range), dome (N13's
look: the dome's sheet alone, spires off), spires-distance (spires fogged by
distance alone), original-band-off and remade-band-off (the horizon band
off: the sky as before N17), nearest-band (Classic's fetch with the band
asked for: must draw the original's). --fog n11 pins N11's integrated fog
(1.25 km, smooth, the far to the fog) instead of wave 3's.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

TIMEOUT = 'C:/Program Files/Git/usr/bin/timeout.exe'

# Opened heading of the player's Mech per scene (degrees, atan2(x, z)), and
# the key light's azimuth: every one of these authors wa=...,D,-1,-1,0, so
# the sun stands at azimuth 90, 45 degrees up.
SCENES = {
    'sig2scn1': (270.0, 'day'),
    'gra1scn1': (180.0, 'dusk'),
    'mcc2scn1': (120.0, 'authored night'),
    'buz1scn1': (0.0, 'all dome channels unbound'),
    'lut1scn1': (None, 'day, grey fog'),
    'wol1scn1': (None, 'skydomf, two cloud sheets; WTHR rain'),
    'mcc4scn1': (None, 'brown fog, a city past 640 m'),
    'iva1scn1': (None, 'WTHR snow, white fog'),
    'mcc3scn1': (None, 'WTHR ash, brown fog at 80 m'),
    'lut4scn1': (None, 'smoke: dark red fog'),
}
SUN_AZIMUTH = 90.0
VIEWS = {
    # name: (azimuth relative to the sun, pitch)
    'sun': (0.0, 22.0),
    'away': (180.0, 10.0),
    'side': (90.0, 6.0),
}
VARIANTS = {
    'original': dict(MERCS_SKY='original'),
    'remade': dict(MERCS_SKY='remade'),
    'modern': dict(MERCS_SKY='modern'),
    'march': dict(MERCS_SKY='modern', MERCS_SKY_CLOUDS='march'),
    'storm': dict(MERCS_SKY='modern', MERCS_SKY_WEATHER='storm'),
    'overcast': dict(MERCS_SKY='modern', MERCS_SKY_WEATHER='overcast'),
    'taps': dict(MERCS_SKY='modern', MERCS_SKY_DEBUG='taps'),
    'taps-march': dict(MERCS_SKY='modern', MERCS_SKY_CLOUDS='march', MERCS_SKY_DEBUG='taps'),
    'nodistant': dict(MERCS_SKY='modern', MERCS_SKY_DISTANT='off'),
    'nearest-modern': dict(MERCS_SKY='modern', MERCS_TEXTURE_FILTER='nearest'),
    'nearest-original': dict(MERCS_SKY='original', MERCS_TEXTURE_FILTER='nearest'),
    # N17.
    'painted': dict(MERCS_SKY='modern', MERCS_SKY_SPIRES='off'),
    'dome': dict(MERCS_SKY='modern', MERCS_SKY_SPIRES='off', MERCS_SKY_WEATHER='dome'),
    'spires-distance': dict(MERCS_SKY='modern', MERCS_SKY_SPIRES_FOG='distance'),
    'original-band-off': dict(MERCS_SKY='original', MERCS_HORIZON_FOG='off'),
    'remade-band-off': dict(MERCS_SKY='remade', MERCS_HORIZON_FOG='off'),
    'nearest-band': dict(MERCS_SKY='original', MERCS_HORIZON_FOG='on', MERCS_TEXTURE_FILTER='nearest'),
}
FOGS = {
    'wave3': dict(MERCS_FOG_TUNING='1.5', MERCS_FOG_CURVE='linear', MERCS_WINDOW_TINTS='warm',
                  MERCS_FOG_FAR='record'),
    'n11': dict(MERCS_FOG_TUNING='2.5', MERCS_FOG_CURVE='smooth', MERCS_WINDOW_TINTS='mixed',
                MERCS_FOG_FAR='fog'),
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


def base_env(a, scene, view):
    opened, _ = SCENES[scene]
    yaw, pitch = 0.0, 8.0
    if opened is not None:
        relative, pitch = VIEWS[view]
        yaw = (SUN_AZIMUTH + relative) - opened
        yaw = (yaw + 180.0) % 360.0 - 180.0
    return dict(
        MERCS_PRJ=str(a.archive), MERCS_REMAKE=str(a.mech_root), MERCS_MECHS='remade',
        MERCS_WORLD_ASSETS='original', MERCS_WORLD_ASSETS_SHEETS='off',
        MERCS_TEXTURES='original', MERCS_TEXTURES_ACTORS='off', MERCS_TEXTURES_WAIT='1',
        MERCS_DRESSING='off', MERCS_RELIEF=a.relief, MERCS_RELIEF_GROUND='on',
        MERCS_RELIEF_STEEP='5,12', MERCS_SHEET_STEEP='5,12', MERCS_WORLD_RENDERER=a.renderer, MERCS_TEXTURE_MIPS='on',
        MERCS_TEXTURE_FILTER='linear', MERCS_LIGHT_SPACE='linear',
        MERCS_SCENE_LIGHTS='authored', MERCS_LIGHT_EXPOSURE='0', MERCS_EMISSION='on',
        MERCS_EMISSION_FOG='fogged', MERCS_RESOLUTION='1920x1080',
        MERCS_SELFTEST_SECONDS=str(a.seconds), MERCS_SELFTEST_EXPLOSION='0,0,-100000',
        MERCS_SELFTEST_LOCK='scanned', MERCS_SELFTEST_DAMAGE='1', MERCS_EIGHT_BIT='off',
        MERCS_WORLD_FAN='faces', MERCS_ENHANCED_HUD='1', MERCS_VIEW_PITCH='centred',
        MERCS_VR='off', MERCS_FOG='world', MERCS_FOG_ALTITUDE='off',
        # N11's levers: wave 3's look by default (--fog), as N13 captured.
        MERCS_WORLD_REALIGN='on', MERCS_LIGHT_GATE='mesh', MERCS_LIGHTS='on',
        MERCS_SKY_CLOUDS='layers', MERCS_SKY_WEATHER='auto', MERCS_SKY_DISTANT='uplift',
        MERCS_SKY_WIND='0.25',
        # N17's levers at their defaults (an older client ignores them).
        MERCS_SKY_SPIRES='on', MERCS_SKY_SPIRES_FOG='layer', MERCS_HORIZON_FOG='on',
        MERCS_FREE_LOOK=f'{yaw:.1f},{pitch:.1f}', MERCS_SELFTEST_FREE='0,0,0.1,0,0',
        **FOGS[getattr(a, 'fog', 'wave3')],
    ), yaw, pitch


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--client', type=Path, required=True)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--mech-root', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--scenes', nargs='+', default=['sig2scn1', 'gra1scn1', 'mcc2scn1', 'buz1scn1'])
    p.add_argument('--views', nargs='+', default=['sun', 'away'])
    p.add_argument('--skies', nargs='+', default=['original', 'modern'])
    p.add_argument('--relief', choices=['off', '1'], default='off')
    p.add_argument('--renderer', choices=['gpu', 'cpu'], default='gpu')
    p.add_argument('--seconds', type=int, default=1)
    p.add_argument('--timeout', type=int, default=600)
    p.add_argument('--label', default='')
    p.add_argument('--fog', choices=sorted(FOGS), default='wave3')
    p.add_argument('--extra', nargs='*', default=[], help='KEY=VALUE levers added to every run')
    p.add_argument('--dry-run', action='store_true')
    a = p.parse_args()
    assert 1 <= a.timeout <= 900
    assert a.client.is_file() and a.archive.is_file(), 'client and archive'
    assert (a.mech_root / 'catapult/model.glb').is_file(), 'mech root'
    for sky in a.skies:
        assert sky in VARIANTS, sky
    client_hash = digest(a.client)
    results = []
    for scene in a.scenes:
        views = a.views if SCENES[scene][0] is not None else ['level']
        for view in views:
            for sky in a.skies:
                env, yaw, pitch = base_env(a, scene, view if view != 'level' else 'sun')
                env.update(VARIANTS[sky])
                env.update(dict(x.split('=', 1) for x in a.extra))
                name = f'{scene}-{view}-{sky}-relief{a.relief}-{a.renderer}{a.label}'
                out = a.output / name
                env['MERCS_RENDER_OUT'] = str(out)
                env['MERCS_LOG'] = str(out / 'client.log')
                args = ['--selftest', scene, '--mech', 'catapult']
                plan = dict(client=str(a.client), sha256=client_hash, arguments=args,
                            environment=env, timeout_seconds=a.timeout, scene=scene,
                            scene_kind=SCENES[scene][1], view=view, yaw=yaw, pitch=pitch,
                            sky=sky, unset_levers='MERCS_WORLD_UNBOUND, MERCS_TARGET_ANCHOR: defaults')
                if a.dry_run:
                    print(json.dumps(plan, indent=2))
                    continue
                assert not out.exists(), f'fresh output only: {out}'
                out.mkdir(parents=True)
                (out / 'launch.json').write_text(json.dumps(plan, indent=2), encoding='utf-8')
                child = {k: v for k, v in os.environ.items() if not k.upper().startswith('MERCS_')}
                child.update(env)
                wait_for_gpu()
                with (out / 'stdout.log').open('wb') as log, (out / 'stderr.log').open('wb') as err:
                    result = subprocess.run([TIMEOUT, str(a.timeout), str(a.client), *args],
                                            cwd=a.client.parent, env=child, stdout=log, stderr=err)
                logs = '\n'.join(f.read_text(encoding='utf-8-sig', errors='replace')
                                 for f in out.glob('*.log'))
                problems = []
                if result.returncode != 0:
                    problems.append(f'exit {result.returncode}')
                if re.search(r'reported an error|panicked at|failed while drawing|will not draw the (remade|modern) sky', logs, re.I):
                    problems.append('renderer error text')
                if 'catapult drawn from its package' not in logs:
                    problems.append('catapult not drawn from its package')
                if 'opening fade stepped out' not in logs:
                    problems.append('opening fade not stepped out')
                modern = env.get('MERCS_SKY') == 'modern'
                if modern:
                    if 'sky: modern (N13 prototype' in logs:
                        activation = 'modern prepared'
                        if 'sky: modern terms' in logs:
                            activation = 'modern drawn (terms logged)'
                        elif env.get('MERCS_TEXTURE_FILTER') == 'nearest':
                            activation = 'modern prepared, declined under nearest (original drawn)'
                        else:
                            problems.append('modern prepared but never drew')
                    elif 'is not a planet' in logs:
                        activation = 'modern declined: not a planet dome'
                    else:
                        activation = 'modern missing'
                        problems.append('no modern sky line')
                else:
                    activation = env.get('MERCS_SKY')
                pngs = sorted(x.name for x in out.glob('*.png'))
                record = dict(name=name, directory=str(out), scene=scene, view=view, sky=sky,
                              relief=a.relief, renderer=a.renderer, returncode=result.returncode,
                              activation=activation, pngs=len(pngs), problems=problems,
                              evidence_lines=[x for x in logs.splitlines() if any(k in x for k in [
                                  'sky:', 'sky bindings', 'scene lights:', 'fog tuning:', 'catapult drawn',
                                  'renderer probe:', 'relief:', 'opening fade stepped', 'window night'])][:40])
                (out / 'activation.json').write_text(json.dumps(record, indent=2), encoding='utf-8')
                results.append(record)
                print('FAIL' if problems else 'PASS', name, activation, len(pngs), problems, flush=True)
    if not a.dry_run:
        a.output.mkdir(parents=True, exist_ok=True)
        summary = a.output / f'runs{a.label}-{int(time.time())}.json'
        summary.write_text(json.dumps(results, indent=2), encoding='utf-8')
        print('summary', summary)


if __name__ == '__main__':
    main()

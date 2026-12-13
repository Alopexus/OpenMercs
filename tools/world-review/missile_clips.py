"""Clips of one missile salvo under each missile rule (wave 5's MC7).

Runs the client's self-test with MERCS_SELFTEST_MISSILE_CLIP (the client's
`missile_clip` module) once per case and rule, in the review launcher's own
environment (`Launch-WorldReview.ps1 -DryRun`, the owner's flight levers)
with only the missile rule (`-MissileAim`) changed between the runs of a
case. Each run writes its cockpit and chase frames, a GIF of each, its log
and launch.json into a fresh folder; then one GIF per case and view puts the
rules side by side.

  python -I tools/world-review/missile_clips.py --client <exe> --archive <MW2.PRJ> \
      --mech-root <assets/remake> --world-roots <packages> --output <fresh folder> \
      [--cases lofted streak open] [--rules original strike sphere] [--preset Enhanced]

One client at a time: it waits while any other mercs-client, or any process
run from under a folder in MERCS_GPU_WATCH (separated by the path separator), is
running, and every run is under a timeout.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

from PIL import Image, ImageDraw

TIMEOUT = 'C:/Program Files/Git/usr/bin/timeout.exe'
LAUNCHER = Path(__file__).parent / 'Launch-WorldReview.ps1'
# When each case fires and how many frames after it are written, as the
# client's defaults (`missile_clip::Clip::from_env`).
FIRE = 180
LENGTH = {'lofted': 300, 'streak': 120, 'open': 180}
EVERY = 3


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def busy(own=()):
    """Processes that may hold the GPU: anything run from the workers' build
    or worktree folders, or any mercs-client, but compilers and the paths in
    `own` (this run's own test binaries, which draw nothing)."""
    watched = "".join(f"$_.Path -like '{p.rstrip(chr(92))}\\*' -or "
                      for p in os.environ.get("MERCS_GPU_WATCH", "").split(os.pathsep) if p)
    script = ("Get-Process | Where-Object { " + watched + "$_.Name -like 'mercs-client*' } | "
              "ForEach-Object { $_.Name + '|' + $_.Path }")
    out = subprocess.run(['powershell', '-NoProfile', '-Command', script],
                         capture_output=True, text=True).stdout
    names = []
    for line in out.splitlines():
        name, _, path = line.strip().partition('|')
        if not name or name.startswith(('cargo', 'rustc', 'clippy', 'build-script')):
            continue
        if any(o.lower() in path.lower().replace('/', '\\') for o in own):
            continue
        names.append(name)
    return names


def wait_for_gpu(own=(), limit=7200):
    waited = 0
    while True:
        names = busy(own)
        if not names:
            return
        if waited >= limit:
            sys.exit(f'another GPU process is still running: {names}')
        if waited % 300 == 0:
            print(f'waiting for {names}', flush=True)
        time.sleep(30)
        waited += 30


def dry_run(a, rule, out):
    params = {
        'Client': str(a.client), 'Archive': str(a.archive), 'MechRoot': str(a.mech_root),
        'Output': str(out), 'Scene': a.scene, 'Preset': a.preset, 'Mode': 'SelfTest',
        'Assets': 'remade', 'Textures': 'remade', 'Dressing': 'on', 'Relief': '20',
        'Renderer': 'gpu', 'Resolution': a.resolution, 'MissileAim': rule,
    }
    args = ' '.join(f"-{k} '{v}'" for k, v in params.items())
    roots = ','.join(f"'{r}'" for r in a.world_roots)
    script = f"& '{LAUNCHER}' {args} -WorldRoots @({roots}) -DryRun"
    text = subprocess.run(['powershell', '-NoProfile', '-Command', script],
                          capture_output=True, text=True, timeout=300).stdout
    plan = json.loads(text[text.index('{'):])
    return plan['environment'], plan['arguments']


def gif(frames, path, every):
    images = [Image.open(f).convert('RGB') for f in frames]
    if not images:
        return False
    images[0].save(path, save_all=True, append_images=images[1:],
                   duration=round(1000 * every / 60), loop=0)
    return True


def side_by_side(columns, path, every, labels):
    """One GIF of several runs' frames, each scaled to half, labelled."""
    count = min(len(c) for c in columns)
    if count == 0:
        return False
    frames = []
    for i in range(count):
        tiles = [Image.open(c[i]).convert('RGB') for c in columns]
        w, h = tiles[0].width // 2, tiles[0].height // 2
        sheet = Image.new('RGB', (w * len(tiles), h + 18), (0, 0, 0))
        draw = ImageDraw.Draw(sheet)
        for k, tile in enumerate(tiles):
            sheet.paste(tile.resize((w, h)), (k * w, 18))
            draw.text((k * w + 6, 3), labels[k], fill=(255, 255, 255))
        frames.append(sheet)
    frames[0].save(path, save_all=True, append_images=frames[1:],
                   duration=round(1000 * every / 60), loop=0)
    return True


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--client', type=Path, required=True)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--mech-root', type=Path, required=True)
    p.add_argument('--world-roots', nargs='+', required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--scene', default='sig2scn1')
    p.add_argument('--preset', choices=['Enhanced', 'Classic'], default='Enhanced')
    p.add_argument('--cases', nargs='+', default=['lofted', 'streak', 'open'])
    p.add_argument('--rules', nargs='+', default=['original', 'strike', 'sphere'])
    p.add_argument('--resolution', default='960x540')
    p.add_argument('--spot', action='append', default=[],
                   help='<case>=<x>,<z>,<heading>,<metres>: MERCS_SELFTEST_MISSILE_CLIP_SPOT for a case')
    p.add_argument('--tilt', action='append', default=[],
                   help='<case>=<tilt>: MERCS_SELFTEST_MISSILE_CLIP_TILT for a case')
    p.add_argument('--extra', nargs='*', default=[], help='KEY=VALUE levers added to every run')
    p.add_argument('--timeout', type=int, default=900)
    p.add_argument('--own', nargs='*', default=[],
                   help='path fragments of this session\'s own CPU-only processes the GPU wait may ignore')
    a = p.parse_args()
    assert a.client.is_file() and a.archive.is_file(), 'client and archive'
    assert not a.output.exists(), f'fresh output only: {a.output}'
    spots = dict(s.split('=', 1) for s in a.spot)
    tilts = dict(s.split('=', 1) for s in a.tilt)
    extra = dict(e.split('=', 1) for e in a.extra)
    client_hash = digest(a.client)
    child_base = {k: v for k, v in os.environ.items() if not k.upper().startswith('MERCS_')}
    summary = []
    for case in a.cases:
        runs = {}
        for rule in a.rules:
            out = a.output / f'{case}-{rule}'
            env, args = dry_run(a, rule, out)
            render = Path(env['MERCS_RENDER_OUT'])
            render.mkdir(parents=True, exist_ok=True)
            seconds = (FIRE + LENGTH[case]) // 60 + 2
            env.update({
                'MERCS_SELFTEST_MISSILE_CLIP': case,
                'MERCS_SELFTEST_SECONDS': str(seconds),
                'MERCS_SELFTEST_HELD': '0,0,0,0',
                **extra,
            })
            if case in spots:
                env['MERCS_SELFTEST_MISSILE_CLIP_SPOT'] = spots[case]
            if case in tilts:
                env['MERCS_SELFTEST_MISSILE_CLIP_TILT'] = tilts[case]
            plan = dict(client=str(a.client), sha256=client_hash, arguments=args, environment=env,
                        timeout_seconds=a.timeout, case=case, rule=rule, preset=a.preset)
            (render / 'launch.json').write_text(json.dumps(plan, indent=2), encoding='utf-8')
            wait_for_gpu(a.own)
            print(f'{case} {rule}: running', flush=True)
            with (render / 'stdout.log').open('wb') as log:
                code = subprocess.run([TIMEOUT, str(a.timeout), str(a.client), *args],
                                      env={**child_base, **env}, stdout=log,
                                      stderr=subprocess.STDOUT).returncode
            text = (render / 'stdout.log').read_text(encoding='utf-8', errors='replace')
            views = {}
            for view in ('Cockpit', 'Chase', 'Side'):
                frames = sorted(render.glob(f'clip-{case}-{view}-*.png'))
                views[view] = frames
                gif(frames, render / f'clip-{case}-{rule}-{view.lower()}.gif', EVERY)
            runs[rule] = views
            row = {
                'case': case, 'rule': rule, 'exit': code, 'dir': str(render),
                'frames': {v: len(f) for v, f in views.items()},
                'set_up': re.findall(r'missile clip: (?:lofted|streak|open) under .*', text)[:1],
                'catapult_package': 'catapult drawn from its package' in text,
                'errors': bool(re.search(r'reported an error|panicked at', text)),
                'missile_aim_line': re.findall(r'missiles: .*', text)[:1],
            }
            summary.append(row)
            print(json.dumps(row), flush=True)
        for view in ('Cockpit', 'Chase', 'Side'):
            columns = [runs[r][view] for r in a.rules if r in runs]
            side_by_side(columns, a.output / f'clip-{case}-{view.lower()}-rules.gif', EVERY,
                         [f'{r} ({a.preset})' for r in a.rules])
    (a.output / 'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()

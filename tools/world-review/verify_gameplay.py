"""Bounded CPU-only G5 acceptance; no performance measurements.

Fresh output folder required. All MERCS levers are isolated and recorded.
Use --phase replays, record, controls, capabilities, acceptance or fights. The coordinator supplies
frozen binaries from the integrated build; this tool never invokes Cargo.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SCENES = ('sig2scn1', 'lut4scn1', 'bet1scn1', 'gra1scn1')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--phase', required=True, choices=['replays', 'record', 'acceptance', 'fights', 'capabilities', 'controls'])
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--client-tests', type=Path)
    parser.add_argument('--flight', type=Path)
    parser.add_argument('--app-tests', type=Path)
    parser.add_argument('--prj', required=True, type=Path)
    parser.add_argument('--packages', required=True, type=Path)
    parser.add_argument('--mechs', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--source', required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    env = {k:v for k,v in os.environ.items() if not k.upper().startswith('MERCS_')}
    env.update(MERCS_PRJ=str(args.prj.resolve()), MERCS_REMAKE=str(args.mechs.resolve()),
        MERCS_MECHS='remade', MERCS_WORLD_ASSETS_DIR=str(args.packages.resolve()),
        MERCS_WORLD_ASSETS='original', MERCS_WORLD_ASSETS_SHEETS='relief',
        MERCS_TEXTURES='original', MERCS_DRESSING='off', MERCS_RELIEF='off',
        MERCS_VR='off', MERCS_SKY='original', MERCS_WORLD_RENDERER='gpu',
        MERCS_RENDERER='hardware', MERCS_TEXTURE_FILTER='linear',
        MERCS_TEXTURE_MIPS='on', MERCS_LIGHT_SPACE='srgb', MERCS_LIGHT_EXPOSURE='0',
        MERCS_SCENE_LIGHT='authored', MERCS_FOG_TUNING='1.5', MERCS_ENHANCED_HUD='1')
    summary = dict(phase=args.phase, source=args.source, runtime_sha256=hashlib.sha256(args.exe.read_bytes()).hexdigest(), runs=[], failures=[])
    for name, path in [('client_tests', args.client_tests), ('app_tests', args.app_tests)]:
        if path:
            summary[name] = dict(path=str(path), sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    def save():
        (args.out/'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf-8')
    def run(label, command, extra=None, require=None, forbid=None):
        child = dict(env, **(extra or {}))
        command = [str(c) for c in command]
        log = args.out/(label+'.log')
        with log.open('wb') as output:
            try:
                result = subprocess.run(command, cwd=ROOT, env=child, stdout=output, stderr=subprocess.STDOUT, timeout=1200, check=False)
                code = result.returncode
            except subprocess.TimeoutExpired:
                code = 'timeout'
        text = log.read_text(encoding='utf-8', errors='replace')
        ok = code == 0 and (not require or re.search(require, text)) and (not forbid or not re.search(forbid, text))
        summary['runs'].append(dict(label=label, command=command, exit=code, passed=bool(ok), levers={k:v for k,v in child.items() if k.startswith('MERCS_')}, require=require, forbid=forbid))
        if not ok:
            summary['failures'].append(label)
        save()
        print(label, 'PASS' if ok else 'FAIL', flush=True)
        return text
    matched = r'every one of its 70 checkpoints matched'
    if args.phase == 'replays':
        flights = sorted((ROOT/'tools/perf/standard-run').glob('*.flight.json'))
        assert len(flights) == 11, f'expected eleven committed flights, found {len(flights)}'
        for flight in flights:
            run(flight.stem, [args.exe, '--replay-check', flight], require=matched)
    elif args.phase == 'record':
        flight = args.out/'enhanced-remade-ground-on.flight.json'
        run('record', [args.exe, '--record-standard-run', flight], dict(MERCS_WORLD_ASSETS='remade', MERCS_RELIEF='1', MERCS_STANDARD_RUN_SCENE='sig2scn1'), require=r'standard run: 70 s, .*70 checkpoints')
        if flight.exists():
            data = json.loads(flight.read_text(encoding='utf-8'))
            sheets = data['header']['remade_sheets']
            summary['recording'] = dict(sha256=hashlib.sha256(flight.read_bytes()).hexdigest(), header=json.loads(json.dumps(data['header'])), end_tick=data['end_tick'], checkpoints=len(data['checkpoints']))
            if data['header']['version'] != 2 or len(sheets) != 9 or len(data['checkpoints']) != 70 or any(len(s['digest']) != 64 or s['triangles'] <= 0 or s['chunk_triangles'] != 4096 for s in sheets):
                summary['failures'].append('recorded-header')
            run('replay', [args.exe, '--replay-check', flight], require=matched)
            data['header']['remade_sheets'][0]['digest'] = '0'*64
            tampered = args.out/'tampered.flight.json'
            tampered.write_text(json.dumps(data), encoding='utf-8')
            run('refuse-tampered', [args.exe, '--replay-check', tampered], require=r'recorded sheets|recording collides with remade sheets this replay cannot', forbid=r'every one of its .* checkpoints matched')
    elif args.phase == 'controls':
        assert args.flight, '--flight required'
        data = json.loads(args.flight.read_text(encoding='utf-8'))
        summary['control_source_sha256'] = hashlib.sha256(args.flight.read_bytes()).hexdigest()
        data['header']['remade_sheets'] = []
        data['header']['version'] = 1
        original = args.out/'original-collision.flight.json'
        original.write_text(json.dumps(data), encoding='utf-8')
        run('original-collision-drift', [args.exe, '--replay-check', original], require=r'it drifted at', forbid=r'every one of its .* checkpoints matched')
    elif args.phase == 'capabilities':
        # probe::run ignores --mech and assembles the mission's authored actor.
        # SIG2's player is Pegasus: verify that actual load, never label Catapult.
        for probe in ['sheet-stand', 'sheet-climb']:
            run(f'authored-pegasus-{probe}', [args.exe, '--probe', probe, 'sig2scn1'], dict(MERCS_WORLD_ASSETS='remade', MERCS_RELIEF='1'), require=r'(?s)player Mech pegasus.*probes: all passed')
    elif args.phase == 'acceptance':
        assert args.client_tests, '--client-tests required'
        for scene in SCENES:
            run(scene, [args.client_tests, 'g5_four_maps_matched_geometry_and_repeatable_ai', '--ignored', '--nocapture', '--test-threads=1'], dict(MERCS_G5_SCENE=scene), require=r'test result: ok\. 1 passed')
    else:
        assert args.app_tests, '--app-tests required'
        for suite, count in [('mission_fight::', 5), ('soak::', 3)]:
            run(suite[:-2], [args.app_tests, suite, '--ignored', '--nocapture', '--test-threads=1'], require=rf'test result: ok\. {count} passed')
    save()
    return bool(summary['failures'])

if __name__ == '__main__':
    raise SystemExit(main())
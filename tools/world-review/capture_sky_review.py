"""Matched real-renderer sky captures. No image generation or runtime changes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

SCENES = {
    'sig2scn1': (270.0, 270.0, 10.0, 'day horizon'),
    'gra1scn1': (180.0, 33.6, 44.8, 'dusk bound sun'),
    'mcc2scn1': (120.0, -145.7, 38.1, 'authored night bound moon'),
    'buz1scn1': (0.0, 0.0, 10.0, 'all sky channels unbound'),
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--client', type=Path, required=True)
    p.add_argument('--archive', type=Path, required=True)
    p.add_argument('--mech-root', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--stage', choices=['stage-a', 'current'], required=True)
    p.add_argument('--source-revision', required=True)
    p.add_argument('--scene', choices=SCENES, required=True)
    p.add_argument('--relief', choices=['off', '1'], required=True)
    p.add_argument('--view', choices=['focus', 'horizon'], default='focus')
    p.add_argument('--light', choices=['srgb', 'linear'], default='linear')
    p.add_argument('--filter', choices=['linear', 'nearest'], default='linear')
    p.add_argument('--timeout', type=int, default=180)
    p.add_argument('--dry-run', action='store_true')
    a = p.parse_args()
    assert 1 <= a.timeout <= 900
    for path in [a.client, a.archive, a.mech_root, a.output]:
        assert path.is_absolute(), path
        assert not str(path).startswith(('\\\\', '//')), 'Local evidence only'
    assert a.client.is_file() and a.archive.is_file()
    assert (a.mech_root / 'catapult/model.glb').is_file()
    assert not a.output.exists(), 'Use a fresh output directory'
    opened, heading, pitch, caption = SCENES[a.scene]
    if a.view == 'horizon':
        heading, pitch, caption = opened, 10.0, caption + '; horizon view'
    env = dict(
        MERCS_PRJ=str(a.archive), MERCS_REMAKE=str(a.mech_root), MERCS_MECHS='remade',
        MERCS_WORLD_ASSETS='original', MERCS_WORLD_ASSETS_SHEETS='off',
        MERCS_TEXTURES='original', MERCS_TEXTURES_ACTORS='off', MERCS_TEXTURES_WAIT='1',
        MERCS_DRESSING='off', MERCS_RELIEF=a.relief, MERCS_RELIEF_GROUND='on',
        MERCS_RELIEF_STEEP='5,12', MERCS_SHEET_STEEP='5,12', MERCS_WORLD_RENDERER='gpu', MERCS_TEXTURE_MIPS='on',
        MERCS_TEXTURE_FILTER=a.filter, MERCS_LIGHT_SPACE=a.light,
        MERCS_SCENE_LIGHTS='legacy' if a.stage == 'stage-a' else 'authored',
        MERCS_LIGHT_EXPOSURE='0', MERCS_EMISSION='on', MERCS_EMISSION_FOG='fogged',
        MERCS_RESOLUTION='1920x1080', MERCS_SELFTEST_SECONDS='1',
        MERCS_SELFTEST_EXPLOSION='0,0,-100000', MERCS_SELFTEST_LOCK='scanned',
        MERCS_SELFTEST_DAMAGE='1', MERCS_EIGHT_BIT='off', MERCS_WORLD_FAN='faces',
        MERCS_ENHANCED_HUD='1', MERCS_VIEW_PITCH='centred', MERCS_VR='off',
        MERCS_FOG='world', MERCS_FOG_ALTITUDE='off',
        MERCS_FOG_TUNING='legacy' if a.stage == 'stage-a' else '1.5',
        MERCS_FREE_LOOK=f'{heading-opened},{pitch}', MERCS_SELFTEST_FREE='0,0,0.1,0,0',
    )
    args = ['--selftest', a.scene, '--mech', 'catapult']
    plans = []
    for sky in ['original', 'remade']:
        out = a.output / sky
        overrides = dict(env, MERCS_SKY=sky, MERCS_RENDER_OUT=str(out), MERCS_LOG=str(out/'client.log'))
        plans.append(dict(client=str(a.client), sha256=digest(a.client), source_revision=a.source_revision,
                          stage=a.stage, arguments=args, environment=overrides, timeout_seconds=a.timeout,
                          caption=caption, opened_heading=opened, target_heading=heading, target_pitch=pitch,
                          fade='opening fade exhausted by distant below-world selftest explosion',
                          exposure='0 diagnostic; fixed within and across sky pairs'))
    if a.dry_run:
        print(json.dumps(plans, indent=2))
        return
    a.output.mkdir(parents=True)
    results = []
    for plan in plans:
        out = Path(plan['environment']['MERCS_RENDER_OUT'])
        out.mkdir()
        (out/'launch.json').write_text(json.dumps(plan, indent=2), encoding='utf-8')
        child_env = {k:v for k,v in os.environ.items() if not k.upper().startswith('MERCS_')}
        child_env.update(plan['environment'])
        with (out/'stdout.log').open('wb') as log, (out/'stderr.log').open('wb') as err:
            # subprocess.run kills and waits for this child on TimeoutExpired.
            result = subprocess.run([str(a.client), *args], cwd=a.client.parent, env=child_env,
                                    stdout=log, stderr=err, timeout=a.timeout)
        logs = '\n'.join(f.read_text(encoding='utf-8-sig', errors='replace') for f in out.glob('*.log'))
        assert result.returncode == 0, (out, result.returncode)
        assert not re.search(r'reported an error|panicked at|failed while drawing|device will not draw the remade sky|0x800', logs, re.I), out
        assert 'catapult drawn from its package' in logs, out
        assert "the world is resident" in logs, out
        filter_evidence = 'linear texture filter' if a.filter == 'linear' else 'the nearest fetch takes no mips and lights the stored bytes'
        assert filter_evidence in logs, out
        assert 'opening fade stepped out' in logs, out
        pngs = list(out.glob('*.png'))
        assert len(pngs) == 13, (out, len(pngs))
        relief = 'off'
        if a.relief == '1':
            if 'NoFloor' in logs:
                relief = 'unavailable: NoFloor'
            else:
                assert re.search(r'relief:.*strength 1', logs), out
                relief = 'active strength 1'
        else:
            assert not re.search(r'relief:.*strength [0-9]', logs), out
        if a.stage == 'current':
            assert 'scene lights: ' + a.scene + ': Some(SceneLight' in logs, out
            assert 'missing channels draw nothing' in logs, out
            if a.filter == 'linear':
                assert 'fog tuning: Enhanced range x1.5; zero authored density clear' in logs, out
        activation = 'archive sky requested'
        if plan['environment']['MERCS_SKY'] == 'remade':
            if a.scene == 'buz1scn1':
                assert "backdrop has nothing to remake" in logs, out
                activation = 'expected fallback: no bound layers to remake'
            elif a.filter == 'nearest':
                assert 'sky: remade' in logs, out
                activation = 'prepared but deliberately not drawn: nearest filter'
            else:
                assert re.search(r'sky: remade.*[0-9]+ layers made, [0-9]+ from the cache', logs), out
                activation = 'prepared; linear device path available; paired RGB check required'
        record = dict(directory=str(out), activation=activation, relief=relief,
                      evidence_lines=[x for x in logs.splitlines() if any(k in x for k in
                          ['sky:', 'sky bindings:', 'sky source images:', 'scene lights:', 'fog tuning:',
                           'reach: Original;', 'opened at', 'chase camera', 'opening fade stepped',
                           'catapult drawn', 'renderer probe:', 'relief:', 'ground detail'])])
        (out/'activation.json').write_text(json.dumps(record, indent=2), encoding='utf-8')
        pack = Path(__file__).with_name('pack_review_pngs.py')
        subprocess.run([sys.executable, str(pack), '--root', str(out), '--manifest', str(out/'png-packing.json')], check=True)
        results.append(record)
        print('PASS', out, activation, relief, flush=True)
    (a.output/'pair.json').write_text(json.dumps(results, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
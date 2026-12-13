"""Audit final sky-gallery provenance, packed PNG hashes and exact copied frames."""
import argparse
import hashlib
import json
from pathlib import Path
from PIL import Image


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--gallery', type=Path, required=True)
    p.add_argument('--expected-pairs', type=int, required=True)
    p.add_argument('--output', type=Path, required=True)
    a = p.parse_args()
    assert not a.output.exists()
    rows = json.loads((a.gallery/'manifest.json').read_text(encoding='utf-8'))
    assert len(rows) == a.expected_pairs
    expected_hashes = {
        'stage-a': '169b1f3262d5216fc1fb16a8dbb87a0b09d80f75cd3b44286cfeb59140380a05',
        'current': 'd2374d4840c6a1c04dfaa963d516c2f121651d333534ed386d3299a658c473a2',
    }
    counts = dict(pairs=len(rows), clients=0, raw_png_hashes=0, exact_full_copies=0,
                  relief_active=0, relief_off=0, nearest_pairs=0, fallback_pairs=0)
    cases = []
    for row in rows:
        raw, review = Path(row['source_pair']), Path(row['review'])
        data = json.loads((review/'rgb-metrics.json').read_text(encoding='utf-8'))
        assert data['matching_environment_verified'] and data['matching_camera_fade_log_lines']
        launches = [json.loads((raw/sky/'launch.json').read_text(encoding='utf-8')) for sky in ['original','remade']]
        for launch, sky in zip(launches, ['original','remade']):
            assert launch['sha256'] == expected_hashes[launch['stage']]
            env = launch['environment']
            assert env['MERCS_WORLD_RENDERER'] == 'gpu' and env['MERCS_RESOLUTION'] == '1920x1080'
            assert env['MERCS_SCENE_LIGHTS'] == ('legacy' if launch['stage'] == 'stage-a' else 'authored')
            assert env['MERCS_FOG_TUNING'] == ('legacy' if launch['stage'] == 'stage-a' else '1.5')
            assert env['MERCS_SKY'] == sky and env['MERCS_WORLD_ASSETS'] == env['MERCS_TEXTURES'] == 'original'
            assert env['MERCS_LIGHT_EXPOSURE'] == '0' and env['MERCS_SELFTEST_SECONDS'] == '1'
            activation = json.loads((raw/sky/'activation.json').read_text(encoding='utf-8'))
            if env['MERCS_RELIEF'] == '1':
                assert activation['relief'] == 'active strength 1'
                counts['relief_active'] += 1
            else:
                assert env['MERCS_RELIEF'] == activation['relief'] == 'off'
                counts['relief_off'] += 1
            packed = json.loads((raw/sky/'png-packing.json').read_text(encoding='utf-8'))
            assert len(packed['images']) == 13 and len(list((raw/sky).glob('*.png'))) == 13
            for image in packed['images']:
                path = Path(image['path'])
                assert hashlib.sha256(path.read_bytes()).hexdigest() == image['new_file_sha256'], path
                counts['raw_png_hashes'] += 1
            with Image.open(raw/sky/'client-Chase-hardware.png') as x, Image.open(review/f'{sky}-full.png') as y:
                assert x.size == y.size == (1920,1080)
                assert x.convert('RGB').tobytes() == y.convert('RGB').tobytes()
                counts['exact_full_copies'] += 1
            counts['clients'] += 1
        env = launches[0]['environment']
        nearest = env['MERCS_TEXTURE_FILTER'] == 'nearest'
        fallback = launches[0]['arguments'][1] == 'buz1scn1'
        if nearest or fallback:
            assert all(frame['changed_pixels'] == 0 for frame in data['frames'].values())
        else:
            assert data['frames']['client-Chase-hardware.png']['changed_pixels'] > 0
            assert data['crop_rgb']['changed_pixels'] > 0
        counts['nearest_pairs'] += int(nearest)
        counts['fallback_pairs'] += int(fallback)
        cases.append(dict(source_pair=str(raw), stage=launches[0]['stage'], scene=launches[0]['arguments'][1],
                          relief=env['MERCS_RELIEF'], filter=env['MERCS_TEXTURE_FILTER'],
                          caption=launches[0]['caption'], full_changed=row['full_changed'], crop_changed=row['crop_changed']))
    if a.expected_pairs == 24:
        actual = {(c['stage'], c['scene'], c['relief'], c['filter'], 'horizon' if 'horizon view' in c['caption'] else 'focus') for c in cases}
        expected = {(stage, scene, relief, 'linear', 'focus') for stage in expected_hashes for scene in ['sig2scn1','gra1scn1','mcc2scn1','buz1scn1'] for relief in ['off','1']}
        expected |= {(stage, 'sig2scn1', relief, 'nearest', 'focus') for stage in expected_hashes for relief in ['off','1']}
        expected |= {(stage, scene, 'off', 'linear', 'horizon') for stage in expected_hashes for scene in ['gra1scn1','mcc2scn1']}
        assert actual == expected, (actual - expected, expected - actual)
    a.output.write_text(json.dumps(dict(counts=counts, expected_hashes=expected_hashes, cases=cases), indent=2), encoding='utf-8')
    print(json.dumps(counts))


if __name__ == '__main__':
    main()
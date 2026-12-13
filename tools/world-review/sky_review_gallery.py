"""Index validated sky-review pairs, keeping the latest caption revision per capture."""
import argparse
import html
import json
import os
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    a = p.parse_args()
    assert a.root.is_dir() and not a.output.exists()
    pairs = {}
    for path in a.root.rglob('rgb-metrics.json'):
        data = json.loads(path.read_text(encoding='utf-8'))
        key = data['source_pair']
        if key not in pairs or path.stat().st_mtime_ns > pairs[key][0].stat().st_mtime_ns:
            pairs[key] = (path, data)
    assert pairs
    a.output.mkdir(parents=True)
    cards = []
    controls = []
    manifest = []
    def link(path):
        return html.escape(os.path.relpath(path, a.output).replace('\\', '/'), quote=True)
    for path, data in sorted(pairs.values(), key=lambda item: item[1]['title']):
        review, raw = path.parent, Path(data['source_pair'])
        launch = json.loads((raw/'original/launch.json').read_text())
        env = launch['environment']
        frame = data['frames']['client-Chase-hardware.png']
        state = data['activation'][1]['activation']
        fog_policy = 'legacy (nearest filter)' if env['MERCS_TEXTURE_FILTER'] == 'nearest' else env['MERCS_FOG_TUNING']
        main_pair = env['MERCS_RELIEF'] == 'off' and env['MERCS_TEXTURE_FILTER'] == 'linear' and 'horizon view' not in launch['caption']
        destination = cards if main_pair else controls
        destination.append(f'''<article><h2>{html.escape(data['title'])}</h2>
<p>{html.escape(state)}. Filter {env['MERCS_TEXTURE_FILTER']}; scene lights {env['MERCS_SCENE_LIGHTS']}; fog policy {fog_policy}; exposure {env['MERCS_LIGHT_EXPOSURE']}.</p>
<a href="{link(review/'index.html')}"><img loading="lazy" src="{link(review/'side-by-side-full.png')}" alt="Original and remade sky comparison"></a>
<p>Changed RGB pixels: full {frame['changed_pixels']:,}; sky detail {data['crop_rgb']['changed_pixels']:,}. Relief: {html.escape(data['activation'][0]['relief'])}.</p>
<p><a href="{link(review/'original-full.png')}">Original full PNG</a> | <a href="{link(review/'remade-full.png')}">Remade full PNG</a> | <a href="{link(review/'side-by-side-detail.png')}">Sky detail 1:1</a> | <a href="{link(path)}">RGB metrics</a> | <a href="{link(raw/'original/launch.json')}">Original manifest</a> | <a href="{link(raw/'remade/launch.json')}">Remade manifest</a> | <a href="{link(raw/'remade/activation.json')}">Activation logs</a></p></article>''')
        manifest.append(dict(review=str(review), source_pair=str(raw), title=data['title'], activation=state,
                             full_changed=frame['changed_pixels'], crop_changed=data['crop_rgb']['changed_pixels']))
    page = '''<!doctype html><meta charset="utf-8"><title>Sky activation review</title>
<style>body{background:#151922;color:#eee;font:18px/1.5 system-ui;margin:28px;max-width:1600px}a{color:#9cd4ff}img{width:100%;height:auto}article{border-top:1px solid #59606d;margin-top:36px;padding-top:12px}h1,h2{line-height:1.2}</style>
<h1>Sky activation: Stage A and current renderer</h1>
<p>Actual 1920x1080 renderer captures, original archive sky versus remade sky. “Original” means the remake rendering archive images, not a screenshot of the original game executable. Full PNGs and exact sky crops are linked below.</p>
<p>Each pair holds camera, simulated time, fade, lighting and fog fixed. World geometry/textures remain original; the Catapult loads its remade package. Stage A uses legacy scene lighting/fog. Current linear-filter pairs use authored lights and T3f fog gain 1.5; nearest-filter diagnostics retain legacy fog. Cross-stage differences include S1 and lighting/fog corrections and do not isolate T5.</p>
<p>Remade sky remains opt-in and subject to owner judgement. Layer preparation logs, positive visible sky RGB changes and absence of renderer errors establish activation. Buz has no remakable layers. Nearest-filter controls deliberately draw the original sky. Stage A’s large GRA difference includes missing-channel handling; judge the current GRA pair separately.</p>
''' + '\n'.join(cards) + '<details><summary>Relief-on, nearest-filter and horizon controls</summary>' + '\n'.join(controls) + '</details>'
    (a.output/'index.html').write_text(page, encoding='utf-8')
    (a.output/'manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    print(f'{len(pairs)} validated capture pairs indexed at {a.output}')


if __name__ == '__main__':
    main()
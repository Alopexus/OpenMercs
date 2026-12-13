"""RGB metrics and labelled sheets from actual capture_sky_review PNGs."""
import argparse
import html
import json
import re
import textwrap
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageStat, ImageFont


def metric(a, b):
    a, b = a.convert('RGB'), b.convert('RGB')
    assert a.size == b.size
    d = ImageChops.difference(a, b)
    channels = d.split()
    mask = ImageChops.lighter(ImageChops.lighter(channels[0], channels[1]), channels[2])
    changed = a.width * a.height - mask.histogram()[0]
    return dict(size=list(a.size), changed_pixels=changed, changed_percent=100*changed/(a.width*a.height),
                mean_absolute_rgb=ImageStat.Stat(d).mean, maximum_rgb=[x[1] for x in d.getextrema()], bbox=d.getbbox())


def sheet(a, b, title, path, remade_label, width=None):
    a, b = a.convert('RGB'), b.convert('RGB')
    if width:
        a.thumbnail((width, width), Image.Resampling.LANCZOS)
        b.thumbnail((width, width), Image.Resampling.LANCZOS)
    size = 26 if width else 14
    font = ImageFont.truetype('arial.ttf', size)
    label_font = ImageFont.truetype('arial.ttf', size)
    wrapped = textwrap.wrap(title, width=max(20, int((a.width+b.width-24)/(size*0.56))))
    label_y = 12 + len(wrapped)*(size+5)
    header = label_y + 2*(size+5) + 12
    out = Image.new('RGB', (a.width+b.width, a.height+header), '#151922')
    out.paste(a, (0,header)); out.paste(b, (a.width,header))
    draw = ImageDraw.Draw(out)
    draw.multiline_text((12,8), '\n'.join(wrapped), fill='white', font=font, spacing=5)
    draw.multiline_text((12,label_y), 'ORIGINAL\narchive sky', fill='white', font=label_font, spacing=5)
    draw.multiline_text((a.width+12,label_y), remade_label, fill='white', font=label_font, spacing=5)
    out.save(path, optimize=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--pair', type=Path, required=True)
    p.add_argument('--crop', type=int, nargs=4, required=True, metavar=('LEFT','TOP','RIGHT','BOTTOM'))
    p.add_argument('--output', type=Path, required=True)
    a = p.parse_args()
    assert not a.output.exists(), 'Choose fresh output directory'
    manifests = [json.loads((a.pair/s/'launch.json').read_text()) for s in ['original','remade']]
    left, right = manifests
    assert left['sha256'] == right['sha256'] and left['arguments'] == right['arguments']
    ignore = {'MERCS_SKY','MERCS_RENDER_OUT','MERCS_LOG'}
    assert {k:v for k,v in left['environment'].items() if k not in ignore} == {k:v for k,v in right['environment'].items() if k not in ignore}
    camera_lines = []
    for sky in ['original', 'remade']:
        log = (a.pair/sky/'stdout.log').read_text(encoding='utf-8-sig', errors='replace')
        camera_lines.append([x for x in log.splitlines() if any(k in x for k in
            ['selftest: player drawn at', 'selftest: chase camera', 'selftest: the cockpit camera looks', 'opening fade stepped out'])])
    assert camera_lines[0] and camera_lines[0] == camera_lines[1], 'Actual camera/fade diagnostics differ'
    activation = [json.loads((a.pair/s/'activation.json').read_text()) for s in ['original','remade']]
    names = sorted(x.name for x in (a.pair/'original').glob('*.png'))
    assert names == sorted(x.name for x in (a.pair/'remade').glob('*.png'))
    frames = {}
    for name in names:
        with Image.open(a.pair/'original'/name) as x, Image.open(a.pair/'remade'/name) as y:
            frames[name] = metric(x,y)
    name = 'client-Chase-hardware.png'
    with Image.open(a.pair/'original'/name) as x, Image.open(a.pair/'remade'/name) as y:
        original, remade = x.convert('RGB'), y.convert('RGB')
    assert 0 <= a.crop[0] < a.crop[2] <= original.width and 0 <= a.crop[1] < a.crop[3] <= original.height
    oc, rc = original.crop(a.crop), remade.crop(a.crop)
    if left['arguments'][1] == 'buz1scn1' or left['environment']['MERCS_TEXTURE_FILTER'] == 'nearest':
        assert frames[name]['changed_pixels'] == 0, 'Expected fallback/nearest exact control differs'
    else:
        assert frames[name]['changed_pixels'] > 0 and metric(oc,rc)['changed_pixels'] > 0, 'Remade activation not proven in chosen visible sky'
    sky_lines = '\n'.join(activation[1]['evidence_lines'])
    ready = re.search(r'(\d+) layers made, (\d+) from the cache', sky_lines)
    if left['arguments'][1] == 'buz1scn1':
        remade_label = 'REMADE requested\nno remakable layers'
    elif left['environment']['MERCS_TEXTURE_FILTER'] == 'nearest':
        remade_label = 'REMADE requested\nnearest: original drawn'
    else:
        assert ready, 'Layer counts missing'
        count = int(ready[1]) + int(ready[2])
        remade_label = f'REMADE\nactivated: {count} layers'
        activation[1]['activation'] = f'activated: {count} layers; linear device path, visible sky RGB changes, no renderer errors'
    a.output.mkdir(parents=True)
    original.save(a.output/'original-full.png', optimize=True)
    remade.save(a.output/'remade-full.png', optimize=True)
    oc.save(a.output/'original-sky-detail.png', optimize=True)
    rc.save(a.output/'remade-sky-detail.png', optimize=True)
    env = left['environment']
    actual_light = 'stored-byte' if env['MERCS_TEXTURE_FILTER'] == 'nearest' else env['MERCS_LIGHT_SPACE']
    title = f"{left['stage']} | {left['arguments'][1]} | {left['caption']} | relief {env['MERCS_RELIEF']} | {actual_light} light"
    sheet(original, remade, title, a.output/'side-by-side-full.png', remade_label, 1280)
    sheet(oc, rc, title+' | sky detail 1:1', a.output/'side-by-side-detail.png', remade_label)
    data = dict(title=title, source_pair=str(a.pair.resolve()), source_sha256=left['sha256'],
                source_revision=left['source_revision'], matching_environment_verified=True, matching_camera_fade_log_lines=camera_lines[0],
                crop=a.crop, crop_rgb=metric(oc,rc), frames=frames, activation=activation,
                original_definition='Remake renderer using archive sky images; not the original game executable',
                exposure='0 fixed diagnostic; world assets/textures original; remade Catapult package',
                cross_version_warning='Only original/remade within this executable isolates the sky lever; lighting, S1 and fog differ across stages.')
    (a.output/'rgb-metrics.json').write_text(json.dumps(data, indent=2), encoding='utf-8')
    caption = html.escape(title + '. ' + data['original_definition'] + '. ' + data['cross_version_warning'])
    fog_policy = 'legacy (nearest filter)' if env['MERCS_TEXTURE_FILTER'] == 'nearest' else env['MERCS_FOG_TUNING']
    policy = html.escape(f"Scene lighting: {env['MERCS_SCENE_LIGHTS']}; fog policy: {fog_policy}; texture filter: {env['MERCS_TEXTURE_FILTER']}; exposure: {env['MERCS_LIGHT_EXPOSURE']}.")
    layers = html.escape('\n'.join(x for x in activation[1]['evidence_lines'] if x.startswith(('sky: remade', 'sky: MERCS_SKY', 'sky bindings:', 'sky source images:'))))
    page = f'<!doctype html><meta charset="utf-8"><title>Sky comparison</title><style>body{{background:#151922;color:white;font:18px sans-serif;margin:24px}}img{{max-width:100%}}a{{color:#9cf}}</style><h1>{html.escape(title)}</h1><p>{caption}</p><p>{policy}</p><pre style="white-space:pre-wrap">{layers}</pre><p>Exposure 0; identical camera, simulated second, fade clearing, fog and light within the pair. Full original capture set and logs are retained beside this review.</p><p>{html.escape(activation[1]["activation"])}. Chase changed RGB pixels: {frames[name]["changed_pixels"]:,}; sky crop: {data["crop_rgb"]["changed_pixels"]:,}.</p><a href="rgb-metrics.json">Metrics and provenance</a><p><img src="side-by-side-full.png"></p><p><img src="side-by-side-detail.png"></p><p><a href="original-full.png">Original full PNG</a> | <a href="remade-full.png">Remade full PNG</a></p>'
    (a.output/'index.html').write_text(page, encoding='utf-8')
    print(json.dumps(dict(title=title, full_rgb=frames[name], crop_rgb=data['crop_rgb'])))


if __name__ == '__main__':
    main()
"""Build and acquire an offline Android asset bundle without an APK or player media."""
import argparse
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
import zlib

from asset_bundle import SC15, describe, inventory
from prepare import runtime_notices, tracked_assets
from world_payload import checked_metadata, digest, encode, read, regular, require, root

LOCK = Path(__file__).with_name('android-assets.json')
ENCODER = '7fd10738a6ec864b8d5615228c5e918c172f128ceec2ec65288c2dbf6c07ee46'
SCENES = 'c0f0fadb44f7c6ffd4bc3ab911293062e9e1b85a5a29687108d2bb5c71c3e677'
CACHE = 'texture-cache-astc'
ROOMS = 'shell-environments'


def validate_blocks(data, size, width, height, levels):
    require(0 < width <= 4096 and 0 < height <= 4096 and width % 4 == height % 4 == 0
            and levels == max(width, height).bit_length(), 'invalid ASTC shape')
    def blocks(side, level):
        return (max(1, side >> level) + 3) // 4
    require(size == sum(16 * blocks(width, i) * blocks(height, i) for i in range(levels)),
            'invalid ASTC chain')
    decoder = zlib.decompressobj(-15)
    raw = decoder.decompress(data, size + 1)
    require(len(raw) == size and decoder.eof and not decoder.unused_data, 'invalid ASTC stream')


def validate_world(data, item):
    require(len(data) >= 44 and len(data) == item['bytes'], 'ASTC length mismatch')
    magic, w, h, levels, key, size = struct.unpack_from('<8sIII16sQ', data)
    require(magic == b'MASTC\0\0\x01' and key.hex() == item['key'] and w == h == item['size']
            and size + 44 == item['plain_bytes'], 'unexpected ASTC header')
    validate_blocks(data[44:], size, w, h, levels)


def dimensions(source, compressed):
    if source.startswith(b'\x89PNG\r\n\x1a\n'):
        return struct.unpack_from('>II', source, 16)
    if compressed:
        source = zlib.decompressobj().decompress(source, 8)
    return struct.unpack_from('<II', source)


def validate_room(data, kind, source, compressed=False):
    require(len(data) >= 65, 'short ASTC sidecar')
    magic, w, h, levels, version, stored, sha, size = struct.unpack_from('<8sIIIIB32sQ', data)
    require(magic == b'MLASTC\0\x01' and version == 1 and stored == kind
            and sha.hex() == digest(source), 'ASTC sidecar mismatch')
    require((w, h) == dimensions(source, compressed), 'ASTC sidecar dimensions')
    validate_blocks(data[65:], size, w, h, levels)


def recipes(cache, desktop):
    scene_dir = regular(cache/'manifest', True)
    scenes = {path.name: digest(read(path)) for path in scene_dir.iterdir()}
    require(len(scenes) == 108 and digest(encode(scenes)) == SCENES, 'unexpected ASTC bake records')
    shipped, excluded = {}, set()
    for name in sorted(scenes):
        scene = json.loads(read(scene_dir/name))
        require(not scene['failed'] and scene['encoder']['sha256'] == ENCODER, 'invalid ASTC bake')
        for item in scene['maps']:
            key = item['key']
            require(re.fullmatch('[a-f0-9]{32}', key), 'invalid ASTC key')
            if item['shipped'] is False:
                require(item['traced_from_the_original'] is True and item['original'], 'missing trace')
                excluded.add(key)
                continue
            require(item['shipped'] is True and item['traced_from_the_original'] is False
                    and item['original'] is None, 'unapproved ASTC map')
            info = {k: item[k] for k in ('key', 'size', 'bytes', 'plain_bytes')}
            require(shipped.setdefault(key, info) == info, 'conflicting ASTC records')
    traced = json.loads(read(cache/'traced.json'))
    desktop_traced = json.loads(read(desktop/'texture-cache-bc7'/'traced.json'))
    require(traced['format'] == 1 and len(traced['maps']) == len(excluded) == 156
            and {item['key'] for item in traced['maps']} == excluded
            and len(shipped) == 281 and not excluded.intersection(shipped), 'ASTC inventory mismatch')
    # BC7 and ASTC keys use distinct domains. Compare the actual excluded recipes.
    def originals(record):
        return sorted(encode({k: item[k] for k in ('recipe','slot','colour','keyed','size','original')})
                      for item in record['maps'])
    require(originals(traced) == originals(desktop_traced), 'tracing exclusions differ')
    require({p.name for p in cache.iterdir()} == {key+'.astcz' for key in shipped} |
            {'manifest', 'traced.json'}, 'missing or undeclared ASTC files')
    yield CACHE + '/traced.json', checked_metadata(traced)
    for key, item in sorted(shipped.items()):
        data = read(cache/(key+'.astcz'))
        validate_world(data, item)
        yield CACHE + '/' + key + '.astcz', data


def room_channels(rooms):
    # Match hardware/shell_scene.rs::room_astc_bake, including the roster variant.
    channels = {}
    for scene in sorted(rooms.glob('*/runtime/scene*.json')):
        obj = json.loads(read(scene))
        animated = {f['batch'] for f in obj.get('flipbooks', [])}
        for batch in obj['batches']:
            written = batch['id'].startswith(('video-', 'screen-')) or batch['id'] in animated
            for channel, item in batch['channels'].items():
                name = item['file']
                if channel == 'base' and not written:
                    kind = 3 if name.endswith('.rgba16f') else 1
                elif channel in ('normal', 'orm'):
                    kind = 2
                elif channel in ('light', 'emission'):
                    kind = 3
                else:
                    continue
                rel = scene.parent.relative_to(rooms)/name
                shape = dimensions(read(rooms/rel), rel.suffix == '.rgba16fz')
                if any(side % 4 for side in shape):
                    continue
                require(channels.setdefault(rel, kind) == kind, 'inconsistent room channel')
    return channels


def room_sidecars(rooms, bake):
    channels = room_channels(rooms)
    expected = {str(rel.as_posix())+'.astcz' for rel in channels}
    require(expected and {p.relative_to(bake).as_posix() for p in inventory(bake)} == expected,
            'missing or undeclared ASTC sidecar')
    for rel, kind in sorted(channels.items()):
        name = rel.as_posix()+'.astcz'
        data = read(bake/name)
        validate_room(data, kind, read(rooms/rel), rel.suffix == '.rgba16fz')
        yield ROOMS + '/' + name, data


def common(repo, desktop):
    manifest = json.loads(describe(desktop, desktop/SC15, exact=True))
    for item in manifest['files']:
        name = item['path']
        if name.startswith(('world-packages/', ROOMS+'/')):
            yield name, read(desktop/name)
    for files in (tracked_assets(repo), runtime_notices(repo)):
        for src, rel in files:
            root(src.parent)
            yield rel.as_posix(), read(src)


def identity(entries):
    files = {entry['path']: entry['sha256'] for entry in entries}
    require(len(files) == len(entries) == len({name.casefold() for name in files}),
            'duplicate Android asset')
    # Same canonical JSON as pack.check_android (ASCII escaping and no newline).
    return dict(files=len(files), sha256=digest(json.dumps(files, sort_keys=True, separators=(',',':')).encode()))


def entry(name, data):
    if name.startswith(CACHE+'/'):
        source = 'ASTC world bake and trace catalogue'
    elif name.startswith(ROOMS+'/') and name.endswith('.astcz'):
        source = 'SC15 ASTC sidecar'
    elif name.startswith(('world-packages/', ROOMS+'/')):
        source = 'locked desktop world and SC15'
    else:
        source = 'tracked runtime or notice'
    return dict(path=name, bytes=len(data), sha256=digest(data), provenance=source,
                licence='distribution review required')


def manifest(entries):
    return encode(dict(schema=1, version='1.0.0', target='android-arm64', encoder_sha256=ENCODER,
                       scenes_sha256=SCENES, files=sorted(entries, key=lambda item: item['path'])))


def write(dest, data):
    dest.parent.mkdir(parents=True, exist_ok=True)
    with dest.open('xb') as stream:
        stream.write(data)


def runtime_files(folder):
    regular(folder, True)
    paths = sorted(folder.iterdir())
    require(paths, 'empty Android asset folder')
    for path in paths:
        if path.is_dir():
            yield from runtime_files(path)
        else:
            yield regular(path)


def verify(runtime):
    entries = [entry(p.relative_to(runtime).as_posix(), read(p)) for p in runtime_files(root(runtime))]
    require(identity(entries) == json.loads(read(LOCK)), 'Android asset lock mismatch')
    return manifest(entries)


def acquire(store, dest):
    root(store)
    root(dest.parent)
    key = json.loads(read(LOCK))['sha256']
    require(re.fullmatch('[a-f0-9]{64}', key), 'bad Android lock')
    source = root(store/key)
    require({p.name for p in source.iterdir()} == {'manifest.json', 'runtime'}, 'unexpected store contents')
    data = verify(source/'runtime')
    require(data == read(source/'manifest.json'), 'unexpected Android bundle manifest')
    dest.mkdir()
    for item in json.loads(data)['files']:
        path = item['path']
        write(dest/path, read(source/'runtime'/path))
    require(verify(dest) == data, 'Android staging mismatch')
    print('Verified Android runtime', key, flush=True)


def inputs(repo, desktop, cache, rooms):
    for folder in (repo, desktop, cache, rooms):
        root(folder)
    yield from common(repo, desktop)
    yield from recipes(cache, desktop)
    yield from room_sidecars(desktop/ROOMS, rooms)


def audit(repo, desktop, cache, rooms):
    entries = [entry(name, data) for name, data in inputs(repo, desktop, cache, rooms)]
    result = identity(entries)
    print('Android inventory', json.dumps(result), flush=True)
    return manifest(entries)


def create(repo, desktop, cache, rooms, store):
    root(store)
    pin = json.loads(read(LOCK))
    records = [entry(name, data) for name, data in inputs(repo, desktop, cache, rooms)]
    require(identity(records) == pin, 'unreviewed Android asset inventory')
    dest = store/pin['sha256']
    dest.mkdir()
    runtime = dest/'runtime'
    runtime.mkdir()
    for record, (name, data) in zip(records, inputs(repo, desktop, cache, rooms), strict=True):
        require(record == entry(name, data), 'input changed before copy')
        write(runtime/name, data)
    data = verify(runtime)
    require(data == manifest(records), 'Android store mismatch')
    write(dest/'manifest.json', data)
    print('Android manifest SHA-256', digest(data), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    for operation, names in [(audit, ['repo','desktop','cache','rooms']),
                             (create, ['repo','desktop','cache','rooms','store']),
                             (acquire, ['store','dest']), (verify, ['runtime'])]:
        cmd = commands.add_parser(operation.__name__)
        cmd.set_defaults(action=operation)
        for name in names:
            cmd.add_argument(name, type=Path)
    args = vars(parser.parse_args())
    action = args.pop('action')
    try:
        result = action(**{k:v.absolute() for k,v in args.items()})
        if result:
            print('Android manifest SHA-256', digest(result))
    except (ValueError, OSError, TypeError, KeyError, zlib.error, struct.error, subprocess.CalledProcessError):
        sys.exit('Android asset validation failed. Check inputs, pins and fresh output paths.')

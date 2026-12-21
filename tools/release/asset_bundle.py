"""Create or acquire the locked desktop asset tree on an offline trusted host."""
import argparse
import json
import ntpath
from pathlib import Path, PureWindowsPath
import re
import sys

from world_payload import check_release, digest, encode, read, regular, require, root

PIN = Path(__file__).with_name('desktop-assets.json')
SC15 = 'runtime-manifest.json'
MANIFEST = 'manifest.json'
SOURCES = {'world-packages': 'ordered desktop models and detail pairs',
           'texture-cache-bc7': 'desktop BC7 bake and tracing catalogue',
           'shell-environments': 'SC15 room runtime',
           SC15: 'SC15 file inventory'}


def reserved(name):
    """Whether Windows reserves the name. Python 3.13 gave the test to
    ntpath.isreserved and 3.15 took PureWindowsPath.is_reserved away."""
    check = getattr(ntpath, 'isreserved', None)
    return check(name) if check else PureWindowsPath(name).is_reserved()


def checked_name(name):
    require(re.fullmatch(r'[A-Za-z0-9_.-]+', name) and not name.endswith('.')
            and not reserved(name), 'unsafe asset name')


def inventory(folder):
    """Inspect each directory before entering it, including on Windows."""
    regular(folder, True)
    children = sorted(folder.iterdir(), key=lambda child: child.name)
    require(children, 'empty asset directory')
    for child in children:
        checked_name(child.name)
        if child.is_dir():
            yield from inventory(child)
        else:
            yield regular(child)


def describe(source, room_manifest, *, exact):
    from prepare import ROOM_MANIFEST
    pin = json.loads(read(PIN))
    source = root(source.absolute())
    root(room_manifest.absolute().parent)
    data = read(room_manifest)
    require(digest(data) == ROOM_MANIFEST, 'unexpected shell runtime manifest')
    rooms = {'shell-environments/' + f['path']: (f['bytes'], f['sha256'])
             for f in json.loads(data)['files']}
    if exact:
        require({p.name for p in source.iterdir()} == set(SOURCES) | {MANIFEST},
                'unexpected bundle contents')
    entries = []
    for category, provenance in SOURCES.items():
        paths = [room_manifest] if category == SC15 else inventory(source/category)
        for path in paths:
            rel = SC15 if category == SC15 else path.relative_to(source).as_posix()
            raw = read(path)
            entry = dict(path=rel, bytes=len(raw), sha256=digest(raw),
                         provenance=provenance, licence='distribution review required')
            if category == 'shell-environments':
                require(rooms.pop(rel, None) == (len(raw), entry['sha256']), 'room mismatch')
            entries.append(entry)
    require(not rooms, 'missing room files')
    check_release(entries)
    manifest = encode(dict(schema=1, version=pin['version'], targets=['windows-x64', 'macos-arm64'],
                           files=sorted(entries, key=lambda entry: entry['path'])))
    if exact:
        require(read(source/MANIFEST) == manifest and digest(manifest) == pin['sha256'],
                'unexpected desktop asset manifest')
    return manifest


def copy_entries(source, dest, manifest, room_manifest=None, *, runtime=False):
    root(dest.absolute().parent)
    if runtime:
        root(dest.absolute())
        for category in SOURCES:
            if category != SC15:
                (dest/category).mkdir()
    else:
        dest.mkdir()
    for item in json.loads(manifest)['files']:
        rel = item['path']
        if runtime and rel == SC15:
            continue
        src = room_manifest if rel == SC15 and room_manifest else source/rel
        raw = read(src)
        require(digest(raw) == item['sha256'], 'input changed during copy')
        path = dest/rel
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(raw)
    if not runtime:
        with (dest/MANIFEST).open('xb') as stream:
            stream.write(manifest)
        describe(dest, dest/SC15, exact=True)


def create(source, room_manifest, store):
    manifest = describe(source, room_manifest, exact=False)
    key = digest(manifest)
    print('Desktop asset manifest SHA-256', key, flush=True)
    require(json.loads(read(PIN))['sha256'] == key, 'unreviewed bundle digest')
    copy_entries(source, store/key, manifest, room_manifest)


def acquire(store, dest):
    key = json.loads(read(PIN))['sha256']
    require(re.fullmatch('[a-f0-9]{64}', key), 'invalid digest pin')
    source = root(store.absolute())/key
    manifest = describe(source, source/SC15, exact=True)
    copy_entries(source, dest, manifest)
    print('Verified desktop asset manifest SHA-256', key)


def stage(source, dest):
    manifest = describe(source, source/SC15, exact=True)
    copy_entries(source, dest, manifest, runtime=True)
    print('Staged desktop asset manifest SHA-256', digest(manifest))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    build = commands.add_parser('create')
    build.add_argument('runtime', type=Path)
    build.add_argument('sc15_manifest', type=Path)
    build.add_argument('store', type=Path)
    build.set_defaults(action=lambda a: create(a.runtime, a.sc15_manifest, a.store))
    fetch = commands.add_parser('acquire')
    fetch.add_argument('store', type=Path)
    fetch.add_argument('dest', type=Path)
    fetch.set_defaults(action=lambda a: acquire(a.store, a.dest))
    args = parser.parse_args()
    try:
        args.action(args)
    except (ValueError, OSError, KeyError, TypeError):
        sys.exit('Desktop asset validation failed. Check pins, contents and fresh output paths.')

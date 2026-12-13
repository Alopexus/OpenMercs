"""Build private desktop terrain from a reviewed cache and ordered package roots."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import zlib


def require(condition, message):
    if not condition:
        raise ValueError(message)


def regular(path, directory=False):
    attrs = path.lstat()
    require(not path.is_symlink() and not getattr(attrs, 'st_file_attributes', 0) & 1024,
            f'linked input {path}')
    require(path.is_dir() if directory else path.is_file(), f'unexpected input {path}')
    return path


def root(value):
    path = Path(value)
    require(path.is_absolute() and '..' not in path.parts, 'absolute input directory required')
    for parent in reversed(path.parents):
        regular(parent, True)
    return regular(path, True)


def read(path):
    return regular(path).read_bytes()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encode(value):
    return (json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(',', ':')) + '\n').encode()


def checked_metadata(obj):
    # Keep gameplay, mesh identity, attribution and scene filtering intact.
    # Only the producer's workstation paths are stripped from exported metadata.
    for field in ('export', 'exports'):
        obj.get('provenance', {}).pop(field, None)
    report = obj.get('uv_pass', {}).get('report', {})
    for field in ('source', 'package'):
        report.pop(field, None)
    data = encode(obj)
    require(not re.search(rb'(?i)([a-z]:[/\\]|\\\\\\\\|mw-fleet-|/users/|/home/|private key-----)', data),
            'unreviewed origin path')
    return data


def validate_bc7(data, key, expected):
    require(len(data) >= 44 and len(data) == expected['bytes'], f'length mismatch {key}')
    magic, width, height, levels, stored, size = struct.unpack_from('<8sIII16sQ', data)
    require(magic == b'MBC7Z\0\0\x01' and stored.hex() == key, f'bad header {key}')
    require(width == height == expected['size'] and width in (256, 512, 1024, 2048, 4096)
            and levels == width.bit_length(), f'bad dimensions {key}')
    length = sum(16 * max(1, width >> (i+2))**2 for i in range(levels))
    require(size == length and size + 44 == expected['plain_bytes'], f'bad mip chain {key}')
    inflate = zlib.decompressobj(-15)
    blocks = inflate.decompress(data[44:], length + 1)
    require(len(blocks) == length and inflate.eof and not inflate.unused_data,
            f'invalid compressed texture {key}')


def textures(cache):
    traced = json.loads(read(cache/'traced.json'))
    require(traced['format'] == 1 and traced['maps'], 'missing traced exclusions')
    excluded = {item['key'] for item in traced['maps']}
    shipped = {}
    for scene in sorted(regular(cache/'manifest', True).glob('*.json')):
        meta = json.loads(read(scene))
        require(not meta['failed'], f'incomplete bake {scene.name}')
        for item in meta['maps']:
            key = item['key']
            require(re.fullmatch('[0-9a-f]{32}', key), 'invalid texture key')
            if item['shipped'] is False:
                excluded.add(key)
                continue
            require(item['shipped'] is True and item['traced_from_the_original'] is False
                    and item['original'] is None, f'not a shippable texture {key}')
            info = {field: item[field] for field in ('size', 'bytes', 'plain_bytes')}
            require(shipped.setdefault(key, info) == info, f'conflicting bake {key}')
    require(shipped and not excluded.intersection(shipped), 'traced or empty bake')
    yield 'traced.json', checked_metadata(traced)
    for key, info in sorted(shipped.items()):
        name = key + '.bc7z'
        data = read(cache/name)
        validate_bc7(data, key, info)
        yield name, data


def world_files(folder):
    models = 0
    for package in sorted(folder.iterdir()):
        if not package.is_dir():
            continue
        regular(package, True)
        if not (package/'model.glb').exists() and not (package/'remake.json').exists():
            continue
        require(re.fullmatch(r'[a-zA-Z0-9_.-]+', package.name), 'invalid package directory')
        meta = json.loads(read(package/'remake.json'))
        require(meta['format'] == 'openmercs-world-remake' and meta['version'] == 1,
                f'unrecognised package {package.name}')
        model = read(package/'model.glb')
        require(len(model) >= 12 and struct.unpack_from('<4sII', model) == (b'glTF', 2, len(model)),
                f'invalid model {package.name}')
        models += 1
        yield package.name + '/remake.json', checked_metadata(meta)
        yield package.name + '/model.glb', model
        if (package/'sheet-lod.json').exists() or (package/'sheet-lod.bin').exists():
            lod = json.loads(read(package/'sheet-lod.json'))
            sidecar = read(package/'sheet-lod.bin')
            require(lod['format'] == 'openmercs-sheet-lod' and lod['package'] == package.name
                    and lod['source_sha256'] == digest(model) and lod['sidecar_sha256'] == digest(sidecar),
                    f'unmatched terrain sidecar {package.name}')
            yield package.name + '/sheet-lod.json', checked_metadata(lod)
            yield package.name + '/sheet-lod.bin', sidecar
    require(models, 'empty world root')


def identity(entries):
    # The order of roots is encoded in the relative names. No author paths in this lock.
    index = {item['path']: item['sha256'] for item in entries
             if item['path'].startswith(('world-packages/', 'texture-cache-bc7/'))}
    return dict(files=len(index), sha256=digest(encode(index)))


def check_world(entries):
    expected = json.loads(Path(__file__).with_name('world-lock.json').read_bytes())
    require(identity(entries) == expected and expected['files'] > 0,
            'missing or changed desktop world assets, review the ordered inputs and lock')


def check_release(entries):
    """Also bind the four rooms in signed desktop payloads to the reviewed SC15 files."""
    check_world(entries)
    rooms = {item['path']: item['sha256'] for item in entries
             if item['path'].startswith('shell-environments/')}
    pin = json.loads(Path(__file__).with_name('desktop-assets.json').read_bytes())
    require(len(rooms) == 243 and digest(encode(rooms)) == pin['rooms_sha256'],
            'missing or changed desktop rooms')
    require(len({item['path'].casefold() for item in entries}) == len(entries),
            'duplicate release asset')


def stage(config, out, audit=False):
    spec = json.loads(read(config))
    cache = root(spec['cache'])
    folders = [root(name) for name in spec['roots']]
    require(0 < len(folders) <= 99 and len(set(folders)) == len(folders), 'bad world root order')
    root(out.absolute())
    sources = [('texture-cache-bc7', textures(cache))]
    sources.extend((f'world-packages/{i:02}-root', world_files(folder))
                   for i, folder in enumerate(folders, 1))
    entries = []
    seen = set()
    for name in ('world-packages', 'texture-cache-bc7'):
        (out/name).mkdir()
    for prefix, files in sources:
        for name, data in files:
            rel = prefix + '/' + name
            require(rel.casefold() not in seen, f'duplicate asset {rel}')
            seen.add(rel.casefold())
            path = out/rel
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open('xb') as stream:
                stream.write(data)
            entries.append(dict(path=rel, sha256=digest(data)))
        print(prefix, len(entries), 'files staged so far', flush=True)
    if not audit:
        check_world(entries)
    return identity(entries)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('config', type=Path)
    parser.add_argument('runtime', type=Path)
    parser.add_argument('--audit-new-inputs', action='store_true',
                        help='propose a lock for independent review, never sign or publish')
    args = parser.parse_args()
    print(json.dumps(stage(args.config, args.runtime, args.audit_new_inputs)))

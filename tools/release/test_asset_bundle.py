"""Offline tests. The small synthetic inventories never modify a release pin."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import asset_bundle as bundle
import prepare
from world_payload import check_release, digest, encode, identity


class DesktopAssets(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name).resolve()
        self.source = self.base/'input'
        self.store = self.base/'store'
        self.store.mkdir()
        self.dest = self.base/'new'
        rooms = []
        for i in range(243):
            name = ('office', 'dropship', 'spaceport', 'mechbay')[i % 4] + f'/runtime/{i}.json'
            rooms.append(dict(path=name, bytes=2, sha256=digest(b'{}')))
            self.write('shell-environments/'+name, b'{}')
        self.write(bundle.SC15, encode(dict(files=rooms)))
        self.write('world-packages/01-root/p/model.glb', b'one')
        self.write('world-packages/02-root/p/model.glb', b'two')
        self.write('texture-cache-bc7/traced.json', b'{}')
        entries = [dict(path=f.relative_to(self.source).as_posix(), sha256=digest(f.read_bytes()))
                   for f in self.source.rglob('*') if f.is_file()]
        pin = self.base/'desktop-assets.json'
        config = dict(version='test', rooms_sha256=digest(encode(
            {'shell-environments/'+i['path']: i['sha256'] for i in rooms})))
        pin.write_bytes(encode(config))
        (self.base/'world-lock.json').write_bytes(encode(identity(entries)))
        for ctx in [patch.object(bundle, 'PIN', pin),
                    patch.object(prepare, 'ROOM_MANIFEST', digest((self.source/bundle.SC15).read_bytes())),
                    patch('world_payload.__file__', str(self.base/'world_payload.py'))]:
            ctx.start()
            self.addCleanup(ctx.stop)
        self.entries = entries
        manifest = bundle.describe(self.source, self.source/bundle.SC15, exact=False)
        self.key = digest(manifest)
        pin.write_bytes(encode(dict(config, sha256=self.key)))
        bundle.create(self.source, self.source/bundle.SC15, self.store)
        self.tree = self.store/self.key

    def write(self, rel, data):
        dst = self.source/rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_bytes(data)

    def test_round_trip_and_fresh_destinations(self):
        bundle.acquire(self.store, self.dest)
        with self.assertRaises(FileExistsError):
            bundle.acquire(self.store, self.dest)
        with self.assertRaises(FileExistsError):
            bundle.create(self.source, self.source/bundle.SC15, self.store)
        staged = self.base/'runtime'
        staged.mkdir()
        bundle.stage(self.dest, staged)
        self.assertFalse((staged/bundle.SC15).exists())
        self.assertFalse((staged/bundle.MANIFEST).exists())
        for item in self.entries:
            if item['path'] != bundle.SC15:
                self.assertEqual(digest((staged/item['path']).read_bytes()), item['sha256'])

    def test_missing_tampered_undeclared_and_reordered(self):
        for rel in [bundle.SC15, bundle.MANIFEST, 'world-packages/01-root/p/model.glb',
                    'texture-cache-bc7/traced.json', 'shell-environments/office/runtime/0.json']:
            path = self.tree/rel
            original = path.read_bytes()
            path.unlink()
            self.assertRejected()
            path.write_bytes(b'tampered')
            self.assertRejected()
            path.write_bytes(original)
        for rel in ('extra', 'world-packages/01-root/p/extra', 'texture-cache-bc7/player.bc7z'):
            path = self.tree/rel
            path.write_bytes(b'extra')
            self.assertRejected()
            path.unlink()
        a, b = [self.tree/f'world-packages/0{i}-root/p/model.glb' for i in (1, 2)]
        a.write_bytes(b'two')
        b.write_bytes(b'one')
        self.assertRejected()

    def assertRejected(self):
        with self.assertRaises((ValueError, OSError)):
            bundle.acquire(self.store, self.dest)
        self.assertFalse(self.dest.exists())

    def test_signing_checks_rooms_and_duplicates(self):
        check_release(self.entries)
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            check_release(self.entries + self.entries[:1])
        with self.assertRaisesRegex(ValueError, 'rooms'):
            check_release([e for e in self.entries if not e['path'].startswith('shell-environments/')])


class InputPolicy(unittest.TestCase):
    def test_unsafe_components(self):
        for name in ('..', '.', 'X:', 'a:b', 'NUL.txt', 'COM1', 'a.', 'a ', '/tmp', 'a/b', 'a\\b'):
            with self.subTest(name=name), self.assertRaises(ValueError):
                bundle.checked_name(name)

    def test_no_implicit_tracking_fallback(self):
        with self.assertRaisesRegex(ValueError, 'select exactly one'):
            prepare.prepare(None, None, None, False)

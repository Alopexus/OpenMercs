"""Synthetic mobile verification. No APK, player archive, GPU or encoder needed."""
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch
import zlib

import android_assets as mobile
import pack


def deflate(data):
    obj = zlib.compressobj(wbits=-15)
    return obj.compress(data) + obj.flush()


class AndroidTextures(unittest.TestCase):
    def test_world_stream_matches_key_shape_and_mips(self):
        raw = bytes(48)  # 4x4, 2x2, 1x1
        key = bytes(range(16))
        data = struct.pack('<8sIII16sQ', b'MASTC\0\0\x01', 4, 4, 3, key, 48) + deflate(raw)
        item = dict(size=4, key=key.hex(), bytes=len(data), plain_bytes=92)
        mobile.validate_world(data, item)
        for broken in [data[:-1], data+b'!', b'MBC7Z'+data[5:], data[:20]+bytes(16)+data[36:],
                       data[:44]+deflate(bytes(49)), data[:44]+deflate(bytes(47))]:
            with self.assertRaises((ValueError, zlib.error)):
                mobile.validate_world(broken, dict(item, bytes=len(broken)))
        with self.assertRaises(ValueError):
            mobile.validate_world(data, dict(item, size=8))

    def test_hdr_matches_on_disk_source_and_kind(self):
        source = zlib.compress(struct.pack('<II', 4, 4) + bytes(128))
        header = struct.pack('<8sIIIIB32sQ', b'MLASTC\0\x01', 4, 4, 3, 1, 3,
                             bytes.fromhex(mobile.digest(source)), 48)
        data = header + deflate(bytes(48))
        mobile.validate_room(data, 3, source, compressed=True)
        for kind, original in [(2, source), (3, source+b'!')]:
            with self.assertRaises(ValueError):
                mobile.validate_room(data, kind, original, compressed=True)

    def test_skip_animated_bases_and_non_block_channels(self):
        with tempfile.TemporaryDirectory() as tmp:
            rooms = Path(tmp)
            folder = rooms/'office/runtime'
            folder.mkdir(parents=True)
            (folder/'blank.rgba16f').write_bytes(struct.pack('<II', 1, 1))
            (folder/'normal.png').write_bytes(b'\x89PNG\r\n\x1a\n'+bytes(8)+struct.pack('>II', 8, 4))
            channels = dict(base=dict(file='video.png'), normal=dict(file='normal.png'),
                            emission=dict(file='blank.rgba16f'))
            (folder/'scene.json').write_bytes(mobile.encode(dict(
                batches=[dict(id=i, channels=channels) for i in ('screen-a','video-b','sign')],
                flipbooks=[dict(batch='sign')])))
            self.assertEqual(mobile.room_channels(rooms), {Path('office/runtime/normal.png'): 2})


class AndroidStore(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.store = self.root/'store'
        self.store.mkdir()
        self.output = self.root/'new'
        self.files = [('world-packages/01-root/p/model.glb', b'one'),
                      ('world-packages/02-root/p/model.glb', b'two'),
                      ('texture-cache-astc/test.astcz', b'block'),
                      ('shell-environments/office/runtime/scene.json', b'{}'),
                      ('shell-music/01 Töne (mix).opus', b'notes')]
        self.entries = [mobile.entry(path, data) for path, data in self.files]
        self.pin = self.root/'android-assets.json'
        lock = mobile.identity(self.entries)
        self.pin.write_bytes(mobile.encode(lock))
        self.bundle = self.store/lock['sha256']
        ctx = patch.object(mobile, 'LOCK', self.pin)
        ctx.start()
        self.addCleanup(ctx.stop)
        with patch.object(mobile, 'inputs', return_value=self.files):
            mobile.create(None, None, None, None, self.store)

    def test_acquire_agrees_with_pack_and_refuses_reuse(self):
        mobile.acquire(self.store, self.output)
        self.assertEqual(mobile.verify(self.output), mobile.manifest(self.entries))
        with self.assertRaises(FileExistsError):
            mobile.acquire(self.store, self.output)
        with patch.object(pack, '__file__', str(self.root/'pack.py')):
            signed = [dict(path='OpenMercs.apk'), dict(path='version.txt')] + self.entries
            pack.check_android(signed)
            with self.assertRaises(ValueError):
                pack.check_android([signed[0],signed[0]]+self.entries)
            with self.assertRaises(ValueError):
                pack.check_android([signed[1],signed[1]]+self.entries)
            with self.assertRaises(ValueError):
                pack.check_android(signed[:-1])

    def test_reject_extra_missing_reordered_and_mutated(self):
        runtime = self.bundle/'runtime'
        extra = runtime/'texture-cache-astc/player.astcz'
        extra.write_bytes(b'unexpected')
        self.assertRejected()
        extra.unlink()
        first, second = [runtime/path for path, data in self.files[:2]]
        first.unlink()
        self.assertRejected()
        first.write_bytes(b'two')
        second.write_bytes(b'one')
        self.assertRejected()
        first.write_bytes(b'one')
        second.write_bytes(b'two')
        (self.bundle/'manifest.json').write_bytes(b'{}')
        self.assertRejected()

    def assertRejected(self):
        with self.assertRaises(ValueError):
            mobile.acquire(self.store, self.output)
        self.assertFalse(self.output.exists())

    def test_duplicate_case(self):
        with self.assertRaises(ValueError):
            mobile.identity(self.entries+[dict(self.entries[0], path=self.entries[0]['path'].upper())])

    def test_create_rejects_unapproved_sources_before_writing(self):
        empty = self.root/'empty'
        empty.mkdir()
        with patch.object(mobile, 'inputs', return_value=self.files[:-1]):
            with self.assertRaisesRegex(ValueError, 'unreviewed'):
                mobile.create(None, None, None, None, empty)
        self.assertEqual(list(empty.iterdir()), [])

    def test_rejects_unreviewed_bake_records(self):
        cache = self.root/'cache'
        (cache/'manifest').mkdir(parents=True)
        (cache/'manifest'/'a.json').write_bytes(b'{}')
        with self.assertRaisesRegex(ValueError, 'bake records'):
            list(mobile.recipes(cache, self.root))

"""Offline packaging regressions. Run with unittest from tools/release."""
import json
from pathlib import Path
import struct
import tempfile
import unittest
import zlib

from pack import fixture_key, pack
from world_payload import checked_metadata, digest, identity, textures, world_files
import settings

RULES, PROTOCOL = settings.load().rules, settings.load().protocol


class PayloadTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.key = '1' * 32
        self.scene = self.root / 'manifest/scene.json'
        self.scene.parent.mkdir()
        levels = 9
        size = sum(16 * max(1, 256 >> (i + 2))**2 for i in range(levels))
        header = struct.pack('<8sIII16sQ', b'MBC7Z\0\0\x01', 256, 256, levels, bytes.fromhex(self.key), size)
        compressor = zlib.compressobj(wbits=-15)
        blob = header + compressor.compress(bytes(size)) + compressor.flush()
        self.block = self.root / (self.key + '.bc7z')
        self.block.write_bytes(blob)
        self.item = dict(key=self.key, shipped=True, traced_from_the_original=False,
                         original=None, size=256, bytes=len(blob), plain_bytes=44+size)
        self.scene.write_text(json.dumps(dict(maps=[self.item], failed=[])))
        self.exclusion = self.root / 'traced.json'
        self.exclusion.write_text(json.dumps(dict(format=1, maps=[dict(key='0'*32)])))

    def test_only_approved_maps(self):
        (self.root/'extra.bc7z').write_bytes(b'unknown')
        (self.root/'secret.key').write_bytes(b'unknown')
        self.assertEqual(list(dict(textures(self.root))), ['traced.json', self.block.name])

    def test_missing_malformed_or_traced(self):
        self.exclusion.write_text(json.dumps(dict(format=1, maps=[dict(key=self.key)])))
        with self.assertRaisesRegex(ValueError, 'traced'):
            list(textures(self.root))
        self.exclusion.write_text(json.dumps(dict(format=1, maps=[dict(key='0'*32)])))
        data = self.block.read_bytes()
        self.block.write_bytes(b'!' + data[1:])
        with self.assertRaisesRegex(ValueError, 'header'):
            list(textures(self.root))
        self.block.unlink()
        with self.assertRaises(FileNotFoundError):
            list(textures(self.root))

    def test_unshippable_claim(self):
        self.item['traced_from_the_original'] = True
        self.scene.write_text(json.dumps(dict(maps=[self.item], failed=[])))
        with self.assertRaisesRegex(ValueError, 'shippable'):
            list(textures(self.root))

    def test_order_and_bytes_are_pinned(self):
        a = dict(path='world-packages/01-root/p/model.glb', sha256='1'*64)
        b = dict(path='world-packages/02-root/p/model.glb', sha256='2'*64)
        self.assertEqual(identity([a,b]), identity([b,a]))
        self.assertNotEqual(identity([a,b]), identity([dict(a,sha256=b['sha256']),dict(b,sha256=a['sha256'])]))
        self.assertNotEqual(identity([a,b]), identity([a]))

    def test_private_metadata(self):
        obj = dict(provenance=dict(export='D:/scratch/path', author='Art'), scenes=['abc'])
        self.assertEqual(json.loads(checked_metadata(obj)), dict(provenance=dict(author='Art'), scenes=['abc']))
        with self.assertRaisesRegex(ValueError, 'origin'):
            checked_metadata(dict(unknown='D:/scratch/path'))

    def test_lod_matches_its_model(self):
        package = self.root/'models'/'test'
        package.mkdir(parents=True)
        model = struct.pack('<4sII', b'glTF', 2, 12)
        (package/'model.glb').write_bytes(model)
        (package/'remake.json').write_text(json.dumps(dict(format='openmercs-world-remake',version=1)))
        (package/'sheet-lod.json').write_text(json.dumps(dict(format='openmercs-sheet-lod',package='test',
            source_sha256=digest(model),sidecar_sha256=digest(b'lod'))))
        (package/'sheet-lod.bin').write_bytes(b'lod')
        self.assertEqual(len(list(world_files(package.parent))),4)
        (package/'sheet-lod.bin').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'sidecar'):
            list(world_files(package.parent))

    def test_no_incomplete_desktop_signature(self):
        key = self.root/'review.key'
        fixture_key(key)
        for target in ['windows-x64','macos-arm64','linux-x64']:
            source = self.root/target
            source.mkdir()
            for exe in ['client','bot','server','launcher','update']:
                (source/('mercs-'+exe+('.exe' if target=='windows-x64' else ''))).write_bytes(b'fixture')
            for channel,fixture,ok in [('local',False,False),('preview',True,False),('local',True,True)]:
                out = self.root/(target+channel+str(fixture))
                args = (source,out,'1.0.0-rc.1','a'*40,key,target,1000001,RULES,PROTOCOL,channel,1024)
                if ok:
                    pack(*args,fixture_only=fixture)
                else:
                    with self.assertRaises(ValueError):
                        pack(*args,fixture_only=fixture)
                self.assertEqual((out/(target+'.sig')).is_file(),ok)

    def test_full_runtime_requires_both_helpers_before_signing(self):
        key = self.root/'review.key'
        fixture_key(key)
        for omitted in ('addons','smacker'):
            source = self.root/('missing-'+omitted)
            source.mkdir()
            for exe in ('client','bot','server','launcher','update','addons','smacker'):
                if exe != omitted:
                    (source/('mercs-'+exe+'.exe')).write_bytes(b'fixture')
            out = self.root/('out-'+omitted)
            with self.assertRaisesRegex(ValueError, 'missing mercs-'+omitted):
                pack(source,out,'1.0.0','a'*40,key,'windows-x64',1,RULES,PROTOCOL,'local',1024)
            self.assertFalse((out/'windows-x64.sig').exists())

    def test_shell_manifest_must_match_before_copy(self):
        from prepare import stage_rooms
        (self.root/'runtime-manifest.json').write_bytes(b'{}')
        with self.assertRaisesRegex(ValueError, 'unexpected shell runtime manifest'):
            stage_rooms(self.root, self.root/'out', self.fail)

    def test_no_edition_cache_or_original_companions_in_packages(self):
        key = self.root/'review.key'
        fixture_key(key)
        for filename in ('local.celpack','DATABASE.MW2','SKYGND.PAR','map.MWM','MW2.PRJ','identity.dpapi','identity.p12','identity.jks','identity.keystore'):
            source = self.root/('source-'+filename)
            (source/'remake').mkdir(parents=True)
            (source/'remake'/filename).write_bytes(b'fixture')
            with self.assertRaisesRegex(ValueError, 'protected input'):
                pack(source,self.root/('out-'+filename),'1.0.0','a'*40,key,
                     'windows-x64',1,RULES,PROTOCOL,'local',1024,fixture_only=True)

    def test_production_channels_are_bound_to_release_type(self):
        for version,channel in [('1.0.0','preview'),('1.0.0-rc.1','stable'),('1.0.0','unknown')]:
            with self.assertRaisesRegex(ValueError, 'channel does not match'):
                pack(self.root,self.root/'out',version,'a'*40,self.root/'never-read',
                     'windows-x64',1,RULES,PROTOCOL,channel,1024)

    def test_every_desktop_notice_matches_about(self):
        import re
        root = Path(__file__).resolve().parents[2]
        source = (root/'crates/mercs-shell/src/about.rs').read_text(encoding='utf-8')
        notice = (root/'tools/release/NOTICE.txt').read_text(encoding='utf-8')
        for name in ('STATUS','SCOPE','RIGHTS','ENGINE'):
            value = re.search('pub const '+name+r': &str = "([^"]+)"',source)[1]
            self.assertIn(value,notice)
        credits = re.findall(r'    "([^"]+)",',source.split('pub const CREDITS:')[1].split('];')[0])
        self.assertEqual(len(credits),3)
        self.assertIn(chr(10).join(credits),notice)
        self.assertIn('licences/COPYING',notice)
        self.assertNotIn('pending',notice)

    def test_stable_updater_must_match_the_reviewed_build_and_feed(self):
        from check_updater import verify
        ok = dict(build='a'*10,version='1.0.0',channel='stable',
                  repository='Alopexus/OpenMercs',key_ids=['b'*16])
        args = ('a'*40,'1.0.0','stable','b'*16)
        verify(ok,*args)
        for change in [dict(channel='local'),dict(version='1.0.0-rc.1'),
                       dict(build='bad'),dict(repository='other/repo'),dict(key_ids=[])]:
            with self.assertRaises(ValueError):
                verify({**ok,**change},*args)

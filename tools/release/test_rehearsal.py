"""Isolated fixtures, no production keys, releases, receipts or network."""
from pathlib import Path
import tempfile
import unittest

from cryptography.exceptions import InvalidSignature

from check_updater import verify
from pack import fixture_key, pack
from rehearsal import report


class RehearsalTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.key = self.root / 'fixture.key'
        fixture_key(self.key)
        self.public = self.key.with_suffix('.pub').read_text()
        self.sha = 'f' * 40
        self.runtime = self.root / 'runtime'
        self.runtime.mkdir()
        (self.runtime / 'OpenMercs.apk').write_bytes(b'fixture')
        self.dest = self.root / 'deliver'
        self.args = (self.runtime, self.dest, '1.0.0', self.sha, self.key, 'android-arm64', 1000002, 145, 31)

    def test_review_apk_cannot_be_signed_as_distribution(self):
        for fixture in (True, False):
            with self.assertRaisesRegex(ValueError, 'local channel|ASTC'):
                pack(*self.args, 'stable', 8, fixture_only=fixture)
            self.assertFalse((self.dest / 'android-arm64.sig').exists())

    def test_disposable_report_and_mutations(self):
        pack(*self.args, 'local', 8, fixture_only=True)
        (self.dest / 'OpenMercs.apk').write_bytes(b'fixture')
        (self.dest / 'android-arm64-bom.json').write_bytes(b'{}')
        args = (self.dest, 'android-arm64', self.sha, '1.0.0', self.public)
        row = report(*args)
        self.assertTrue(row['fixture_only'])
        self.assertIsNone(row['production_bundle'])
        with self.assertRaisesRegex(ValueError, 'identity'):
            report(self.dest, 'android-arm64', 'd' * 40, '1.0.0', self.public)
        extra = self.dest / 'undeclared'
        extra.touch()
        with self.assertRaisesRegex(ValueError, 'deliverables'):
            report(*args)
        extra.unlink()
        (self.dest / 'android-arm64-0000.pack').write_bytes(b'!' * 8)
        with self.assertRaisesRegex(ValueError, 'changed'):
            report(*args)
        (self.dest / 'android-arm64.json').write_bytes(b'{}')
        with self.assertRaises(InvalidSignature):
            report(*args)

    def test_linux_setup_and_standalone_updater_are_deliverables(self):
        runtime = self.root / 'linux'
        runtime.mkdir()
        for name in ('client', 'launcher', 'update', 'server', 'bot'):
            (runtime / ('mercs-' + name)).write_bytes(b'fixture')
        dest = self.root / 'linux-deliver'
        pack(runtime, dest, '1.0.0', self.sha, self.key, 'linux-x64', 1000002, 145, 31,
             'local', 8, fixture_only=True)
        names = ('OpenMercs-Setup-linux-x64.sh', 'mercs-update-linux-x64',
                 'OpenMercs-SDK-linux-x64.zip', 'linux-x64-bom.json')
        for name in names:
            (dest / name).write_bytes(b'fixture')
        args = (dest, 'linux-x64', self.sha, '1.0.0', self.public)
        self.assertEqual(report(*args)['native_signature'], 'none')
        for name in names[:3]:
            (dest / name).unlink()
            with self.assertRaisesRegex(ValueError, 'deliverables'):
                report(*args)
            (dest / name).write_bytes(b'fixture')

    def test_exact_trust_set(self):
        key, other = 'a' * 16, 'b' * 16
        info = dict(channel='stable', version='1.0.0', build=self.sha[:10],
                    repository='Alopexus/OpenMercs', key_ids=[key, other])
        args = (info, self.sha, '1.0.0', 'stable')
        verify(*args, other + ',' + key)
        for ids in (key, other, key + ',' + key, 'c' * 16):
            with self.assertRaises(ValueError):
                verify(*args, ids)

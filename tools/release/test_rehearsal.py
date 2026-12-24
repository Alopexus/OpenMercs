"""Isolated fixtures, no production keys, releases, receipts or network."""
import base64
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest

from cryptography.exceptions import InvalidSignature

from check_updater import verify
import gate
from pack import fixture_key, pack
from rehearsal import report
import settings

# The release this tree builds, and the oldest updater it must reach: the first
# Community Preview's, 1.0.0. One sequence a version from 1.0.1 on, in every channel.
SETTINGS = settings.load()
RELEASE, SEQUENCE = SETTINGS.version, SETTINGS.sequence
RULES, PROTOCOL = SETTINGS.rules, SETTINGS.protocol
INSTALLED_UPDATER = (1, 0, 0)


class ReleaseVersionTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.key = self.root / 'fixture.key'
        fixture_key(self.key)
        here = os.getcwd()
        os.chdir(Path(__file__).resolve().parents[2])
        self.addCleanup(os.chdir, here)

    def test_the_tree_names_the_release(self):
        self.assertEqual(gate.version('v' + RELEASE), RELEASE)

    def test_the_release_packs_and_rehearses_at_its_sequence(self):
        runtime = self.root / 'runtime'
        runtime.mkdir()
        for name in ('client', 'launcher', 'update', 'server', 'bot'):
            (runtime / ('mercs-' + name + '.exe')).write_bytes(b'fixture')
        dest = self.root / 'deliver'
        sha = 'e' * 40
        pack(runtime, dest, RELEASE, sha, self.key, 'windows-x64', SEQUENCE, RULES, PROTOCOL,
             'local', 8, fixture_only=True)
        manifest = json.loads((dest / 'windows-x64.json').read_bytes())
        self.assertEqual((manifest['version'], manifest['sequence']), (RELEASE, SEQUENCE))
        # The installed 1.0.0 updater refuses a manifest whose minimum
        # launcher is newer than itself.
        core = tuple(int(n) for n in manifest['minimum_launcher'].split('-')[0].split('.'))
        self.assertLessEqual(core, INSTALLED_UPDATER)
        for name in ('OpenMercs-Setup.exe', 'mercs-update.exe', 'OpenMercs-SDK-windows-x64.zip',
                     'windows-x64-bom.json'):
            (dest / name).write_bytes(b'fixture')
        public = self.key.with_suffix('.pub').read_text()
        setup = dest / 'OpenMercs-Setup.exe'
        setup.write_bytes(b'MZ program, fixture, more program')
        self.assertEqual(report(dest, 'windows-x64', sha, RELEASE, public)['sequence'], SEQUENCE)
        # No verifier, another one, and one that is not the packed runtime's.
        for held in (b'MZ program', b'MZ program, fixturE'):
            setup.write_bytes(held)
            with self.assertRaisesRegex(ValueError, 'carry the packed updater'):
                report(dest, 'windows-x64', sha, RELEASE, public)
        setup.write_bytes(b'MZ program, another')
        (dest / 'mercs-update.exe').write_bytes(b'another')
        with self.assertRaisesRegex(ValueError, 'carry the packed updater'):
            report(dest, 'windows-x64', sha, RELEASE, public)

    def test_the_update_pair_starts_from_the_installed_version(self):
        previous, sequence = SETTINGS.rehearse_from
        self.assertLess(settings.order(previous), settings.order(RELEASE))
        self.assertLess(sequence, SEQUENCE)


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
        self.args = (self.runtime, self.dest, RELEASE, self.sha, self.key, 'android-arm64', SEQUENCE, RULES, PROTOCOL)

    def test_review_apk_cannot_be_signed_as_distribution(self):
        for fixture in (True, False):
            with self.assertRaisesRegex(ValueError, 'local channel|ASTC'):
                pack(*self.args, 'stable', 8, fixture_only=fixture)
            self.assertFalse((self.dest / 'android-arm64.sig').exists())

    def test_disposable_report_and_mutations(self):
        pack(*self.args, 'local', 8, fixture_only=True)
        (self.dest / 'OpenMercs.apk').write_bytes(b'fixture')
        (self.dest / 'android-arm64-bom.json').write_bytes(b'{}')
        args = (self.dest, 'android-arm64', self.sha, RELEASE, self.public)
        row = report(*args)
        self.assertTrue(row['fixture_only'])
        self.assertIsNone(row['production_bundle'])
        with self.assertRaisesRegex(ValueError, 'identity'):
            report(self.dest, 'android-arm64', 'd' * 40, RELEASE, self.public)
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
        pack(runtime, dest, RELEASE, self.sha, self.key, 'linux-x64', SEQUENCE, RULES, PROTOCOL,
             'local', 8, fixture_only=True)
        names = ('OpenMercs-Setup-linux-x64.sh', 'mercs-update-linux-x64',
                 'OpenMercs-SDK-linux-x64.zip', 'linux-x64-bom.json')
        for name in names:
            (dest / name).write_bytes(b'fixture')
        def script(held, digest=None):
            block = base64.encodebytes(held).decode()
            return (f"exit 0\n: <<'__OPENMERCS_VERIFIER__'\n{digest or hashlib.sha256(held).hexdigest()}\n"
                    f"{block}__OPENMERCS_VERIFIER__\n").encode()
        setup = dest / names[0]
        setup.write_bytes(script(b'fixture'))
        args = (dest, 'linux-x64', self.sha, RELEASE, self.public)
        self.assertEqual(report(*args)['native_signature'], 'none')
        for name in names[:3]:
            held = (dest / name).read_bytes()
            (dest / name).unlink()
            with self.assertRaisesRegex(ValueError, 'deliverables'):
                report(*args)
            (dest / name).write_bytes(held)
        for wrong in (b'exit 0\n', script(b'another'), script(b'fixture', 'a' * 64), script(b'fixture')[:-3],
                      script(b'fixture') * 2):
            setup.write_bytes(wrong)
            with self.assertRaisesRegex(ValueError, 'carry the packed updater'):
                report(*args)

    def test_exact_trust_set(self):
        key, other = 'a' * 16, 'b' * 16
        info = dict(channel='stable', version='1.0.0', build=self.sha[:10],
                    repository='Alopexus/OpenMercs', key_ids=[key, other])
        args = (info, self.sha, '1.0.0', 'stable')
        verify(*args, other + ',' + key)
        for ids in (key, other, key + ',' + key, 'c' * 16):
            with self.assertRaises(ValueError):
                verify(*args, ids)

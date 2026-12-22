"""Only synthetic keys. No operator key, release or network access."""
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import unittest
from unittest.mock import patch

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
import protected_key
import pack
import settings

RULES, PROTOCOL = settings.load().rules, settings.load().protocol


class UpdateSigning(unittest.TestCase):
    def test_verification_rejects_mismatched_public_key(self):
        with TemporaryDirectory() as td:
            folder = Path(td).resolve()
            path = folder/'fixture.dpapi'
            key = Ed25519PrivateKey.generate()
            path.write_bytes(b'test-only-placeholder')
            path.with_suffix('.pub').write_text('0'*64, encoding='ascii')
            with patch.object(protected_key, '_dpapi',
                              return_value=protected_key.LABEL + key.private_bytes_raw()):
                with self.assertRaisesRegex(ValueError, 'Public key mismatch'):
                    protected_key.load(path)

    def test_rejects_repo_path(self):
        with TemporaryDirectory() as td:
            folder = Path(td).resolve()
            (folder/'.git').mkdir()
            with self.assertRaises(ValueError):
                protected_key.check_path(folder/'test.dpapi')

    @unittest.skipUnless(os.name == 'nt', 'CurrentUser DPAPI runs on Windows')
    def test_disposable_account_key_round_trip_and_overwrite(self):
        with TemporaryDirectory() as td:
            path = Path(td).resolve()/'test.dpapi'
            protected_key.create(path)
            first = path.read_bytes()
            key = protected_key.load(path)
            self.assertNotIn(key.private_bytes_raw(), first)
            with self.assertRaises(FileExistsError):
                protected_key.create(path)
            self.assertEqual(path.read_bytes(), first)
            path.write_bytes(first[:-1])
            with self.assertRaises((OSError, ValueError)):
                protected_key.load(path)

    def test_refuse_key_under_runtime_before_reading_it(self):
        with TemporaryDirectory() as td:
            d = Path(td)
            with self.assertRaisesRegex(ValueError, 'outside the package'):
                pack.pack(d,d/'output','1.0.0','a'*40,d/'remake'/'key.data',
                          'windows-x64',1,RULES,PROTOCOL,'local',1024)
            self.assertFalse((d/'output').exists())

    def test_refuse_invalid_protocol_before_opening_signer(self):
        with TemporaryDirectory() as td:
            d = Path(td)
            for rules, protocol in ((RULES-1,PROTOCOL), (RULES,PROTOCOL-1)):
                with self.assertRaisesRegex(ValueError, 'rules or protocol'):
                    pack.pack(d,d/'output','1.0.0','a'*40,d/'absent.key',
                              'windows-x64',1,rules,protocol,'local',1024)
            self.assertFalse((d/'output').exists())


class AndroidSigning(unittest.TestCase):
    def test_distribution_identity_is_independent_of_content_lock(self):
        from android_identity import require_identity
        app = 'com.example.game'
        cert = 'c' * 64
        info = f"package: name='{app}' versionCode='123' versionName='1.0.0'\nnative-code: 'arm64-v8a'\n"
        signature = 'Signer #1 certificate SHA-256 digest: ' + cert + '\n'
        require_identity(info, signature, app, cert, '1.0.0', 123)
        for wrong, sig, package in [
            (info, signature, 'com.example.other'),
            (info.replace(app, 'com.openmercs.review.remade'), signature, 'com.openmercs.review.remade'),
            (info.replace('123','124'), signature, app),
            (info + 'application-debuggable\n', signature, app),
            (info.replace('arm64-v8a','x86'), signature, app),
            (info, signature.replace(cert, 'a'*64), app),
            (info, signature+signature, app),
        ]:
            with self.assertRaises(ValueError):
                require_identity(wrong, sig, package, cert, '1.0.0', 123)

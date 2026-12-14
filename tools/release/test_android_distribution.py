"""Synthetic Android signer reports. No signing keys or SDK required."""
import unittest

from android_identity import require_distribution


class DistributionTests(unittest.TestCase):
    def test_stable_identity_and_expected_version(self):
        app = 'com.openmercs.game'
        cert = 'd' * 64
        info = ("package: name='com.openmercs.game' versionCode='1000003' versionName='1.0.0'\n"
                "application: label='OpenMercs' icon='res/mipmap/openmercs.png'\n"
                "launchable-activity: name='com.openmercs.review.gl1.Launcher'\n"
                "native-code: 'arm64-v8a'\n")
        signatures = ('Verified using v2 scheme (APK Signature Scheme v2): true\n'
                      'Verified using v3 scheme (APK Signature Scheme v3): true\n'
                      'Signer #1 certificate SHA-256 digest: ' + cert + '\n')
        require_distribution(info, signatures, app, cert, '1.0.0', 1000003)
        newer = info.replace('1000003', '1000004').replace('1.0.0', '1.0.1')
        require_distribution(newer, signatures, app, cert, '1.0.1', 1000004)
        for alias in ('com.openmercs.review.gl1', 'com.openmercs.review.remade', 'org.other.game'):
            with self.assertRaises(ValueError):
                require_distribution(info.replace(app, alias), signatures, alias, cert, '1.0.0', 1000003)
        for invalid in (info.replace('res/mipmap/openmercs.png', ''),
                        info.replace('openmercs.png', 'other.png'), newer, info.replace('1000003', '1000002'),
                        info.replace('OpenMercs', 'OpenMercs Review'),
                        info.replace('gl1.Launcher', 'game.Launcher'), info + 'application-debuggable'):
            with self.assertRaises(ValueError):
                require_distribution(invalid, signatures, app, cert, '1.0.0', 1000003)
        for invalid in (signatures.replace(cert, 'a' * 64), signatures * 2,
                        signatures.replace('true', 'false'), signatures.replace('v3', 'v1')):
            with self.assertRaises(ValueError):
                require_distribution(info, invalid, app, cert, '1.0.0', 1000003)

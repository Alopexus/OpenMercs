"""Verify distribution APK identity before signing an update or promoting a draft."""
import os
from pathlib import Path
import re
import subprocess


def require_identity(badging, signatures, package, certificate, version, code):
    if (not re.fullmatch(r'[A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z][A-Za-z0-9_]*)+', package)
            or package.startswith('com.openmercs.review.')
            or not re.fullmatch(r'[a-f0-9]{64}', certificate)):
        raise ValueError('approved Android distribution identity required')
    found = re.findall(r"^package: name='([^']+)' versionCode='(\d+)' versionName='([^']+)'",
                       badging, re.M)
    if (found != [(package, str(code), version)] or 'application-debuggable' in badging
            or re.findall(r'^native-code: (.*)$', badging, re.M) != ["'arm64-v8a'"]):
        raise ValueError('Android package, ABI or release version mismatch')
    signers = re.findall(r'^Signer #\d+ certificate SHA-256 digest: (\S+)$', signatures, re.M)
    if signers != [certificate]:
        raise ValueError('Android distribution signer mismatch')


def require_distribution(badging, signatures, package, certificate, version, code):
    if package != 'com.openmercs.game':
        raise ValueError('unexpected Android application ID')
    require_identity(badging, signatures, package, certificate, version, code)
    if (re.findall(r"^application: label='([^']*)'", badging, re.M) != ['OpenMercs']
            or re.findall(r"^application: .*?icon='([^']*)'", badging, re.M) != ['res/mipmap/openmercs.png']
            or re.findall(r"^launchable-activity: name='([^']*)'", badging, re.M)
            != ['com.openmercs.review.gl1.Launcher']):
        raise ValueError('Android label or launcher mismatch')
    for scheme in ('v2', 'v3'):
        if not re.search(r'^Verified using '+scheme+r' scheme[^\r\n]*: true$', signatures, re.M):
            raise ValueError('Android release signature scheme missing')


def verify_apk(apk, version, code):
    """Use the trusted host's SDK. Never run a program supplied in the draft."""
    names = ('ANDROID_HOME', 'JAVA_HOME', 'OPENMERCS_ANDROID_ID', 'OPENMERCS_ANDROID_CERT_SHA256')
    if not all(os.environ.get(name) for name in names):
        raise ValueError('Android SDK, JDK and approved distribution identity required')
    sdk = Path(os.environ['ANDROID_HOME']) / 'build-tools' / '36.0.0'
    jdk = Path(os.environ['JAVA_HOME']) / 'bin'
    if not sdk.is_absolute() or not jdk.is_absolute():
        raise ValueError('absolute Android SDK and JDK paths required')
    suffix = '.exe' if os.name == 'nt' else ''

    def inspect(*args):
        result = subprocess.run([*args, apk.resolve()], capture_output=True, text=True,
                                errors='replace', timeout=120)
        if result.returncode:
            raise ValueError('Android distribution APK inspection failed')
        return result.stdout

    if os.environ['OPENMERCS_ANDROID_ID'] != 'com.openmercs.game':
        raise ValueError('expected the permanent Android application ID')
    badging = inspect(sdk / ('aapt2'+suffix), 'dump', 'badging')
    signatures = inspect(jdk / ('java'+suffix), '-jar', sdk / 'lib/apksigner.jar',
                         'verify', '--verbose', '--print-certs')
    require_distribution(badging, signatures, os.environ[names[2]], os.environ[names[3]].lower(), version, code)

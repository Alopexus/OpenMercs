"""Verify the disposable local manifest and record the hosted fixture inventory."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

from gate import carries, digest
import settings


def report(folder, target, sha, version, public):
    data = (folder / (target + '.json')).read_bytes()
    key = bytes.fromhex(public)
    Ed25519PublicKey.from_public_bytes(key).verify((folder / (target + '.sig')).read_bytes(), data)
    manifest = json.loads(data)
    release = settings.load()
    identity = dict(channel='local', target=target, revision=sha, build=sha[:10],
                    version=version, sequence=release.sequence, protocol=release.protocol,
                    rules=release.rules, sdk=1, master=1,
                    key_id=hashlib.sha256(key).hexdigest()[:16])
    if any(manifest[k] != v for k, v in identity.items()):
        raise ValueError('unexpected fixture identity')
    expected = {target + suffix for suffix in ('.json', '.sig', '-bom.json')}
    expected.update({
        'windows-x64': {'OpenMercs-Setup.exe', 'mercs-update.exe', 'OpenMercs-SDK-windows-x64.zip'},
        'macos-arm64': {f'OpenMercs-{version}-macos-arm64.dmg', 'OpenMercs-SDK-macos-arm64.zip'},
        'linux-x64': {'OpenMercs-Setup-linux-x64.sh', 'mercs-update-linux-x64', 'OpenMercs-SDK-linux-x64.zip'},
        'android-arm64': {'OpenMercs.apk'},
    }[target])
    for i, part in enumerate(manifest['parts']):
        name = f'{target}-{i:04}.pack'
        if part['name'] != name or part['size'] != (folder / name).stat().st_size:
            raise ValueError('unexpected fixture part')
        expected.add(name)
    if not manifest['parts'] or expected != {p.name for p in folder.iterdir()}:
        raise ValueError('unexpected deliverables')
    checks = {name: digest(folder / name) for name in sorted(expected)}
    if any(checks[p['name']] != p['sha256'] for p in manifest['parts']):
        raise ValueError('changed fixture part')
    staged = {entry['path']: entry['sha256'] for entry in manifest['files']}
    for system, setup, updater, packed in (
            ('windows-x64', 'OpenMercs-Setup.exe', 'mercs-update.exe', 'mercs-update.exe'),
            ('linux-x64', 'OpenMercs-Setup-linux-x64.sh', 'mercs-update-linux-x64', 'mercs-update')):
        if target == system and (checks[updater] != staged[packed] or not carries(folder / setup, folder / updater)):
            raise ValueError('the setup does not carry the packed updater')
    return dict(**identity, fixture_only=True, production_bundle=None,
                native_signature={'android-arm64':'disposable','macos-arm64':'ad-hoc',
                                  'windows-x64':'unsigned','linux-x64':'none'}[target], sha256=checks)


if __name__ == '__main__':
    folder = Path(sys.argv[1])
    target = os.environ['TARGET']
    row = report(folder, target, os.environ['SHA'], os.environ['TAG'][1:], os.environ['OPENMERCS_UPDATE_KEYS'])
    row['rustc'] = subprocess.check_output(['rustc', '-Vv'], text=True).splitlines()
    output = folder / (target + '-rehearsal.json')
    output.write_text(json.dumps(row, sort_keys=True, indent=2), encoding='utf8')
    checks = {**row['sha256'], output.name: digest(output)}
    (folder / (target + '-sha256.txt')).write_text(
        ''.join(f'{value}  {name}\n' for name, value in sorted(checks.items())), encoding='ascii', newline='\n')

"""Offline promotion gate. Attestations are signed outside hosted CI by the evidence owner."""
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

import settings

def version(tag):
    release=settings.load(Path())
    problems=settings.disagreements(Path())
    if problems:
        raise ValueError('release settings disagree: '+'; '.join(problems))
    if tag != release.tag:
        raise ValueError('expected '+release.tag)
    if not re.fullmatch(r'v(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-rc\.(?:0|[1-9]\d*))?',tag):
        raise ValueError('expected a v-prefixed release or rc tag')
    name=tag[1:]
    for crate in ('launcher','addons','update'):
        manifest=Path('crates',f'mercs-{crate}','Cargo.toml').read_text(encoding='utf8')
        if not re.search('^version = "'+re.escape(name)+'"$',manifest,re.M):
            raise ValueError(f'release version does not match {crate}')
    # The shared client, launcher, server and bot stamp names the core
    # version. Keep the prerelease suffix out of the bounded wire field.
    core = name.split('-',1)[0]
    net = Path('crates/mercs-net/Cargo.toml').read_text(encoding='utf8')
    if not re.search('^version = "'+re.escape(core)+'"$',net,re.M):
        raise ValueError('release version does not match shared network build stamp')
    for source, pattern in (
        ('net/src/msg.rs', rf'pub const PROTOCOL_VERSION: u16 = {release.protocol};'),
        ('campaign/src/save.rs', rf'const RULESET_VERSION: u16 = {release.rules};'),
        ('master/src/protocol.rs', r'pub const PROTOCOL: u32 = 1;'),
        ('update/src/main.rs', r'\s*&& m\.sdk == 1'),
        # The Android app's own check of a data pack's numbers.
        ('client-android/java/RuntimeData.java',
         rf'\s*require\(protocol == {release.protocol} && rules == {release.rules} && "previous-healthy"\.equals\(rollback\)\);'),
    ):
        if not re.search('^'+pattern+'$',Path('crates/mercs-'+source).read_text(encoding='utf8'),re.M):
            raise ValueError('unexpected compatibility identifier in '+source)
    return name

def digest(file):
    h=hashlib.sha256()
    with file.open('rb') as stream:
        while buf:=stream.read(2**20):
            h.update(buf)
    return h.hexdigest()

def carries(setup,updater):
    """Whether a setup holds this verifier, byte for byte, the one time it
    runs from: a resource of the Windows setup, a block of the Linux one."""
    data,wanted=setup.read_bytes(),updater.read_bytes()
    if not wanted:
        return False
    if setup.suffix!='.sh':
        return data.count(wanted)==1
    blocks=re.findall(rb"^: <<'__OPENMERCS_VERIFIER__'\n([0-9a-f]{64})\n(.*?)^__OPENMERCS_VERIFIER__\n\Z",data,re.M|re.S)
    try:
        return len(blocks)==1 and blocks[0][0].decode()==hashlib.sha256(wanted).hexdigest() \
            and base64.b64decode(b''.join(blocks[0][1].split()),validate=True)==wanted
    except ValueError:
        return False

def check(root,revision,tag,public,receipt):
    keys = [public, *os.environ['OPENMERCS_UPDATE_KEYS'].split(',')]
    if (len(set(keys)) != len(keys)
            or not all(re.fullmatch('[a-f0-9]{64}', k) and len(set(bytes.fromhex(k))) > 1 for k in keys)):
        raise ValueError('invalid or duplicate verification key')
    # Keep the private logs, original inputs and test identities off the runner.
    data=base64.b64decode(receipt['body'],validate=True)
    Ed25519PublicKey.from_public_bytes(bytes.fromhex(public)).verify(bytes.fromhex(receipt['signature']),data)
    evidence=json.loads(data)
    if evidence['revision']!=revision or evidence['tag']!=tag or not re.fullmatch('[a-f0-9]{40}',revision):
        raise ValueError('wrong evidence identity')
    for name in ('ordinary','server','cpu_a','cpu_b','gpu','replays','soak','install','upgrade','multiplayer','coop','windows','macos','linux','android','steamvr','rights','privacy','native_signatures'):
        if evidence['gates'].get(name)!='verified':
            raise ValueError('open gate: '+name)
    paths=sorted(root.iterdir())
    if any(not p.is_file() or p.is_symlink() or getattr(p.lstat(),'st_file_attributes',0)&1024 for p in paths):
        raise ValueError('draft must contain regular files only')
    assets={p.name:digest(p) for p in paths}
    if not paths or len(assets)!=len(paths) or assets!=evidence['assets']:
        raise ValueError('assets differ from reviewed signed payloads')
    release=settings.load()
    expected_channel = 'preview' if '-rc.' in tag else 'stable'
    sequence=evidence['sequence']
    floor=int(os.environ['PREVIOUS_RELEASE_SEQUENCE'])
    if type(sequence) is not int or not 0 <= floor < sequence:
        raise ValueError('release sequence must advance')
    for target in ('windows-x64','macos-arm64','linux-x64','android-arm64'):
        file=next(p for p in paths if p.name==target+'.json')
        meta=json.loads(file.read_bytes())
        if meta['revision']!=revision or meta['version']!=tag[1:] or meta['target']!=target or meta['channel']!=expected_channel:
            raise ValueError('wrong release identity')
        if meta['build']!=revision[:10] or meta['schema']!=1 or meta['protocol']!=release.protocol or meta['rules']!=release.rules or meta['sdk']!=1 or meta['master']!=1:
            raise ValueError('bad compatibility identifiers')
        if type(meta['sequence']) is not int or meta['sequence']!=sequence or meta['rollback']!='previous-healthy':
            raise ValueError('wrong sequence or rollback policy')
        if target in {'windows-x64','macos-arm64','linux-x64'}:
            from world_payload import check_release
            check_release(meta['files'])
            staged={entry['path']:entry['sha256'] for entry in meta['files']}
            if target == 'windows-x64' and (
                    'OpenMercs-Setup.exe' not in assets
                    or not assets.get('mercs-update.exe')
                    or staged.get('mercs-update.exe') != assets['mercs-update.exe']):
                raise ValueError('missing installer or mismatched standalone updater')
            if target == 'windows-x64' and not carries(root/'OpenMercs-Setup.exe',root/'mercs-update.exe'):
                raise ValueError('the Windows setup does not carry the packed updater')
            if target == 'macos-arm64' and f'OpenMercs-{tag[1:]}-macos-arm64.dmg' not in assets:
                raise ValueError('missing Mac disk image')
            if target == 'linux-x64' and (
                    'OpenMercs-Setup-linux-x64.sh' not in assets
                    or not assets.get('mercs-update-linux-x64')
                    or staged.get('mercs-update') != assets['mercs-update-linux-x64']):
                raise ValueError('missing Linux setup or mismatched standalone updater')
            if target == 'linux-x64' and not carries(root/'OpenMercs-Setup-linux-x64.sh',root/'mercs-update-linux-x64'):
                raise ValueError('the Linux setup does not carry the packed updater')
            suffix = '.exe' if target == 'windows-x64' else ''
            for component in ('client','server','bot','launcher','update','addons','smacker'):
                if 'mercs-'+component+suffix not in staged:
                    raise ValueError('missing runtime component: '+component)
            for source in (Path('COPYING'),Path('tools/release/NOTICE.txt')):
                if staged.get('licences/'+source.name)!=digest(source):
                    raise ValueError('missing or mismatched project notice: '+source.name)
        else:
            from pack import check_android
            check_android(meta['files'])
            from android_identity import verify_apk
            verify_apk(root/'OpenMercs.apk', tag[1:], sequence)
            if assets.get('OpenMercs.apk')!=next(e['sha256'] for e in meta['files'] if e['path']=='OpenMercs.apk'):
                raise ValueError('standalone and packed APK differ')
        keys=os.environ['OPENMERCS_UPDATE_KEYS'].split(',')
        if public.lower() in (k.lower() for k in keys):
            raise ValueError('independent evidence key required')
        key=next(k for k in keys if hashlib.sha256(bytes.fromhex(k)).hexdigest()[:16]==meta['key_id'])
        Ed25519PublicKey.from_public_bytes(bytes.fromhex(key)).verify(file.with_suffix('.sig').read_bytes(),file.read_bytes())
        if not meta['parts']:
            raise ValueError('empty payload')
        for index,part in enumerate(meta['parts']):
            if (part['name']!=f'{target}-{index:04}.pack' or not 0 < part['size'] <= 1_900_000_000
                    or assets.get(part['name'])!=part['sha256'] or (root/part['name']).stat().st_size!=part['size']):
                raise ValueError('part digest mismatch')
    if not {'OpenMercs-SDK-windows-x64.zip', 'OpenMercs-SDK-macos-arm64.zip',
            'OpenMercs-SDK-linux-x64.zip'} <= assets.keys():
        raise ValueError('SDK missing')
    return assets

if __name__=='__main__':
    tag=sys.argv[1]
    print(version(tag))
    if len(sys.argv)>2:
        sha=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
        checked=check(Path(sys.argv[2]),sha,tag,os.environ['EVIDENCE_PUBLIC_KEY'],json.loads(os.environ['PRIVATE_RUN_RECEIPT']))
        print('verified',len(checked),'reviewed files at',sha)

"""Prepare a release from an isolated, reviewed runtime folder. No network."""
import argparse, hashlib, json, re
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat
import os
import settings
def sha(blob):
    return hashlib.sha256(blob).hexdigest()
def public(key):
    return key.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw).hex()
def fixture_key(path):
    key=os.urandom(32)
    with path.open("xb") as f:
        f.write(key)
    path.with_suffix(".pub").write_text(public(Ed25519PrivateKey.from_private_bytes(key)),encoding="ascii")
def check_android(entries):
    # Signed APK bytes vary per build. Pin the remaining assets independently.
    payload = {e['path']:e['sha256'] for e in entries if e['path'] not in ('OpenMercs.apk','version.txt')}
    lock = Path(__file__).with_name('android-assets.json')
    if (not lock.is_file() or not any(k.startswith('texture-cache-astc/') for k in payload)
            or not any(k.startswith('world-packages/') for k in payload)
            or not any(k.startswith('shell-environments/') for k in payload)
            or sum(e['path']=='OpenMercs.apk' for e in entries)!=1
            or sum(e['path']=='version.txt' for e in entries)!=1
            or len(payload)+2 != len(entries)):
        raise ValueError('Android distribution requires a reviewed ASTC content lock and APK')
    if len({e['path'].casefold() for e in entries}) != len(entries):
        raise ValueError('duplicate Android assets')
    expected = json.loads(lock.read_bytes())
    identity = sha(json.dumps(payload,sort_keys=True,separators=(',',':')).encode())
    if expected != dict(files=len(payload),sha256=identity):
        raise ValueError('unexpected Android content')

def pack(source, dest, version, revision, keyfile, platform, sequence, rules, protocol, channel, part_size, *, fixture_only=False):
    if not re.fullmatch(r'(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-rc\.(?:0|[1-9]\d*))?',version):
        raise ValueError("expected major.minor.patch or major.minor.patch-rc.N")
    if not re.fullmatch('[a-f0-9]{40}',revision) or not 0 < part_size <= 1_900_000_000:
        raise ValueError("revision or part size")
    release = settings.load()
    if (rules, protocol) != (release.rules, release.protocol):
        raise ValueError('unexpected rules or protocol')
    if fixture_only and channel != 'local':
        raise ValueError('fixtures must stay on the local channel')
    if channel != 'local' and channel != ('preview' if '-rc.' in version else 'stable'):
        raise ValueError('channel does not match version')
    if keyfile.resolve().is_relative_to(source.resolve()):
        raise ValueError('signing material must be outside the package')
    if keyfile.suffix == '.dpapi':
        from protected_key import load
        key = load(keyfile)
    else:
        key = Ed25519PrivateKey.from_private_bytes(keyfile.read_bytes())
    dest.mkdir(parents=True, exist_ok=False)
    files,parts,seen=[],[],set()
    h=hashlib.sha256()
    output=None
    def finish():
        output.close()
        parts.append(dict(name=output.name.rsplit(os.sep,1)[-1],size=size,sha256=digest.hexdigest()))
    def append(name, stream):
        nonlocal output,size,digest
        if name.casefold() in seen or not all(c.isalnum() or c in "._ /()+,@'-" for c in name):
            raise ValueError(name)
        seen.add(name.casefold())
        total=0
        filehash=hashlib.sha256()
        while block:=stream.read(1024*1024):
            total+=len(block)
            h.update(block)
            filehash.update(block)
            while block:
                if output is None or size==part_size:
                    if output is not None:
                        finish()
                    output=(dest/f'{platform}-{len(parts):04}.pack').open('xb')
                    digest=hashlib.sha256()
                    size=0
                n=min(part_size-size,len(block))
                output.write(block[:n])
                digest.update(block[:n])
                block=block[n:]
                size+=n
        files.append(dict(path=name,size=total,sha256=filehash.hexdigest()))
    import io
    size=0
    digest=None
    try:
        append("version.txt",io.BytesIO(version.encode("ascii")))
        if platform not in {'android-arm64','windows-x64','macos-arm64','linux-x64'} or sequence <= 0:
            raise ValueError('unsupported platform or release sequence')
        android=platform=='android-arm64'
        executables={'OpenMercs.apk'} if android else {'mercs-'+name+('.exe' if platform.startswith('windows') else '') for name in ('client','launcher','update','server','bot','smacker','addons')}
        roots={'remake','shell-music','shell-environments','sounds','soundtrack','licences','world-packages','ia-sheets','texture-cache-astc' if android else 'texture-cache-bc7'}
        for path in sorted(source.rglob('*')):
            if path.is_symlink() or getattr(path.lstat(),'st_file_attributes',0)&1024:
                raise ValueError("links not allowed")
            if path.is_dir():
                continue
            rel=path.relative_to(source)
            if rel.parts[0] not in roots and rel.as_posix() not in executables:
                raise ValueError(f'outside runtime allowlist: {rel}')
            if path.suffix.lower() in {'.log','.prj','.celpack','.mw2','.par','.mwm','.smk','.pem','.key','.dpapi','.p12','.jks','.keystore','.pdb','.zip','.env','.pfx','.sav','.rec','.ps1','.py','.lnk'} or path.name.lower() in {'graphics.json','controls.json','sound.json','launcher.json','launch.json','.git','identity.json'}:
                raise ValueError(f'protected input: {rel}')
            if len(rel.parts)>1 and path.suffix.lower() in ('.exe','.dll','.so','.dylib'):
                raise ValueError(f'nested program: {rel}')
            with path.open("rb") as f:
                append(rel.as_posix(),f)
        finish()
    finally:
        if output is not None and not output.closed:
            output.close()
    required=executables if not fixture_only else {x for x in executables if not x.startswith(('mercs-smacker','mercs-addons'))}
    for name in required:
        if name.casefold() not in seen:
            raise ValueError('missing '+name)
    if platform in {'windows-x64','macos-arm64','linux-x64'} and not fixture_only:
        from world_payload import check_release
        check_release(files)
        staged = {entry['path']:entry['sha256'] for entry in files}
        for notice in ('COPYING','NOTICE.txt'):
            expected = Path(__file__).resolve().parents[2]/'COPYING' if notice=='COPYING' else Path(__file__).with_name(notice)
            if staged.get('licences/'+notice) != sha(expected.read_bytes()):
                raise ValueError('missing or mismatched project notice: '+notice)
    if android and not fixture_only:
        check_android(files)
        if channel != 'local':
            from android_identity import verify_apk
            apk = source/'OpenMercs.apk'
            verify_apk(apk, version, sequence)
            if sha(apk.read_bytes()) != next(f['sha256'] for f in files if f['path']=='OpenMercs.apk'):
                raise ValueError('Android APK changed during packing')
    meta=dict(schema=1,channel=channel,version=version,revision=revision,build=revision[:10],target=platform,
              minimum_launcher="1.0.0-rc.0",rules=rules,protocol=protocol,master=1,sdk=1,content=h.hexdigest(),
              sequence=sequence,key_id=sha(bytes.fromhex(public(key)))[:16],rollback="previous-healthy",files=files,parts=parts)
    data=json.dumps(meta,separators=(',',':'),sort_keys=True).encode()
    (dest/f'{platform}.json').write_bytes(data)
    (dest/f'{platform}.sig').write_bytes(key.sign(data))
    print(version,revision,platform,len(files),'files',len(parts),'parts',sha(data))
if __name__=='__main__':
    release=settings.load()
    p=argparse.ArgumentParser()
    p.add_argument('--fixture-key',type=Path)
    p.add_argument('--runtime',type=Path)
    p.add_argument('--out',type=Path)
    p.add_argument('--key',type=Path,help='private raw Ed25519 seed or absolute Windows .dpapi key path')
    p.add_argument('--revision')
    p.add_argument('--version')
    p.add_argument('--sequence',type=int,default=release.sequence)
    p.add_argument('--rules',type=int,default=release.rules)
    p.add_argument('--protocol',type=int,default=release.protocol)
    p.add_argument('--channel',default='local')
    p.add_argument('--part-size',type=int,default=512*1024**2)
    p.add_argument('--target',default='windows-x64')
    p.add_argument('--fixture-only',action='store_true',help='allow incomplete local test assets')
    a=p.parse_args()
    if a.fixture_key:
        fixture_key(a.fixture_key)
    else:
        if None in (a.runtime,a.out,a.key,a.revision,a.version):
            p.error('provide runtime, out, key, revision and version')
        pack(a.runtime,a.out,a.version,a.revision,a.key,a.target,a.sequence,a.rules,a.protocol,a.channel,a.part_size,fixture_only=a.fixture_only)

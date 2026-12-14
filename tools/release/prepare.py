"""Build an isolated desktop runtime from a clean revision; no implicit private inputs."""
import argparse
import hashlib
import json
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys

def git(*args):
    return subprocess.check_output(['git',*args],text=True,encoding='utf8').strip()

def clean_revision(sha):
    if not re.fullmatch('[0-9a-f]{40}',sha) or git('rev-parse','HEAD')!=sha or git('status','--porcelain','--untracked-files=no'):
        raise ValueError('clean exact release revision required')

# Reviewed, artist-authored room runtime only. Never package editable sources
# or rely on a machine-specific directory override in the installed game.
ROOM_MANIFEST = "7263b69de08bdc220b562cfd484afd6efe105df926e4d2faf472876318b2e95b"

def stage_rooms(folder, out, copy):
    from world_payload import root, read, digest
    folder = root(folder)
    data = read(folder/'runtime-manifest.json')
    if digest(data) != ROOM_MANIFEST:
        raise ValueError('unexpected shell runtime manifest')
    files = json.loads(data)['files']
    for item in files:
        rel = Path(item['path'])
        if (rel.is_absolute() or '..' in rel.parts or len(rel.parts)<3
                or rel.parts[0] not in {'office','dropship','mechbay','spaceport'}
                or rel.parts[1] != 'runtime'):
            raise ValueError('invalid shell runtime path')
        dest = out/'shell-environments'/rel
        copy(folder/rel,dest)
        if dest.stat().st_size != item['bytes'] or digest(read(dest)) != item['sha256']:
            raise ValueError(f'shell runtime mismatch: {rel}')
    return len(files)

def runtime_notices(repo):
    licences=Path('licences')
    for folder,filename in [('libopus','COPYING'),('libsmacker','COPYING'),('fidelityfx-fsr','LICENSE.txt'),('smaa','LICENSE.txt')]:
        yield (repo/'third_party'/folder/filename,licences/f'{filename}.{folder}')
    for p in ['COPYING','README','smacker.c','smacker.h','smk_bitstream.c','smk_bitstream.h','smk_hufftree.c','smk_hufftree.h','smk_malloc.h','UPSTREAM.md','PATCHES.md']:
        path=repo/'third_party/libsmacker'/p
        yield (path,licences/'libsmacker-source'/p)
    for item in ['crates/mercs-client/native/smacker_helper.c','tools/smacker/build-helper.cmd']:
        yield (repo/item,licences/'libsmacker-source'/Path(item).name)
    for notice in sorted((repo/'crates/mercs-client/fonts').glob('OFL-*.txt')):
        yield (notice,licences/notice.name)
    yield (repo/'third_party/winit-0.30.13/LICENSE',licences/'LICENSE.winit')
    yield (repo/'COPYING',licences/'COPYING')
    yield (repo/'tools/release/NOTICE.txt',licences/'NOTICE.txt')

def tracked_assets(repo, fixture_only=False):
    accepted={'remake','shell-music','sounds','soundtrack'}
    for item in git('-C',str(repo),'ls-files','-z','--','assets').split('\0'):
        if not item:
            continue
        p=Path(item)
        rel=p.relative_to('assets')
        if rel.name.lower()=='readme.md' or rel.as_posix()=='soundtrack/manifest.json':
            continue
        if rel.parts[0] in accepted or (fixture_only and rel.parts[0]=='shell-environments' and rel.parts[2:3]==('runtime',)):
            yield repo/p,rel
        if rel.parts[:1]==('ia-sheets',):
            yield repo/p,rel

def prepare(target,out,sha,windows,shell_runtime=None,*,desktop_assets=None,fixture_only=False):
    if sum((fixture_only, shell_runtime is not None, desktop_assets is not None)) != 1:
        raise ValueError('select exactly one reviewed runtime or fixture mode')
    clean_revision(sha)
    out.mkdir(parents=True,exist_ok=False)
    if desktop_assets is not None:
        from asset_bundle import stage
        stage(desktop_assets,out)
    suffix='.exe' if windows else ''
    # Copy only paths named by the index. Never follow a junction into private input.
    accepted={'remake','shell-music','sounds','soundtrack'}
    count=243 if desktop_assets is not None else 0
    def copy(p,to):
        if not p.is_file() or any(x.is_symlink() or getattr(x.lstat(),'st_file_attributes',0)&1024 for x in [p,*p.parents]):
            raise ValueError(f'not a regular input: {p}')
        to.parent.mkdir(parents=True,exist_ok=True)
        if to.exists():
            raise ValueError(f'duplicate: {to}')
        shutil.copyfile(p,to)
        if os.access(p,os.X_OK):
            to.chmod(0o755)
    for src,rel in tracked_assets(Path('.'),fixture_only):
        copy(src,out/rel)
        count+=int(rel.parts[0] != 'ia-sheets')
    if shell_runtime is not None:
        count+=stage_rooms(shell_runtime, out, copy)
    if len(list(out.glob('shell-environments/*/runtime/scene.json')))<4 or not all((out/x).is_dir() for x in accepted):
        raise ValueError('missing runtime assets')
    release=Path('crates/mercs-launcher/Cargo.toml').read_text(encoding='utf8')
    core=re.search(r'^version = "([0-9.]+)(?:-rc\.\d+)?"$',release,re.M)[1].encode()
    ids=[]
    for name in ['client','server','bot','launcher','update','addons']:
        exe='mercs-'+name+suffix
        copy(target/exe,out/exe)
        if name in ('client','server','bot','launcher'):
            stamps=set(re.findall(rb'openmercs ([0-9.]+) ([0-9a-f]{7,10}(?:-dirty)?|nogit)',(out/exe).read_bytes()))
            if stamps!={(core,sha[:10].encode())}:
                raise ValueError(f'{name} mismatched stamps: {stamps}')
            ids.append(name)
    helper='mercs-smacker'+suffix
    helpers=list(target.glob('build/mercs-client-*/out/'+helper))
    if not helpers:
        raise ValueError('media helper missing')
    copies={hashlib.sha256(p.read_bytes()).hexdigest() for p in helpers}
    if len(copies)>1:
        # The game binary embeds the exact linked helper's OUT_DIR.
        data=(out/('mercs-client'+suffix)).read_bytes().replace(b'\\',b'/')
        helpers=[p for p in helpers if p.resolve().as_posix().encode() in data]
        if len(helpers)!=1:
            raise ValueError('ambiguous helper, use a clean target')
    copy(helpers[0],out/helper)
    for src,rel in runtime_notices(Path('.')):
        copy(src,out/rel)
    print('Runtime',sha,count,'asset files, stamps agree:',*ids)

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('target',type=Path)
    p.add_argument('out',type=Path)
    p.add_argument('revision')
    p.add_argument('--shell-runtime',type=Path,help='verified external room runtime root')
    inputs=p.add_mutually_exclusive_group(required=True)
    inputs.add_argument('--desktop-assets',type=Path,help='verified desktop bundle from asset_bundle.py acquire')
    inputs.add_argument('--world-inputs',type=Path,help='private JSON with cache and ordered roots')
    inputs.add_argument('--fixture-only',action='store_true',help='omit private world inputs for synthetic CI')
    a=p.parse_args()
    if bool(a.world_inputs) != bool(a.shell_runtime):
        p.error('--world-inputs and --shell-runtime must be supplied together')
    try:
        prepare(a.target.resolve(),a.out.absolute(),a.revision,sys.platform=='win32',a.shell_runtime,
                desktop_assets=a.desktop_assets,fixture_only=a.fixture_only)
        if a.world_inputs:
            from world_payload import stage
            print('Desktop world inventory',stage(a.world_inputs,a.out))
    except (ValueError, OSError, KeyError, TypeError, subprocess.CalledProcessError):
        sys.exit('Runtime preparation failed. Check revision, asset locks, build stamps and permissions.')

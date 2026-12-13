"""Build one sheet per bounded two-thread Blender process, after memory checks."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

def commit_headroom():
    command='$m=Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory; [Console]::Write($m.CommitLimit-$m.CommittedBytes)'
    return int(subprocess.check_output(['powershell','-NoProfile','-Command',command],timeout=30))

ap=argparse.ArgumentParser()
ap.add_argument('source',type=Path)
ap.add_argument('output',type=Path)
ap.add_argument('--wait-minutes',type=int,default=0,help='wait up to this long per package for the commit headroom (0: refuse at once)')
# The headroom a package's Blender is launched with: 12 GiB, sized for the largest sheets (a canyon wall of
# some hundred thousand triangles). A set of small sheets (a mountain of 4,000 to 25,000 triangles) may
# name less: on 2026-11-24 the machine stood at 7 to 11.8 GiB for hours and thirteen such sheets waited.
ap.add_argument('--min-headroom-gib',type=float,default=12.0,help='the commit headroom a package is launched with, GiB (default 12; less only for small sheets)')
args=ap.parse_args()
assert not args.output.exists(),'Use a fresh output'
args.output.mkdir(parents=True)
(args.output/'packages').mkdir()
blender=r'C:/Program Files/Blender Foundation/Blender 5.2/blender.exe'
tools=Path(__file__).resolve().parent
reports=[]
for source in sorted(args.source.iterdir()):
    if not (source/'model.glb').exists(): continue
    meta=json.loads((source/'remake.json').read_text())
    if meta.get('role')!='terrain-sheet':
        dest=args.output/'packages'/source.name
        dest.mkdir()
        for name in ('model.glb','remake.json'): shutil.copy2(source/name,dest/name)
        reports.append({'package':source.name,'sheet':False})
        continue
    # Wait (bounded, polling once a minute) while commit headroom is short.
    waited=0
    while True:
        headroom=commit_headroom()
        with (args.output/'headroom.log').open('a',encoding='utf-8') as log:
            log.write(f'{time.strftime("%Y-%m-%d %H:%M:%S")} {source.name} {headroom} bytes ({headroom/1024**3:.2f} GiB)\n')
        if headroom>=args.min_headroom_gib*1024**3: break
        if waited>=args.wait_minutes: raise RuntimeError(f'Commit headroom below {args.min_headroom_gib:g} GiB before {source.name} after {waited} min: {headroom}')
        time.sleep(60); waited+=1
    print(f'{source.name}: headroom {headroom} bytes',flush=True)
    run=args.output/source.name
    with (args.output/(source.name+'.log')).open('w',encoding='utf-8') as log:
        subprocess.run([blender,'-b','--factory-startup','-t','2','--python',str(tools/'world_sheet_lod.py'),'--',str(args.source),str(run),'--only',source.name.split('-')[0]],stdout=log,stderr=subprocess.STDOUT,timeout=1200,check=True)
    report=json.loads((run/'manifest.json').read_text())[0]
    report['launch_commit_headroom']=headroom
    package=run/'packages'/source.name
    with (args.output/(source.name+'-audit.log')).open('w',encoding='utf-8') as log:
        subprocess.run([blender,'-b','--factory-startup','-t','2','--python',str(tools/'audit_sheet_lod.py'),'--',str(package),str(run/'audit.json')],stdout=log,stderr=subprocess.STDOUT,timeout=1200,check=True)
    audit=json.loads((run/'audit.json').read_text())
    # A collapsed UV chart the source model already carries (a sliver kept
    # untouched at every level) is not the reduction's; a new one is refused.
    assert all(not any(r['morph_flip_counts']) and not any(r['uv_flip_counts']) and r['target_uv_new_collapsed']==0 for r in audit),f'Audit rejected {source.name}'
    shutil.copytree(package,args.output/'packages'/source.name)
    report['audit']=audit
    reports.append(report)
    (args.output/'manifest.json').write_text(json.dumps(reports,indent=2)+'\n',encoding='utf-8')
    print(f'{source.name}: generated and audited',flush=True)
(args.output/'manifest.json').write_text(json.dumps(reports,indent=2)+'\n',encoding='utf-8')
print('build_sheet_lods: all packages complete',flush=True)
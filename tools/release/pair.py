"""CI-only two-version packaging proof. Does not require or redistribute original media."""
from pathlib import Path
import os,sys
from fixture import exercise

if __name__=='__main__':
    out=Path(sys.argv[1]).resolve()
    runtime=out/'runtime'
    revision=os.environ['SHA']
    version=os.environ['TAG'].removeprefix('v')
    target=os.environ['TARGET']
    # These are synthetic CI versions only. Never select a real user's
    # installed version or a production release sequence here.
    previous={'1.0.0-rc.1':'1.0.0-rc.0', '1.0.0':'1.0.0-rc.1'}.get(version)
    if previous is None or target not in ('windows-x64','linux-x64'):
        raise SystemExit('select a reviewed predecessor and release sequence for this version')
    # Same checked commit for the hosted packaging rehearsal. The private
    # receipt covers separate commits and a real career on approved hardware.
    # A predecessor already in place was packed where the signing library is.
    if not (out/'predecessor').exists():
        from pack import pack
        pack(runtime,out/'predecessor',previous,revision,out/'test.key',
             target,1000001 if version=='1.0.0' else 1000000,145,31,'local',512*1024**2,fixture_only=True)
    # Every folder a program writes a profile, a save or a cache into.
    profile=('APPDATA','LOCALAPPDATA') if target=='windows-x64' else ('HOME','XDG_DATA_HOME','XDG_CACHE_HOME','XDG_CONFIG_HOME','TMPDIR')
    for name in profile+('MERCS_SAVES','MERCS_ADDONS_ROOT'):
        os.environ[name]=str(out/'profile'/name)
        Path(os.environ[name]).mkdir(parents=True,exist_ok=True)
    os.environ.update(MERCS_JOYSTICKS='off',MERCS_PAD='off',MERCS_TEXTURE_CACHE_PRUNE='off')
    for name in ('DISPLAY','WAYLAND_DISPLAY'):
        os.environ.pop(name,None)
    exe='.exe' if target=='windows-x64' else ''
    exercise(runtime/('mercs-update'+exe),out/'predecessor',out/'packed',out/'OpenMercs Test',True,target)

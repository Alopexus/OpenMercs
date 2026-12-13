"""CI-only two-version packaging proof. Does not require or redistribute original media."""
from pathlib import Path
import os,sys
from pack import pack
from fixture import exercise

if __name__=='__main__':
    out=Path(sys.argv[1]).resolve()
    runtime=out/'runtime'
    revision=os.environ['SHA']
    version=os.environ['TAG'].removeprefix('v')
    # These are synthetic CI versions only. Never select a real user's
    # installed version or a production release sequence here.
    previous={'1.0.0-rc.1':'1.0.0-rc.0', '1.0.0':'1.0.0-rc.1'}.get(version)
    if previous is None or os.environ['TARGET']!='windows-x64':
        raise SystemExit('select a reviewed predecessor and release sequence for this version')
    # Same checked commit for the hosted packaging rehearsal. The private
    # receipt covers separate commits and a real career on approved hardware.
    pack(runtime,out/'predecessor',previous,revision,out/'test.key',
         'windows-x64',1000001 if version=='1.0.0' else 1000000,140,28,'local',512*1024**2,fixture_only=True)
    for name in ('APPDATA','LOCALAPPDATA','MERCS_SAVES','MERCS_ADDONS_ROOT'):
        os.environ[name]=str(out/'profile'/name)
        Path(os.environ[name]).mkdir(parents=True,exist_ok=True)
    os.environ.update(MERCS_JOYSTICKS='off',MERCS_PAD='off',MERCS_TEXTURE_CACHE_PRUNE='off')
    exercise(runtime/'mercs-update.exe',out/'predecessor',out/'packed',out/'OpenMercs Test',True)

"""Recording must retain the world settings used by its profiled replay."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import baseline


class RecordWorldTests(unittest.TestCase):
    def test_run_forwards_remade_geometry_and_explicit_root_to_recorder(self):
        class BeforeProfiling(Exception):
            pass
        with tempfile.TemporaryDirectory() as folder:
            args = SimpleNamespace(prj='archive.prj', exe='client.exe', out=str(Path(folder)/'run'),
                presets='enhanced', resolutions='1920x1080', lever=['MERCS_REMAKE=C:/explicit/mechs'],
                record=True, ground_detail='on', scene='sig2scn1', world_renderer='gpu',
                world_fan='faces', texture_mips='on', light_space='linear', world_assets='remade',
                world_assets_dir='C:/explicit/sheets', world_assets_sheets='relief', textures='remade')
            with patch.object(baseline, 'record', side_effect=BeforeProfiling) as recorder:
                with self.assertRaises(BeforeProfiling):
                    baseline.run(args)
            world, extra = recorder.call_args.args[6:8]
            self.assertEqual(world['MERCS_WORLD_ASSETS'], 'remade')
            self.assertEqual(world['MERCS_WORLD_ASSETS_DIR'], 'C:/explicit/sheets')
            self.assertEqual(world['MERCS_WORLD_ASSETS_SHEETS'], 'relief')
            self.assertEqual(extra['MERCS_REMAKE'], 'C:/explicit/mechs')

    def test_record_child_uses_requested_settings_and_discards_inherited_levers(self):
        captured = {}
        def child(command, **kwargs):
            captured.update(kwargs)
            scene = kwargs['env'][baseline.SCENE_LEVER]
            Path(command[-1]).write_text(json.dumps({'header': {'arguments': [scene, '--mech', 'catapult']}}))
            return subprocess.CompletedProcess(command, 0)
        with tempfile.TemporaryDirectory() as folder, patch.dict(os.environ,
                MERCS_WORLD_ASSETS='original', MERCS_UNREQUESTED_TEST='unwanted'):
            with patch.object(baseline.subprocess, 'run', side_effect=child):
                baseline.record('client.exe', 'archive.prj', ['enhanced'], 'on', Path(folder)/'flights',
                    world={'MERCS_WORLD_ASSETS': 'remade', 'MERCS_WORLD_ASSETS_DIR': 'C:/sheets'},
                    extra={'MERCS_REMAKE': 'C:/mechs'})
        self.assertEqual(captured['env']['MERCS_WORLD_ASSETS'], 'remade')
        self.assertEqual(captured['env']['MERCS_WORLD_ASSETS_DIR'], 'C:/sheets')
        self.assertEqual(captured['env']['MERCS_REMAKE'], 'C:/mechs')
        self.assertEqual(captured['env']['MERCS_RELIEF'], '1')
        self.assertNotIn('MERCS_UNREQUESTED_TEST', captured['env'])
        self.assertEqual(captured['timeout'], baseline.CLIENT_TIMEOUT)


if __name__ == '__main__':
    unittest.main()

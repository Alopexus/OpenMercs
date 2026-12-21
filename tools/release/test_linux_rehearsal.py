"""Exercise the Linux setup step with a small stand-in for the download."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import textwrap
import unittest


class LinuxRehearsalTests(unittest.TestCase):
    def setup_step(self):
        workflow = Path(__file__).resolve().parents[2] / '.github/workflows/release.yml'
        lines = workflow.read_text(encoding='utf8').splitlines()
        call, = (i for i, line in enumerate(lines)
                 if 'bash tools/release/linux-rehearsal.sh ' in line)
        first = max(i for i in range(call) if lines[i].strip() == 'run: |')
        return textwrap.dedent('\n'.join(lines[first + 1:call + 1]))

    def test_per_user_setup_has_its_own_unprivileged_step(self):
        step = self.setup_step()
        self.assertNotIn('cargo build', step)
        self.assertIn('--reuid=', step)
        self.assertIn('--regid=', step)
        self.assertIn('--clear-groups', step)
        self.assertIn('--no-new-privs', step)

    @unittest.skipUnless(sys.platform == 'linux' and os.geteuid() == 0,
                         'exercises a Linux container running as root')
    def test_download_and_install_location_are_writable_by_the_test_user(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            for name in ['assets', 'deliver', 'tools/release']:
                (root / name).mkdir(parents=True)
            (root / 'assets/OpenMercs_Icon.svg').write_text('icon')
            verifier = root / 'deliver/mercs-update-linux-x64'
            verifier.write_text('fixture')
            verifier.chmod(0o755)
            (root / 'tools/release/linux-rehearsal.sh').write_text(
                'set -eu\n'
                'test "$(id -u)" != 0\n'
                'test -r assets/OpenMercs_Icon.svg\n'
                'chmod a-x "$1/mercs-update-linux-x64"\n'
                'mkdir "$2"\n'
                'echo user-check-passed\n')
            run = subprocess.run(['bash', '-c', self.setup_step()], cwd=root,
                                 env={'PATH': '/usr/bin:/bin:/usr/sbin:/sbin',
                                      'RUNNER_TEMP': str(root), 'TMPDIR': '/tmp'},
                                 capture_output=True, text=True, timeout=30)
            self.assertEqual(run.returncode, 0, run.stderr)
            self.assertIn('user-check-passed', run.stdout)
            self.assertTrue(os.access(verifier, os.X_OK))

"""Which versions an installation keeps over several updates, with real processes and a feed on the loopback.

    slots_rehearsal.py <updater> <test-key> <new-scratch>

The updater is a local build that trusts the test key. Five small releases are
packed with it and installed one after the other.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

import settings
from fixture import fixture
from pack import pack

EXE = '.exe' if os.name == 'nt' else ''
TARGET = 'windows-x64' if os.name == 'nt' else 'linux-x64'


def main():
    updater, key, scratch = (Path(a).resolve() for a in sys.argv[1:4])
    release = settings.load()
    scratch.mkdir()
    runtime = scratch / 'runtime'
    (runtime / 'sounds').mkdir(parents=True)
    for name in ('client', 'launcher', 'server', 'bot'):
        (runtime / ('mercs-' + name + EXE)).write_bytes(b'stand-in')
    shutil.copy2(updater, runtime / ('mercs-update' + EXE))
    packages = []
    for n in range(5):
        (runtime / 'sounds/of-this-version').write_bytes(bytes([n]) * 3_000_000)
        to = scratch / f'package-{n}'
        pack(runtime, to, f'9.0.{n}', f'{n + 1:040x}', key, TARGET, 9_000_000 + n,
             release.rules, release.protocol, 'local', 1 << 20, fixture_only=True)
        packages.append(to)
    root = scratch / 'OpenMercs'
    env = {k: v for k, v in os.environ.items() if not k.startswith(('MERCS_', 'OPENMERCS_'))}

    def run(*command, code=0):
        p = subprocess.run([str(c) for c in command], env=env, capture_output=True, text=True, timeout=120)
        print(command[1:], p.returncode, p.stdout.strip(), p.stderr.strip(), flush=True)
        assert p.returncode == code, f'expected {code}'
        return p.stdout

    def state():
        return json.loads((root / 'current.json').read_text())

    def exe():
        return root / state()['active'] / ('mercs-update' + EXE)

    def slots():
        return {p.name for p in root.iterdir() if p.is_dir()}

    def versions():
        return sorted(json.loads((root / s / 'release.json').read_bytes())['version'][-1] for s in slots()
                      if (root / s / 'release.json').exists())

    def update(server, n):
        server.release = (packages[n], f'9.0.{n}')
        run(exe(), 'apply', run(exe(), 'check', code=10).split()[1])

    run(runtime / ('mercs-update' + EXE), 'install', packages[0], root)
    first = state()['active']
    (root / 'preserve.career').write_text('keep')
    with fixture() as server:
        env['OPENMERCS_FIXTURE'] = server.url
        update(server, 1)
        second = state()['active']
        # Not before the new version has proved healthy, and never the last.
        run(exe(), 'tidy')
        run(exe(), 'health')
        run(exe(), 'tidy')
        assert versions() == ['0', '1'] and slots() == {first, second}

        update(server, 2)
        third = state()['active']
        run(exe(), 'tidy')
        assert slots() == {first, second, third}, 'cleared before it was healthy'
        run(exe(), 'health')
        # One that is still played from is left for the next time.
        lock = root / first / 'game.lock'
        if os.name == 'nt':
            with lock.open('ab'):
                assert 'for now' in run(exe(), 'tidy')
        else:
            import fcntl
            with lock.open('ab') as held:
                fcntl.flock(held, fcntl.LOCK_EX)
                assert 'for now' in run(exe(), 'tidy')
        assert versions() == ['0', '1', '2']
        # A player's own file in it stays, and nothing else of it does.
        (root / first / 'my-note.txt').write_text('keep')
        run(exe(), 'tidy')
        assert versions() == ['1', '2'] and [p.name for p in (root / first).iterdir()] == ['my-note.txt']
        run(exe(), 'tidy')
        run(exe(), 'verify')

        # A waiting update is kept, and so is the way back to the last one.
        server.release = (packages[3], '9.0.3')
        run(exe(), 'check', code=10)
        run(exe(), 'tidy')
        assert versions() == ['1', '2', '3']
        update(server, 3)
        fourth = state()['active']
        run(exe(), 'health')
        run(exe(), 'tidy')
        assert versions() == ['2', '3'] and slots() == {first, third, fourth}
        run(exe(), 'rollback')
        assert state()['active'] == third
        run(exe(), 'verify')
        # The version that was given up goes too.
        run(exe(), 'tidy')
        assert versions() == ['2']
        update(server, 4)
        run(exe(), 'health')
        run(exe(), 'tidy')
        assert versions() == ['2', '4']
    run(root / ('mercs-update' + EXE), 'remove')
    assert (root / 'preserve.career').read_text() == 'keep'
    assert slots() == {first} and (root / first / 'my-note.txt').read_text() == 'keep'
    print('PASS: the version in use and the one before it are kept, a waiting one too, the others go')


if __name__ == '__main__':
    main()

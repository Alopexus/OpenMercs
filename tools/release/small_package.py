"""Two small signed releases for download_rehearsal.py, which copies its package for every case.

    small_package.py <updater> <test-key> <revision> <target> <new-folder>

The updater is the real one, the one the setup carries. The other programs are
stand-ins, and noise fills five packs. `new` is this release's version and
`old` the one the rehearsal updates from.
"""
import os
from pathlib import Path
import sys

import settings
from pack import pack

STAND_IN = '#!/bin/sh\necho "$(cat "$(dirname "$0")/version.txt") openmercs stand-in"\n'


def main():
    updater, key, revision, target, out = sys.argv[1:6]
    release = settings.load()
    exe = '.exe' if target == 'windows-x64' else ''
    runtime = Path(out).resolve() / 'runtime'
    (runtime / 'sounds').mkdir(parents=True)
    (runtime / 'licences').mkdir()
    (runtime / 'licences/COPYING').write_text('text\n')
    (runtime / ('mercs-update' + exe)).write_bytes(Path(updater).read_bytes())
    for name in ('client', 'launcher', 'server', 'bot'):
        (runtime / ('mercs-' + name + exe)).write_text(STAND_IN, newline='\n')
    version, sequence = release.rehearse_from
    for name, version, sequence, size in (('new', release.version, release.sequence, 40 << 20),
                                          ('old', version, sequence, 5 << 20)):
        (runtime / 'sounds/noise').write_bytes(os.urandom(size))
        pack(runtime, runtime.with_name(name), version, revision, Path(key).resolve(), target, sequence,
             release.rules, release.protocol, 'local', size // 5, fixture_only=True)


if __name__ == '__main__':
    main()

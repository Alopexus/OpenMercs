"""What a setup downloaded alone does, with real processes against a feed on the loopback.

    download_rehearsal.py <updater> <signed-package> <new-scratch> [--setup OpenMercs-Setup-linux-x64.sh]

The updater is a local build that trusts the package's test key. Every case has
its own feed and folders, so they run side by side. With --setup the Linux
setup itself is used as a player would, home and data included; the cases with
a full drive and without curl need user namespaces and are named when skipped.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from fixture import fixture

EXE = '.exe' if os.name == 'nt' else ''
TARGET = 'windows-x64' if os.name == 'nt' else 'linux-x64'
CASES = []


def case(run):
    CASES.append(run)
    return run


def linux(run):
    run.linux = True
    return case(run)


class Skip(Exception):
    pass


class Place:
    """One case's feed, folders and commands."""

    def __init__(self, args, name, server):
        self.args, self.server = args, server
        self.dir = args.scratch / name
        self.dir.mkdir()
        self.parent = self.dir / 'Some folder'
        self.parent.mkdir()
        self.root = self.parent / 'OpenMercs'
        self.kept = self.parent / '.OpenMercs-download'
        self.env = {k: v for k, v in os.environ.items() if not k.startswith(('MERCS_', 'OPENMERCS_'))}
        for key in ('TEMP', 'TMP', 'TMPDIR', 'HOME', 'XDG_DATA_HOME', 'XDG_CACHE_HOME', 'LOCALAPPDATA', 'APPDATA'):
            self.env[key] = str(self.dir / key.lower())
            Path(self.env[key]).mkdir()
        self.env['OPENMERCS_FIXTURE'] = server.url
        server.release = (args.package, args.version)

    def start(self, *command, **more):
        return subprocess.Popen([str(c) for c in command], env=self.env, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, **{'stdin': subprocess.DEVNULL, **more})

    def run(self, *command, code=0, says=(), timeout=120):
        p = self.start(*command)
        said = p.communicate(timeout=timeout)[0].decode('utf8', 'replace')
        with (self.dir / 'log.txt').open('a', encoding='utf8') as log:
            log.write(f'{command[1:]} {p.returncode}\n{said}\n')
        assert p.returncode == code, f'{command[1:]}: expected {code}, got {p.returncode}: {said}'
        for word in [says] if isinstance(says, str) else says:
            assert word in said, f'{word!r} is not in: {said}'
        return said

    def fetch(self, *more, **expect):
        return self.run(self.args.updater, 'fetch', self.root, *more, **expect)

    def arrived(self):
        return sum(f.stat().st_size for f in self.kept.glob('*/*.pack'))

    def some(self, p, least):
        end = time.monotonic() + 60
        while self.arrived() < least:
            assert p.poll() is None and time.monotonic() < end, 'the download did not get going'
            time.sleep(.02)

    def nothing(self):
        assert not self.root.exists(), 'something was installed'

    def installed(self):
        self.run(self.root / ('mercs-update' + EXE), 'verify')
        assert sorted(p.name for p in self.parent.iterdir()) == ['OpenMercs'], 'something was left behind'
        slots = [p for p in self.root.iterdir() if p.is_dir()]
        assert len(slots) == 1 and not list(slots[0].glob('**/*.pack')), slots


@case
def a_clean_install(t):
    said = t.run(t.args.updater, 'latest')
    assert said.split()[:2] == ['LATEST', t.args.version]
    t.fetch('--words', says=['Downloading OpenMercs ' + t.args.version, 'Checking and unpacking', 'Installed'])
    t.installed()


@case
def a_connection_that_breaks_off_is_resumed(t):
    t.server.fault = 'cut'
    t.fetch()
    assert t.server.cuts == 3 and t.server.resumed > 0
    t.installed()


@case
def a_killed_download_goes_on_at_the_second_start(t):
    t.server.fault = 'slow'
    p = t.start(t.args.updater, 'fetch', t.root)
    t.some(p, t.args.size // 4)
    p.kill()
    p.wait()
    # What it would leave if it ended while unpacking.
    half = t.kept / 'slot-1-1' / 'slot-1-2'
    half.mkdir(parents=True)
    (half / 'part').write_text('half')
    t.nothing()
    had = t.arrived()
    t.server.fault = 'cut'
    t.server.resumed = 0
    t.fetch()
    assert had >= t.args.size // 4 and t.server.resumed > 0
    t.installed()


@case
def a_feed_that_cannot_resume_starts_that_pack_again(t):
    t.server.fault = 'slow'
    p = t.start(t.args.updater, 'fetch', t.root)
    t.some(p, t.args.size // 4)
    p.kill()
    p.wait()
    t.server.fault = 'noresume'
    t.fetch()
    t.installed()


@case
def a_setup_that_closes_keeps_what_arrived(t):
    t.server.fault = 'slow'
    p = t.start(t.args.updater, 'fetch', t.root, '--progress', '--attended', stdin=subprocess.PIPE)
    t.some(p, t.args.size // 5)
    p.stdin.close()
    assert p.wait(20) == 11 and t.arrived() >= t.args.size // 5
    t.nothing()
    had = t.arrived()
    p = t.start(t.args.updater, 'fetch', t.root, '--progress', '--attended', stdin=subprocess.PIPE)
    t.some(p, had + 1)
    busy = t.start(t.args.updater, 'fetch', t.root)
    assert b'Another setup' in busy.communicate(timeout=20)[0] and busy.returncode == 1
    p.stdin.write(b'cancel\n')
    p.stdin.flush()
    assert p.wait(20) == 11 and not t.kept.exists()
    t.nothing()


@case
def a_download_can_be_deleted_without_a_network(t):
    t.server.fault = 'slow'
    p = t.start(t.args.updater, 'fetch', t.root)
    t.some(p, 1 << 20)
    p.kill()
    p.wait()
    t.env['OPENMERCS_FIXTURE'] = 'http://127.0.0.1:9'
    t.run(t.args.updater, 'forget', t.root)
    assert not any(t.parent.iterdir())


@case
def a_changed_pack_is_refused(t):
    t.server.fault = '.pack'
    t.fetch(code=1, says='not the one the release was signed with')
    t.nothing()
    assert not t.arrived()
    # A changed pack among the kept ones is found too, and fetched again.
    t.server.fault = 'slow'
    p = t.start(t.args.updater, 'fetch', t.root)
    t.some(p, t.args.size // 3)
    p.kill()
    p.wait()
    first = sorted(t.kept.glob('*/*.pack'))[0]
    data = bytearray(first.read_bytes())
    data[1000] ^= 1
    first.write_bytes(data)
    t.server.fault = ''
    t.fetch()
    t.installed()


@case
def a_wrong_signature_a_cut_manifest_and_a_missing_file_are_refused(t):
    for fault, says in (('.sig', "OpenMercs' own signature"), ('.json', "OpenMercs' own signature"),
                        ('short', 'did not arrive whole'), ('403', 'Wait an hour'), ('503', 'a fault at the moment')):
        t.server.fault = fault
        t.fetch(code=1, says=says)
        t.run(t.args.updater, 'latest', code=1, says=says)
        assert not any(t.parent.iterdir()), fault
    t.server.fault = ''
    some = t.dir / 'some'
    some.mkdir()
    for name in (TARGET + '.json', TARGET + '.sig'):
        shutil.copy(t.args.package / name, some)
    t.server.release = (some, t.args.version)
    t.fetch(code=1, says='no complete package')
    t.server.release = (t.args.package, '9.9.9')
    t.fetch(code=1, says='not one for this setup')
    t.nothing()


@case
def an_older_release_than_the_setup_is_refused(t):
    if not t.args.old:
        raise Skip('no --old package')
    t.server.release = (t.args.old, json.loads((t.args.old / (TARGET + '.json')).read_bytes())['version'])
    t.fetch(code=1, says='older than this setup')
    assert not any(t.parent.iterdir())


@case
def no_network_and_no_other_feed(t):
    t.env['OPENMERCS_FIXTURE'] = 'http://127.0.0.1:9'
    t.fetch(code=1, says='on the internet')
    t.env['OPENMERCS_FIXTURE'] = 'https://example.invalid'
    t.fetch(code=1, says='loopback')
    del t.env['OPENMERCS_FIXTURE']
    t.fetch(code=1, says='does not look for releases')
    assert not any(t.parent.iterdir())
    # The whole package needs none.
    t.run(t.args.updater, 'install', t.args.package, t.root)
    t.installed()


@case
def an_installation_is_not_overwritten(t):
    t.run(t.args.updater, 'install', t.args.package, t.root)
    before = {p: p.stat().st_mtime_ns for p in t.root.rglob('*')}
    t.fetch(code=1, says='already installed in this folder')
    assert before == {p: p.stat().st_mtime_ns for p in t.root.rglob('*')}
    t.run(t.args.updater, 'vouch', t.root)
    helper = t.root / ('mercs-update' + EXE)
    good = helper.read_bytes()
    helper.write_bytes(good + b'A')
    t.run(t.args.updater, 'vouch', t.root, code=1)
    helper.write_bytes(good)
    # Removal's folder may be used again, a stranger's not.
    t.run(helper, 'remove')
    t.fetch()
    other = t.parent / 'Other'
    other.mkdir()
    (other / 'note.txt').write_text('mine')
    t.run(t.args.updater, 'fetch', other, code=1)
    assert [p.name for p in other.iterdir()] == ['note.txt']


@case
def a_repair_from_the_feed(t):
    t.fetch()
    helper = t.root / ('mercs-update' + EXE)
    slot, = (p for p in t.root.iterdir() if p.is_dir())
    (slot / 'licences/COPYING').write_text('damage')
    t.run(helper, 'verify', code=1)
    t.server.fault = 'cut'
    t.run(helper, 'repair', '--words', says=['Downloading', 'Repaired'])
    t.run(helper, 'verify')
    if t.args.old:
        t.server.fault = ''
        t.server.release = (t.args.old, json.loads((t.args.old / (TARGET + '.json')).read_bytes())['version'])
        t.run(helper, 'repair', '--words', code=1, says='Update it from the launcher')


def mine(t, name='My files'):
    """The package as a player downloads it, in a folder of his own."""
    there = t.dir / name
    there.mkdir(exist_ok=True)
    for f in t.args.package.glob(TARGET + '*'):
        shutil.copy(f, there)
    return there


def picture(folder):
    return {p: (p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).hexdigest())
            for p in folder.rglob('*') if p.is_file()}


def survey(t, folder, state, *more):
    """The lines a setup reads, and the words it shows."""
    said = t.run(t.args.updater, 'survey', folder, *more)
    lines = said.splitlines()
    first, = (x.split() for x in lines if x.startswith('FILES '))
    latest = [x.split() for x in lines if x.startswith('LATEST ')]
    assert first[1] == state, said
    return first, latest[0] if latest else None, '\n'.join(x[4:] for x in lines if x.startswith('SAY '))


@case
def own_files_complete_need_no_network(t):
    own = mine(t)
    t.env['OPENMERCS_FIXTURE'] = 'http://127.0.0.1:9'
    before = picture(own)
    first, latest, words = survey(t, own, 'complete')
    assert first[2:] == [t.args.version, str(t.args.size), t.args.age] and latest is None and 'no network' in words
    t.run(t.args.updater, 'install', own, t.root)
    t.installed()
    assert picture(own) == before


@case
def own_files_a_folder_down_and_under_a_browsers_names(t):
    own = mine(t)
    packs = sorted(own.glob('*.pack'))
    packs[0].rename(own / packs[0].name.replace('.pack', ' (1).pack'))
    (own / (TARGET + '.json')).rename(own / (TARGET + ' (2).json'))
    # Two names crossed: what is in a pack decides, not what it is called.
    packs[1].rename(own / 'x')
    packs[2].rename(packs[1])
    (own / 'x').rename(packs[2])
    t.env['OPENMERCS_FIXTURE'] = 'http://127.0.0.1:9'
    before = picture(own)
    survey(t, own.parent, 'complete')
    t.run(t.args.updater, 'install', own.parent, t.root)
    t.installed()
    assert picture(own) == before


@case
def own_files_in_part_bring_only_the_rest(t):
    own = mine(t)
    packs = sorted(own.glob('*.pack'))
    packs[0].unlink()
    data = bytearray(packs[1].read_bytes())
    data[-1] ^= 1
    packs[1].write_bytes(data)
    packs[2].write_bytes(packs[2].read_bytes()[:-1])
    before = picture(own)
    _, latest, words = survey(t, own, 'part')
    lost = sum(p['size'] for p in t.args.parts[:3])
    assert latest[1:3] == [t.args.version, str(t.args.size)] and latest[4] == str(t.args.size - lost), latest
    missing, spoiled = words.split('MISSING')[1].split('NOT WHOLE')
    assert packs[0].name in missing and packs[1].name in spoiled and packs[2].name in spoiled, words
    assert packs[3].name not in words and 'only the rest' in words
    t.server.asked.clear()
    t.fetch('--from', own, '--words', says=['Copying your files of', 'Downloading'])
    assert sorted(x for x in t.server.asked if x.endswith('.pack')) == [p.name for p in packs[:3]], t.server.asked
    t.installed()
    assert picture(own) == before
    # Without a list of its own the latest release's says what they are.
    (own / (TARGET + '.sig')).unlink()
    first, latest, words = survey(t, own, 'part')
    assert first[2] == '-' and int(latest[4]) == t.args.size - lost and 'signature' in words
    # Offline the words still say what is missing, and where to get it.
    shutil.copy(t.args.package / (TARGET + '.sig'), own)
    t.env['OPENMERCS_FIXTURE'] = 'http://127.0.0.1:9'
    _, latest, words = survey(t, own, 'part')
    assert latest is None and 'on the internet' in words and packs[0].name in words and '/releases' in words


@case
def own_files_are_not_believed(t):
    """Right names and sizes, a list signed by someone else, and a pack that
    changes after it was looked at."""
    own = mine(t)
    packs = sorted(own.glob('*.pack'))
    for p in packs:
        p.write_bytes(bytes(p.stat().st_size))
    listed = (own / (TARGET + '.json')).read_text()
    (own / (TARGET + '.json')).write_text(listed.replace(t.args.parts[0]['sha256'], hashlib.sha256(
        packs[0].read_bytes()).hexdigest()))
    _, latest, words = survey(t, own, 'part')
    assert latest[4] == '0' and 'None of these packs belongs to it' in words
    t.run(t.args.updater, 'install', own, t.root, code=1)
    t.nothing()
    t.server.asked.clear()
    t.fetch('--from', own)
    assert len({x for x in t.server.asked if x.endswith('.pack')}) == len(packs)
    t.installed()


@case
def own_files_of_another_release(t):
    if not t.args.old:
        raise Skip('no --old package')
    own = t.dir / 'Older'
    shutil.copytree(t.args.old, own)
    first, latest, words = survey(t, own, 'complete')
    assert first[4] == 'older' and 'older than this setup' in words and latest is None
    # Both releases in one folder, as a second download leaves them.
    for f in t.args.package.glob(TARGET + '*'):
        shutil.copy(f, own / (f.stem + ' (1)' + f.suffix))
    first, _, _ = survey(t, own, 'complete')
    assert first[2] == t.args.version, 'the newest complete one'
    for f in own.glob('* (1).pack'):
        f.unlink()
    sorted(own.glob('*.pack'))[0].unlink()
    for f in own.glob('* (1).*'):
        f.unlink()
    first, latest, words = survey(t, own, 'part')
    assert first[2] != t.args.version and latest[4] == '0' and 'The latest release is OpenMercs ' + t.args.version in words
    # An older package installs without a network, as it always did.
    shutil.copy(sorted(t.args.old.glob('*.pack'))[0], own)
    t.run(t.args.updater, 'install', own, t.root)
    # Nothing at all.
    empty = t.dir / 'Nothing'
    empty.mkdir()
    _, latest, words = survey(t, empty, 'none')
    assert latest and 'There are no files' in words


@case
def a_copy_of_own_files_can_be_stopped(t):
    own = mine(t)
    sorted(own.glob('*.pack'))[-1].unlink()
    before = picture(own)
    p = t.start(t.args.updater, 'fetch', t.root, '--from', own, '--progress', '--attended', stdin=subprocess.PIPE)
    t.some(p, 1)
    p.stdin.write(b'cancel\n')
    p.stdin.flush()
    code = p.wait(30)
    # On a fast drive the copies may be done before the word is heard.
    assert code in (0, 11) and not t.kept.exists() and picture(own) == before
    if code == 11:
        t.nothing()


def alone(t):
    """The setup by itself in a downloads folder."""
    there = t.dir / 'Downloads'
    there.mkdir(exist_ok=True)
    return Path(shutil.copy(t.args.setup, there))


def terminal(t, command, answer=None, stop_at=None):
    """The same at a terminal: someone answers, or presses Ctrl-C."""
    import pty
    pid, fd = pty.fork()
    if pid == 0:
        os.execvpe('bash', ['bash', *map(str, command)], t.env)
    said = b''
    answered = stopped = False
    while True:
        try:
            piece = os.read(fd, 4096)
        except OSError:
            break
        if not piece:
            break
        said += piece
        if answer is not None and not answered and b'[Y/n]' in said:
            os.write(fd, answer)
            answered = True
        if stop_at and not stopped and t.arrived() > stop_at:
            os.write(fd, b'\x03')
            stopped = True
    code = os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])
    said = said.decode('utf8', 'replace')
    with (t.dir / 'log.txt').open('a', encoding='utf8') as log:
        log.write(f'terminal {command} {code}\n{said}\n')
    return code, said


def inside(t, prepare, command):
    """In a mount namespace of its own, where this user may mount."""
    if subprocess.run(['unshare', '-rm', 'true'], capture_output=True).returncode:
        raise Skip('no user namespaces')
    return ['unshare', '-rm', 'bash', '-c', prepare + ' && "$@"', 'x', *command]


@linux
def setup_alone_asks_or_is_told(t):
    setup = alone(t)
    t.run('bash', setup, '--dest', t.root, code=1, says='with --download')
    code, said = terminal(t, [setup, '--dest', t.root], b'n\n')
    assert code == 0 and 'Nothing was changed' in said and 'to download' in said and 'free' in said and '--package' in said, said
    assert not any(t.parent.iterdir())
    code, said = terminal(t, [setup, '--dest', t.root], b'\n')
    assert code == 0 and 'Downloading OpenMercs' in said and 'Verified' in said, said
    assert (t.root / 'OpenMercs-Setup-linux-x64.sh').read_bytes() == setup.read_bytes()
    entry = Path(t.env['XDG_DATA_HOME']) / 'applications/openmercs.desktop'
    assert f'Path={t.root}\n' in entry.read_text()
    t.installed()
    installed = t.root / 'OpenMercs-Setup-linux-x64.sh'
    t.run('bash', setup, '--download', '--dest', t.root, code=1, says='Updates page')
    slot, = (p for p in t.root.iterdir() if p.is_dir())
    (slot / 'licences/COPYING').write_text('damage')
    t.run('bash', installed, '--dest', t.root, '--repair', '--download', says='Verified')
    t.run('bash', installed, '--dest', t.root, '--remove')
    # An older build's bootstrap, left by removal, gives way to the release's.
    left = [p for p in t.root.iterdir() if p.is_dir()]
    for p in left:
        shutil.rmtree(p)
    with (t.root / 'mercs-update').open('ab') as f:
        f.write(b'A')
    t.run('bash', setup, '--dest', t.root, '--download', '--no-menu', says='Verified')


@linux
def setup_stopped_carries_on_or_is_forgotten(t):
    setup = alone(t)
    t.server.fault = 'slow'
    code, said = terminal(t, [setup, '--download', '--dest', t.root], stop_at=t.args.size // 4)
    assert code == 1 and 'is kept in' in said and '--forget' in said, said
    t.nothing()
    t.run('bash', setup, '--forget', '--dest', t.root, says='was deleted')
    assert not any(t.parent.iterdir())
    code, said = terminal(t, [setup, '--download', '--dest', t.root], stop_at=t.args.size // 4)
    assert code == 1
    t.server.fault = ''
    t.run('bash', setup, '--download', '--dest', t.root, says=['already here from an earlier start', 'Verified'])
    t.installed()


@linux
def setup_with_a_package_uses_no_network(t):
    setup = alone(t)
    for f in t.args.package.glob('linux-x64*'):
        shutil.copy(f, setup.parent)
    t.env['OPENMERCS_FIXTURE'] = 'http://127.0.0.1:9'
    packs = sorted(setup.parent.glob('*.pack'))
    whole = packs[1].read_bytes()
    packs[1].write_bytes(whole[:-1])
    packs[2].rename(t.dir / 'away')
    t.run('bash', setup, '--dest', t.root, code=1,
          says=['MISSING\n' + packs[2].name, 'NOT WHOLE, OR OF ANOTHER RELEASE\n' + packs[1].name, 'on the internet'])
    packs[1].write_bytes(whole)
    (t.dir / 'away').rename(packs[2])
    t.run('bash', setup, '--dest', t.root, says=['Verifying the signed package', 'Verified'])
    t.installed()


@linux
def setup_with_a_players_own_files(t):
    setup = alone(t)
    own = mine(t)
    packs = sorted(own.glob('*.pack'))
    held = packs[1].read_bytes()
    packs[1].unlink()
    before = picture(own)
    t.run('bash', setup, '--dest', t.root, '--package', own, code=1, says=[packs[1].name, 'with --download'])
    t.nothing()
    code, said = terminal(t, [setup, '--dest', t.root, '--package', own], b'n\n')
    assert code == 0 and 'Download the rest and install it' in said and 'copied from your files' in said, said
    t.server.asked.clear()
    t.run('bash', setup, '--dest', t.root, '--package', own, '--download', says=['Copying your files of', 'Verified'])
    assert [x for x in t.server.asked if x.endswith('.pack')] == [packs[1].name], t.server.asked
    t.installed()
    assert picture(own) == before
    # All of it, one folder up, without a network and without --download.
    packs[1].write_bytes(held)
    t.env['OPENMERCS_FIXTURE'] = 'http://127.0.0.1:9'
    second = t.parent / 'Second'
    t.run('bash', setup, '--dest', second, '--package', t.dir, '--no-menu', says=['every one is whole', 'Verified'])
    t.run('bash', setup, '--dest', t.parent / 'Third', '--package', t.dir / 'nowhere', code=1, says='there is no folder')


@linux
def setup_cut_off_runs_nothing(t):
    setup = alone(t)
    data = setup.read_bytes()
    setup.write_bytes(data[:len(data) * 2 // 3])
    t.run('bash', setup, '--download', '--dest', t.root, code=1, says='did not arrive whole')
    setup.write_bytes(data[:data.rindex(b": <<'__OPENMERCS_VERIFIER__'")])
    t.run('bash', setup, '--download', '--dest', t.root, code=1, says='did not arrive whole')
    assert not any(t.parent.iterdir())


@linux
def setup_without_room_or_curl(t):
    setup = alone(t)
    small = f'mount -t tmpfs -o size=20m none "{t.parent}"'
    said = t.run(*inside(t, small, [t.args.updater, 'fetch', t.root, '--words']), code=1)
    assert 'room' in said and 'is kept' in said, said
    # The setup refuses root, and the namespace's user looks like it.
    fake = t.dir / 'bin'
    fake.mkdir()
    (fake / 'id').write_text('#!/bin/sh\necho 1000\n')
    (fake / 'id').chmod(0o755)
    t.env['PATH'] = f'{fake}:{t.env["PATH"]}'
    t.run(*inside(t, small, ['bash', setup, '--download', '--dest', t.root]), code=1,
          says='not enough room')
    t.run(*inside(t, 'mount --bind /dev/null /usr/bin/curl', ['bash', setup, '--download', '--dest', t.root]),
          code=1, says='apt install curl')
    t.nothing()


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('updater', type=Path)
    p.add_argument('package', type=Path)
    p.add_argument('scratch', type=Path)
    p.add_argument('--setup', type=Path)
    p.add_argument('--old', type=Path, help='a package of an earlier version than the updater')
    args = p.parse_args()
    for name in ('updater', 'package', 'scratch', 'setup', 'old'):
        if getattr(args, name):
            setattr(args, name, getattr(args, name).resolve())
    args.scratch.mkdir(parents=True)
    meta = json.loads((args.package / (TARGET + '.json')).read_bytes())
    args.parts = meta['parts']
    args.version, args.size = meta['version'], sum(x['size'] for x in meta['parts'])
    own = json.loads(subprocess.check_output([args.updater, '--release-info']))['version']
    numbers = [tuple(map(int, v.split('-')[0].split('.'))) for v in (args.version, own)]
    args.age = 'same' if args.version == own else 'older' if numbers[0] < numbers[1] else 'newer'

    def one(run):
        try:
            with fixture() as server:
                run(Place(args, run.__name__, server))
            return 'PASS', ''
        except Skip as why:
            return 'SKIP', str(why)
        except Exception as why:
            return 'FAIL', f'{type(why).__name__}: {why}'

    runs = [c for c in CASES if args.setup or not hasattr(c, 'linux')]
    with ThreadPoolExecutor(6) as pool:
        results = list(zip(runs, pool.map(one, runs)))
    for run, (result, why) in results:
        print(result, run.__name__.replace('_', ' '), why)
    counts = [sum(r[0] == k for _, r in results) for k in ('PASS', 'SKIP', 'FAIL')]
    print('{} passed, {} skipped, {} failed'.format(*counts))
    sys.exit(1 if counts[2] else 0)


if __name__ == '__main__':
    main()

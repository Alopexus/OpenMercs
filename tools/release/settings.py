"""The one place a release's numbers are written: release.json beside this file.

The release tools read it. A few files cannot: the crates, their lock files, the Android
app's own check and two workflow lines. `set` and `sync` write those, `check` finds any
that disagree, and gate.py refuses a release while one does.

  settings.py get version|tag|sequence|protocol|rules
  settings.py check
  settings.py set 1.0.2 [--sequence N]   the next version, at the next sequence
  settings.py sync                       take the protocol and ruleset from the game's source
"""
import argparse
import json
from pathlib import Path
import re
import sys
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[2]
FILE = 'tools/release/release.json'
VERSION = r'(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-rc\.(?:0|[1-9]\d*))?'
# The game's source decides these two. Nothing here writes them.
SOURCE = {
    'protocol': ('crates/mercs-net/src/msg.rs', r'(?m)^pub const PROTOCOL_VERSION: u16 = (\d+);$'),
    'rules': ('crates/mercs-campaign/src/save.rs', r'(?m)^const RULESET_VERSION: u16 = (\d+);$'),
}


def load(root=ROOT):
    data = json.loads((Path(root)/FILE).read_bytes())
    origin = data.get('rehearse_from', {})
    if (set(data) != {'version', 'sequence', 'protocol', 'rules', 'rehearse_from'}
            or set(origin) != {'version', 'sequence'}
            or not all(isinstance(v, str) and re.fullmatch(VERSION, v)
                       for v in (data['version'], origin['version']))
            or not all(type(v) is int and v > 0 for v in
                       (data['sequence'], data['protocol'], data['rules'], origin['sequence']))
            or not order(origin['version']) < order(data['version'])
            or not origin['sequence'] < data['sequence']):
        raise ValueError('invalid release settings')
    return SimpleNamespace(**dict(data, rehearse_from=(origin['version'], origin['sequence'])),
                           tag='v'+data['version'], core=data['version'].split('-', 1)[0])


def order(version):
    core, _, candidate = version.partition('-rc.')
    return [int(n) for n in core.split('.')] + ([0, int(candidate)] if candidate else [1, 0])


def written(s):
    """Every copy of a number outside release.json: its file, a pattern around it, its value."""
    for name in ('net', 'update', 'launcher', 'addons'):
        value = s.core if name == 'net' else s.version
        yield f'crates/mercs-{name}/Cargo.toml', r'(?m)^(version = ")([^"]+)("$)', value
        yield 'Cargo.lock', rf'(name = "mercs-{name}"\nversion = ")([^"]+)(")', value
        if name in ('net', 'addons'):
            yield ('crates/mercs-client-android/Cargo.lock',
                   rf'(name = "mercs-{name}"\nversion = ")([^"]+)(")', value)
    java = 'crates/mercs-client-android/java/RuntimeData.java'
    yield java, r'(require\(protocol == )(\d+)( && rules == )', s.protocol
    yield java, r'( && rules == )(\d+)( && "previous-healthy")', s.rules
    java = 'tools/android/RuntimeDataTests.java'
    yield java, r'( PROTOCOL = )(\d+)(,)', s.protocol
    yield java, r'( RULES = )(\d+)(;)', s.rules
    # A job's condition runs before any checkout, and an input's default is fixed text.
    yield '.github/workflows/promote.yml', r"(inputs\.tag == ')([^']+)(')", s.tag
    yield '.github/workflows/release.yml', r'(?m)^( +default: )(v\S+)($)', s.tag


def disagreements(root=ROOT):
    s, found = load(root), []
    for name, (file, pattern) in SOURCE.items():
        have = re.findall(pattern, (Path(root)/file).read_text(encoding='utf8'))
        if have != [str(getattr(s, name))]:
            found.append(f'{file}: {name} is {", ".join(have) or "missing"}, release.json says {getattr(s, name)}')
    for file, pattern, value in written(s):
        have = [m[2] for m in re.finditer(pattern, (Path(root)/file).read_text(encoding='utf8'))]
        if not have or any(h != str(value) for h in have) or len(have) != 1:
            found.append(f'{file}: {", ".join(have) or "missing"}, expected {value}')
    return found


def write(root, data):
    root = Path(root)
    keep = (root/FILE).read_bytes()
    text = json.dumps(data, indent=2).replace('{\n    "version"', '{"version"')
    text = re.sub(r'\{"version": ("[^"]+"),\n\s+"sequence": (\d+)\n\s+\}', r'{"version": \1, "sequence": \2}', text)
    (root/FILE).write_text(text+'\n', encoding='utf8', newline='\n')
    try:
        settings, files = load(root), {}
        for file, pattern, value in written(settings):
            text = files.setdefault(file, (root/file).read_text(encoding='utf8'))
            files[file], count = re.subn(pattern, lambda m: m[1]+str(value)+m[3], text)
            if count != 1:
                raise ValueError(f'{file}: expected one place to write, found {count}')
    except (OSError, ValueError):
        (root/FILE).write_bytes(keep)
        raise
    for file, text in files.items():
        (root/file).write_text(text, encoding='utf8', newline='\n')


def advance(root, version, sequence=None):
    """The next version. The one before it becomes the rehearsal's installed copy, still at
    a sequence that no real release has used."""
    now = load(root)
    sequence = now.sequence+1 if sequence is None else sequence
    if not re.fullmatch(VERSION, version) or order(version) <= order(now.version) or sequence <= now.sequence:
        raise ValueError('the version and the sequence must both advance')
    write(root, dict(version=version, sequence=sequence, protocol=now.protocol, rules=now.rules,
                     rehearse_from=dict(version=now.version, sequence=now.rehearse_from[1])))


def sync(root):
    now = load(root)
    found = {name: int(re.search(pattern, (Path(root)/file).read_text(encoding='utf8'))[1])
             for name, (file, pattern) in SOURCE.items()}
    write(root, dict(version=now.version, sequence=now.sequence, **found,
                     rehearse_from=dict(zip(('version', 'sequence'), now.rehearse_from))))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('get').add_argument('name', choices=['version', 'tag', 'sequence', 'protocol', 'rules'])
    commands.add_parser('check')
    commands.add_parser('sync')
    bump = commands.add_parser('set')
    bump.add_argument('version')
    bump.add_argument('--sequence', type=int)
    args = parser.parse_args()
    if args.command == 'get':
        print(getattr(load(), args.name))
        sys.exit()
    if args.command == 'set':
        advance(ROOT, args.version, args.sequence)
    elif args.command == 'sync':
        sync(ROOT)
    problems = disagreements()
    print('\n'.join(problems) or 'Release settings agree: '+' '.join(
        f'{k} {getattr(load(), k)}' for k in ('version', 'sequence', 'protocol', 'rules')))
    sys.exit(bool(problems))

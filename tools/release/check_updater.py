"""Inspect a trusted, locally built updater without contacting its feed."""
import argparse
import json
from pathlib import Path
import re
import subprocess


def verify(info, revision, version, channel, key_id):
    expected = 'preview' if '-rc.' in version else 'stable'
    if channel not in ('local', expected):
        raise ValueError('release version and channel disagree')
    if not re.fullmatch('[0-9a-f]{40}', revision) or info['build'] != revision[:10]:
        raise ValueError('wrong updater revision')
    if info['version'] != version or info['channel'] != channel:
        raise ValueError('wrong updater version or channel')
    if info['repository'] != (None if channel == 'local' else 'Alopexus/OpenMercs'):
        raise ValueError('wrong release repository')
    ids = key_id.split(',')
    if (not all(re.fullmatch('[0-9a-f]{16}', item) for item in ids)
            or len(set(ids)) != len(ids) or not isinstance(info['key_ids'], list)
            or sorted(ids) != sorted(info['key_ids'])):
        raise ValueError('updater trust differs from approved key set')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('updater', type=Path)
    parser.add_argument('--revision', required=True)
    parser.add_argument('--version', required=True)
    parser.add_argument('--channel', choices=['stable','preview','local'], required=True)
    parser.add_argument('--key-id', required=True, help='Comma-separated IDs of all approved public update keys')
    args = parser.parse_args()
    data = json.loads(subprocess.check_output(
        [args.updater.resolve(), '--release-info'], timeout=10))
    verify(data, args.revision, args.version, args.channel, args.key_id)
    print('Updater configuration verified offline', args.version, args.channel, args.revision[:10])

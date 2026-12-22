"""Verify an existing sealed draft, then permit only its protected publication transition."""
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit
from urllib.request import build_opener, HTTPRedirectHandler, Request
import zipfile

REPOSITORY = 'Alopexus/OpenMercs'
# Isolated Python leaves this folder off the import path, so read the file itself.
VERSION = json.loads(Path(__file__).with_name('release.json').read_bytes())['version']
TAG = 'v' + VERSION
API = 'https://api.github.com/repos/' + REPOSITORY
SOURCE = f'OpenMercs-{VERSION}-source.zip'


def require(ok):
    if not ok:
        raise ValueError('release verification failed')


def snapshot(draft, number, revision):
    """Cover visible release text and all assets, excluding volatile download counters and URLs."""
    require(type(number) is int and number > 0 and re.fullmatch('[a-f0-9]{40}', revision))
    require(draft['id'] == number and draft['tag_name'] == TAG
            and draft['target_commitish'] == revision and draft['draft'] is True
            and draft['prerelease'] is False and draft['published_at'] is None)
    release = {k: draft[k] for k in ('id', 'tag_name', 'target_commitish', 'name', 'body',
                                      'draft', 'prerelease', 'created_at', 'updated_at')}
    assets = []
    names, ids = set(), set()
    for item in draft['assets']:
        name = item['name']
        require(re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]{0,199}', name)
                and name.lower() not in names and item['state'] == 'uploaded'
                and type(item['id']) is int and item['id'] > 0 and item['id'] not in ids
                and type(item['size']) is int and item['size'] > 0
                and re.fullmatch('sha256:[a-f0-9]{64}', item['digest']))
        names.add(name.lower())
        ids.add(item['id'])
        assets.append({k: item[k] for k in ('id', 'name', 'label', 'size', 'digest',
                                            'content_type', 'state', 'created_at', 'updated_at')})
    require(assets)
    release['assets'] = sorted(assets, key=lambda item: item['name'])
    data = json.dumps(release, sort_keys=True, separators=(',', ':')).encode('ascii')
    return hashlib.sha256(data).hexdigest()


def source_zip(path, revision):
    # Compare every uncompressed file to the pinned Git tree without extracting or running it.
    tree = subprocess.check_output(['git', 'ls-tree', '-r', '-z', revision])
    wanted = {}
    for record in tree.split(b'\0'):
        if not record:
            continue
        fields, name = record.split(b'\t', 1)
        mode, kind, oid = fields.split()
        require(kind == b'blob' and mode in (b'100644', b'100755'))
        wanted[name.decode('utf8')] = oid.decode('ascii')
    require(wanted)
    directories = {parent.as_posix()+'/' for name in wanted for parent in Path(name).parents}
    prefix = f'OpenMercs-{VERSION}/'
    with zipfile.ZipFile(path) as archive:
        entries = archive.infolist()
        base = prefix if all(info.filename.startswith(prefix) for info in entries) else ''
        for info in entries:
            name = info.filename[len(base):]
            require(info.filename == info.orig_filename and not stat.S_ISLNK(info.external_attr >> 16))
            if info.is_dir():
                require(not info.file_size and (name == '' or name in directories))
                continue
            require(name in wanted)
            h = hashlib.sha1(f'blob {info.file_size}\0'.encode('ascii'))
            with archive.open(info) as stream:
                while chunk := stream.read(1024 * 1024):
                    h.update(chunk)
            require(h.hexdigest() == wanted.pop(name))
    require(not wanted)


def checksums(root, assets):
    expected = {k: v for k, v in assets.items() if k != 'SHA256SUMS'}
    seen = {}
    for line in (root/'SHA256SUMS').read_text(encoding='ascii').splitlines():
        digest, name = line.split('  ', 1)
        require(name not in seen)
        seen[name] = digest
    require(seen == expected and SOURCE in seen)


class AssetRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        # Never forward an API credential to a signed object URL.
        url = urlsplit(newurl)
        require(req.get_method() == 'GET' and '/releases/assets/' in req.full_url
                and url.scheme == 'https' and url.netloc in
                ('release-assets.githubusercontent.com', 'objects.githubusercontent.com'))
        return Request(newurl)


class GitHub:
    def __init__(self, token):
        require(token)
        self.token = token
        self.opener = build_opener(AssetRedirect())

    def request(self, route, *, publish=False, binary=False):
        headers = {'Authorization': 'Bearer ' + self.token,
                   'Accept': 'application/octet-stream' if binary else 'application/vnd.github+json'}
        if publish:
            headers['Content-Type'] = 'application/json'
        request = Request(API+route, headers=headers, method='PATCH' if publish else 'GET',
                          data=b'{"draft":false}' if publish else None)
        return self.opener.open(request, timeout=120)

    def get(self, route, *, publish=False):
        with self.request(route, publish=publish) as response:
            require(response.status == 200)
            return json.load(response)

    def download(self, asset, dest):
        with self.request('/releases/assets/'+str(asset['id']), binary=True) as response:
            require(response.status == 200)
            remaining = asset['size']
            h = hashlib.sha256()
            with dest.open('xb') as out:
                while data := response.read(1024 * 1024):
                    remaining -= len(data)
                    require(remaining >= 0)
                    h.update(data)
                    out.write(data)
            require(remaining == 0 and asset['digest'] == 'sha256:'+h.hexdigest())


def inspect(api, number, revision, seal):
    for ref in ('heads/main', 'tags/'+TAG):
        obj = api.get('/git/ref/'+ref)['object']
        require(obj['type'] == 'commit' and obj['sha'] == revision)
    draft = api.get('/releases/'+str(number))
    require(snapshot(draft, number, revision) == seal)
    return draft


def verify(api, number, revision, receipt):
    import gate
    gate.version(TAG)
    public = os.environ['EVIDENCE_PUBLIC_KEY']
    keys = [public, *os.environ['OPENMERCS_UPDATE_KEYS'].split(',')]
    require(all(re.fullmatch('[a-f0-9]{64}', k) and len(set(bytes.fromhex(k))) > 1 for k in keys)
            and len(keys) == len(set(keys)))
    expected = json.loads(base64.b64decode(receipt['body'], validate=True))['draft']
    require(expected['id'] == number)
    seal = expected['sha256']
    draft = inspect(api, number, revision, seal)
    with tempfile.TemporaryDirectory() as fresh:
        root = Path(fresh)
        require(sum(item['size'] for item in draft['assets']) < shutil.disk_usage(root).free)
        for item in draft['assets']:
            api.download(item, root/item['name'])
        assets = gate.check(root, revision, TAG, public, receipt)
        checksums(root, assets)
        source_zip(root/SOURCE, revision)
    inspect(api, number, revision, seal)
    return seal


def publish(api, number, revision, seal):
    inspect(api, number, revision, seal)
    result = api.get('/releases/'+str(number), publish=True)
    require(result['id'] == number and result['draft'] is False and result['tag_name'] == TAG
            and result['target_commitish'] == revision and result['prerelease'] is False)


def main():
    env = os.environ
    action, = sys.argv[1:]
    revision = env['REVIEWED_SHA']
    number = int(env['DRAFT_ID'])
    require(number > 0 and str(number) == env['DRAFT_ID'] and re.fullmatch('[a-f0-9]{40}', revision))
    if action == 'seal':
        print(snapshot(json.load(sys.stdin), number, revision))
        return
    read_token = env.pop('DRAFT_READ_TOKEN', None)
    publish_token = env.pop('DRAFT_PUBLISH_TOKEN', None)
    encoded_receipt = env.pop('PRIVATE_RUN_RECEIPT', None)
    require(env['GITHUB_REPOSITORY'] == REPOSITORY and env['GITHUB_EVENT_NAME'] == 'workflow_dispatch'
            and env['GITHUB_REF'] == 'refs/heads/main' and env['TAG'] == TAG
            and env['ENABLE_RELEASE_PROMOTION'] == 'true' and env['GITHUB_SHA'] == revision
            and subprocess.check_output(['git','rev-parse','HEAD'], text=True).strip() == revision)
    if action == 'verify':
        api = GitHub(read_token)
        receipt = json.loads(encoded_receipt)
        seal = verify(api, number, revision, receipt)
        with open(env['GITHUB_OUTPUT'], 'a', encoding='ascii') as out:
            out.write('seal='+seal+'\n')
    elif action == 'publish':
        require(env['EXCLUSIVE_WRITER_SHA'] == revision and re.fullmatch('[a-f0-9]{64}', env['SEAL']))
        publish(GitHub(publish_token), number, revision, env['SEAL'])
    else:
        raise ValueError('unknown promotion operation')


if __name__ == '__main__':
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    try:
        main()
    except Exception:
        sys.exit('Promotion stopped. Check the private release record and current draft state before retrying.')

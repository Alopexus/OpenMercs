"""Offline promotion invariants. No release service, deploy token or signing operation."""
import base64
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from urllib.request import Request
import zipfile

import gate
import promotion as p

REV = '1' * 40


def draft():
    item = dict(id=22, name='payload.zip', label=None, state='uploaded', content_type='application/zip',
                size=4, digest='sha256:'+hashlib.sha256(b'test').hexdigest(), created_at='a', updated_at='b')
    return dict(id=11, name='release', body='notes', draft=True, prerelease=False, published_at=None,
                tag_name=p.TAG, target_commitish=REV, created_at='a', updated_at='b', assets=[item])


class Offline:
    def __init__(self):
        self.record = draft()
        self.calls = []
        self.refs = {'/git/ref/heads/main': REV, '/git/ref/tags/'+p.TAG: REV}

    def get(self, route, *, publish=False):
        self.calls.append((route, publish))
        if route in self.refs:
            return {'object': dict(type='commit', sha=self.refs[route])}
        if route != '/releases/11':
            raise ValueError()
        return dict(self.record, draft=False) if publish else self.record

    def download(self, item, path):
        path.write_bytes(b'test')


class DraftChecks(unittest.TestCase):
    def setUp(self):
        self.api = Offline()
        self.seal = p.snapshot(self.api.record, 11, REV)

    def test_only_existing_release_transition(self):
        p.publish(self.api, 11, REV, self.seal)
        self.assertEqual(self.api.calls, [('/git/ref/heads/main',False),('/git/ref/tags/'+p.TAG,False),
                                          ('/releases/11',False),('/releases/11',True)])

    def test_no_publication_after_changes(self):
        for field, value in [('id',12),('draft',False),('body','changed'),('prerelease',True),
                             ('tag_name','v9'),('target_commitish','main'),('assets',[])]:
            api = Offline()
            api.record[field] = value
            with self.assertRaises(ValueError):
                p.publish(api, 11, REV, self.seal)
            self.assertFalse(any(write for _,write in api.calls))
        for ref in self.api.refs:
            api = Offline()
            api.refs[ref] = '2'*40
            with self.assertRaises(ValueError):
                p.publish(api, 11, REV, self.seal)
            self.assertFalse(any(write for _,write in api.calls))

    def test_strict_asset_identity(self):
        for key,value in [('name','../test'),('id',42),('state','new'),('digest','sha256:'+'2'*64)]:
            api = Offline()
            api.record['assets'][0][key] = value
            with self.assertRaises(ValueError):
                p.publish(api, 11, REV, self.seal)
            self.assertFalse(any(write for _,write in api.calls))
        self.api.record['assets'] *= 2
        with self.assertRaises(ValueError):
            p.snapshot(self.api.record, 11, REV)

    def test_unsigned_evidence_cannot_pass_real_gate(self):
        body = json.dumps(dict(draft=dict(id=11, sha256=self.seal))).encode()
        invalid = dict(body=base64.b64encode(body).decode(), signature='00'*64)
        from cryptography.exceptions import InvalidSignature
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        def temporary_public():
            return Ed25519PrivateKey.generate().public_key().public_bytes_raw().hex()
        with patch.object(gate, 'version'), patch.dict(p.os.environ, EVIDENCE_PUBLIC_KEY=temporary_public(),
                                                       OPENMERCS_UPDATE_KEYS=temporary_public()):
            with self.assertRaises(InvalidSignature):
                p.verify(self.api, 11, REV, invalid)
            with self.assertRaises(KeyError):
                p.verify(self.api, 11, REV, {})
            with patch.dict(p.os.environ, EVIDENCE_PUBLIC_KEY='00'*32), self.assertRaises(ValueError):
                p.verify(self.api, 11, REV, invalid)
        self.assertFalse(any(write for _,write in self.api.calls))

    def test_never_forward_authorization(self):
        request = Request(p.API+'/releases/assets/1', headers={'Authorization':'synthetic'})
        redirect = p.AssetRedirect()
        target = redirect.redirect_request(request,None,302,'',{},'https://release-assets.githubusercontent.com/a')
        self.assertNotIn('Authorization', target.headers)
        for scheme in ('http://release-assets.githubusercontent.com/a','https://example.invalid/a'):
            with self.assertRaises(ValueError):
                redirect.redirect_request(request,None,302,'',{},scheme)

    def test_download_checks_bytes(self):
        class Response(io.BytesIO):
            status = 200
        with tempfile.TemporaryDirectory() as tmp:
            for i,data in enumerate([b'bad',b'xxxx',b'extra',b'test']):
                output = Path(tmp)/str(i)
                api = p.GitHub('synthetic')
                with patch.object(api, 'request', return_value=Response(data)):
                    if i == 3:
                        api.download(draft()['assets'][0], output)
                        self.assertEqual(output.read_bytes(), data)
                    else:
                        with self.assertRaises(ValueError):
                            api.download(draft()['assets'][0], output)

    def test_source_tree_and_checksums(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            blob = hashlib.sha1(b'blob 4\0test').hexdigest()
            tree = f'100644 blob {blob}\tCOPYING\0'.encode()
            with patch.object(p.subprocess, 'check_output', return_value=tree):
                for name, data in [('COPYING',b'bad'),('../COPYING',b'test'),
                                   (f'OpenMercs-{p.VERSION}/COPYING',b'test')]:
                    with zipfile.ZipFile(root/p.SOURCE, 'w') as archive:
                        archive.writestr(name, data)
                    if name.startswith('OpenMercs-'):
                        p.source_zip(root/p.SOURCE, REV)
                    else:
                        with self.assertRaises(ValueError):
                            p.source_zip(root/p.SOURCE, REV)
            line = gate.digest(root/p.SOURCE)+'  '+p.SOURCE+'\n'
            for text in ['', line+line, line]:
                (root/'SHA256SUMS').write_bytes(text.encode())
                inventory = {f.name:gate.digest(f) for f in root.iterdir()}
                if text == line:
                    p.checksums(root,inventory)
                else:
                    with self.assertRaises(ValueError):
                        p.checksums(root,inventory)

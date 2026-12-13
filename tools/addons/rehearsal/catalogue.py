"""Local catalogue rehearsal only. No production handler, keys, or external transport."""
import base64
from collections import Counter
from hashlib import sha256
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from threading import Lock, Thread
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.exceptions import InvalidSignature

DAY = 86400
PREFIX = "/v1/addons/"
LIMIT = (16 << 20) + 65536
REPO = "demo/harbor"
WORKFLOW = REPO + "/.github/workflows/review.yml@" + "a" * 40


def canonical(obj):
    return json.dumps(obj, ensure_ascii=True, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def sha(data):
    return sha256(data).hexdigest()


def require(ok, why):
    if not ok:
        raise ValueError(why)


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=")


def decode(data):
    return base64.b64decode(data + b"=" * (-len(data) % 4), altchars=b"-_", validate=True)


def identity(row):
    return row["id"] + "@" + row["version"]


def claims(record, now):
    return dict(iss="https://token.actions.githubusercontent.com", aud="openmercs-fixture",
                repository_id=101, repository_owner_id=17, repository=REPO, event_name="push",
                ref="refs/tags/" + record["tag"], sha=record["commit"], job_workflow_ref=WORKFLOW,
                iat=now, exp=now + 180)


def token(key, fields):
    body = b64(canonical(dict(alg="EdDSA", typ="JWT"))) + b"." + b64(canonical(fields))
    return (body + b"." + b64(key.sign(body))).decode()


class GitHub:
    """A fake public release service. No URL supplied by a creator is followed."""
    def __init__(self):
        self.assets = {}
        self.fail = {}
        self.calls = Counter()

    def publish(self, info, data, number):
        record = dict(info, repo=101, release=1000 + number, asset=number, commit=sha(data)[:40])
        self.assets[number] = (record.copy(), data)
        return record

    def inspect(self, row, source, full=False):
        self.calls[source + ".metadata"] += 1
        key = row["asset"]
        if key in self.fail:
            return self.fail[key], None
        if key not in self.assets:
            return 404, None
        meta, data = self.assets[key]
        if row != meta:
            return "changed", None
        self.calls[source + ".head"] += 1
        if len(data) != row["size"]:
            return "changed", None
        if not full:
            return 200, None
        self.calls[source + ".zip"] += 1
        if not 0 < len(data) <= LIMIT or sha(data) != row["sha256"]:
            return "changed", None
        return 200, data


class Directory:
    def __init__(self, github, oidc, cli):
        self.github, self.oidc, self.cli = github, oidc, cli
        self.now = 1800000000
        self.rows, self.snapshot = {}, None
        self.calls, self.quota = Counter(), Counter()
        self.outage = False

    def submit(self, row, jwt):
        require(set(row) == set("id version digest sha256 size name tag repo release asset commit".split()), "metadata only")
        header, body, signature = jwt.encode().split(b".")
        self.oidc.verify(decode(signature), header + b"." + body)
        require(json.loads(decode(header)) == dict(alg="EdDSA", typ="JWT"), "algorithm")
        fields = json.loads(decode(body))
        expected = claims(row, fields["iat"])
        require(fields == expected and fields["iat"] <= self.now < fields["exp"], "identity or lifetime")
        require(row["repo"] == 101 and row["id"].startswith("demo.harbor.") and row["tag"] == "v" + row["version"], "namespace")
        require(0 < row["size"] <= LIMIT and row["name"] == row["id"] + "-" + row["tag"] + ".zip", "asset")
        key = identity(row)
        if key in self.rows:
            require(row == self.rows[key]["row"], "immutable version conflict")
        else:
            require(not any(item["row"]["asset"] == row["asset"] for item in self.rows.values()), "duplicate asset")
            bucket = (row["repo"], self.now // 3600)
            self.quota[bucket] += 1
            require(self.quota[bucket] <= 8, "submission limit")
            require(self.github.inspect(row, "submit")[0] == 200, "asset unavailable")
            self.rows[key] = dict(row=row, receipt=sha(canonical(row))[:24], state="pending",
                                  reason="Awaiting rights and package review", availability="visible", missed=None)
        return {k: self.rows[key][k] for k in ("receipt", "state", "reason")}

    def review(self, key, rights):
        item = self.rows[key]
        require(item["state"] == "pending", "not pending")
        row = item["row"]
        status, data = self.github.inspect(row, "review", True)
        require(status == 200, "asset changed")
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "review.zip"
            path.write_bytes(data)
            info = self.cli("inspect", path)
        require(all(info[k] == row[k] for k in ("id", "version", "digest")), "manifest mismatch")
        if rights and info["manifest"]["attribution"]:
            item.update(state="approved", info=info, reason="Original CC0 fixture reviewed")
        else:
            item.update(state="rejected", reason="Provide redistribution permission")


class Publisher:
    def __init__(self):
        self.key = Ed25519PrivateKey.generate()
        self.history = []

    def sign(self, master, interrupt=False):
        rows, revoked = [], []
        for name, item in sorted(master.rows.items()):
            if item["state"] == "revoked":
                revoked.append(name)
            if item["state"] == "approved" and item["availability"] == "visible":
                row = item["row"]
                rows.append(dict(row=row, info=item["info"], source=REPO, license="CC0-1.0",
                                 url="https://github.com/" + REPO + "/releases/download/" + row["tag"] + "/" + row["name"]))
        body = dict(schema=1, sequence=len(self.history) + 1, issued=master.now, expires=master.now + 3*DAY,
                    key="local-catalogue", listings=rows, revoked=revoked)
        signed = canonical(dict(body=body, signature=self.key.sign(canonical(body)).hex()))
        if not interrupt:
            self.history.append(signed)
            master.snapshot = signed
        return signed


class Nights:
    """Record observations separately. Only a completed healthy sweep can count a miss."""
    def __init__(self, master):
        self.master, self.work, self.history = master, {}, []
        self.retry_at = 0

    def step(self, night, budget=2, control=True):
        master = self.master
        if any(r["night"] == night for r in self.history):
            return True
        if not control or master.now < self.retry_at:
            return False
        pending = self.work.setdefault(night, {})
        rows = {k: v for k, v in master.rows.items() if v["state"] == "approved"}
        for k, item in rows.items():
            if k in pending:
                continue
            if budget == 0:
                return False
            budget -= 1
            full = item["availability"] == "hidden"
            status, _ = master.github.inspect(item["row"], "night", full)
            pending[k] = status
            if status in (403, 429):
                self.retry_at = master.now + 60  # simulated Retry-After
                return False
        missing = {404, 410}
        frozen = sum(v != 200 for v in pending.values()) > len(rows) / 2
        for k, item in rows.items():
            status = pending[k]
            if status == "changed":
                item["availability"] = "review"
            elif frozen or item["availability"] == "review":
                continue
            elif status == 200:
                item.update(missed=None, availability="visible")
            elif status in missing:
                if item["missed"] is None:
                    item["missed"] = master.now
                elif master.now - item["missed"] >= DAY:
                    item["availability"] = "hidden"
        self.history.append(dict(night=night, covered=len(rows), frozen=frozen, outcomes=dict(pending),
                                 states={k: [v["availability"], v["missed"]] for k, v in rows.items()}))
        del self.work[night]
        return True


def start(master):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def send(self, status, data=b""):
            self.send_response(status)
            self.send_header("Content-Length", str(len(data)))
            if self.command == "GET" and master.snapshot:
                self.send_header("ETag", '"' + sha(master.snapshot) + '"')
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            if self.path != PREFIX + "index.json":
                return self.send(404)
            master.calls["index"] += 1
            if master.outage or not master.snapshot:
                return self.send(503)
            if self.headers.get("If-None-Match") == '"' + sha(master.snapshot) + '"':
                master.calls["304"] += 1
                return self.send(304)
            self.send(200, master.snapshot)

        def do_POST(self):
            if self.path != PREFIX + "submissions":
                return self.send(404)
            master.calls["submit"] += 1
            if master.outage:
                return self.send(503)
            try:
                size = int(self.headers["Content-Length"])
                require(0 < size <= 2048, "metadata size")
                auth = self.headers["Authorization"]
                require(auth.startswith("Bearer ") and len(auth) <= 4096, "token")
                receipt = master.submit(json.loads(self.rfile.read(size)), auth[7:])
            except (InvalidSignature, KeyError, TypeError, ValueError, AttributeError):
                return self.send(400, canonical({"reason": "Check release identity, quota and immutable asset details"}))
            self.send(200, canonical(receipt))

    server = HTTPServer(("127.0.0.1", 0), Handler)
    Thread(target=server.serve_forever, daemon=True).start()
    return server


def request(port, record=None, jwt=None, etag=None):
    connection = HTTPConnection("127.0.0.1", port, timeout=4)
    try:
        if record is None:
            connection.request("GET", PREFIX + "index.json", headers={"If-None-Match": etag or ""})
        else:
            connection.request("POST", PREFIX + "submissions", canonical(record), {"Authorization": "Bearer " + jwt})
        response = connection.getresponse()
        data = response.read(1048577)
        require(len(data) <= 1048576, "index too large")
        return response.status, data, response.getheader("ETag")
    finally:
        connection.close()


class Browser:
    """Proof client. Every byte comes from the fake release service."""
    def __init__(self, key, github, cli, folder):
        self.key, self.github, self.cli, self.folder = key, github, cli, folder
        self.cache, self.etag, self.checked, self.attempted = None, None, -DAY, -DAY
        self.lock = Lock()
        self.pins = {}
        self.offline = False

    def verify(self, data, now):
        envelope = json.loads(data)
        body = envelope["body"]
        self.key.verify(bytes.fromhex(envelope["signature"]), canonical(body))
        require(body["key"] == "local-catalogue" and body["schema"] == 1, "trust")
        require(body["issued"] <= now < body["expires"], "stale")
        if self.cache:
            old = self.cache["sequence"]
            require(body["sequence"] > old or self.cache == body, "rollback or equivocation")
        return body

    def browse(self, port, now, refresh=False):
        with self.lock:
            if (refresh or now - self.checked >= DAY) and now - self.attempted >= 5:
                self.attempted = now
                try:
                    status, data, tag = request(port, etag=self.etag)
                    if status == 200:
                        self.cache = self.verify(data, now)
                        self.etag = tag
                    else:
                        require(status == 304 and tag == self.etag and self.cache is not None, "offline")
                    self.checked, self.offline = now, False
                except (InvalidSignature, OSError, ValueError, KeyError, TypeError):
                    self.offline = True
            return self.cache

    def apply(self, keys, now, approve=False, unpin=False):
        require(approve and self.cache and self.cache["issued"] <= now < self.cache["expires"], "consent or expiry")
        entries = {identity(v["row"]): v for v in self.cache["listings"]}
        require(0 < len(keys) <= 12 and all(k in entries for k in keys), "unlisted")
        with TemporaryDirectory() as tmp:
            paths = []
            for index, key in enumerate(keys):
                entry = entries[key]
                row = entry["row"]
                require(unpin or self.pins.get(row["id"], key) == key, "pinned")
                require(entry["url"] == "https://github.com/" + REPO + "/releases/download/" +
                        row["tag"] + "/" + row["name"], "source")
                status, data = self.github.inspect(row, "download", True)
                require(status == 200 and len(data) == row["size"] and sha(data) == row["sha256"], "download")
                path = Path(tmp) / f"{index}.zip"
                path.write_bytes(data)
                info = self.cli("inspect", path)
                require(info == entry["info"] and all(info[f] == row[f] for f in ("id", "version", "digest")), "content")
                paths.append(path)
            # Exact approved selection. Store resolves dependencies before replacing the profile.
            result = self.cli("activate", self.folder, "review", *paths)
            if unpin:
                for key in keys:
                    self.pins.pop(entries[key]["row"]["id"], None)
            return result

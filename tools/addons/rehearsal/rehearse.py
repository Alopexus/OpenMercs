"""Run with the path to the extracted kit and a new private output folder."""
from concurrent.futures import ThreadPoolExecutor
import time
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat
import os
import sys
import zipfile
from catalogue import (Browser, DAY, Directory, Ed25519PrivateKey, GitHub, InvalidSignature, Nights,
                       Path, Publisher, canonical, claims, identity, json, request, sha, start, subprocess, token)

if not __debug__:
    sys.exit("Run without optimization")
kit, out = (Path(p).resolve() for p in sys.argv[1:])
out.mkdir()
sdk = kit / ("mercs-addons.exe" if os.name == "nt" else "mercs-addons")
assert sha(sdk.read_bytes()) == json.loads((kit / "sdk-pin.json").read_bytes())["sha256"]
store = out / "store"
env = dict(os.environ, MERCS_ADDONS_ROOT=str(store), MERCS_ADDONS_PROFILE="review", MERCS_ADDONS_SAFE="0")
checks = []


def cli(*args, environment=env):
    return json.loads(subprocess.check_output([sdk, *args], env=environment, stderr=subprocess.PIPE, timeout=15))


def reject(name, fn):
    try:
        fn()
    except (InvalidSignature, ValueError, subprocess.CalledProcessError):
        checks.append(name)
    else:
        raise AssertionError(name)


def project(name):
    dest = out / name
    subprocess.run([sys.executable, kit / "creator.py", "demo.harbor." + name, dest], check=True)
    return dest


def build(dest, tag, *deps):
    info = json.loads(subprocess.check_output([sys.executable, dest / "check.py", sdk, tag, *deps],
                                             stderr=subprocess.PIPE, timeout=30))
    return info, dest / "dist" / info["name"]


def edit(dest, version, target, rgb, deps):
    folder = dest / "package"
    manifest = json.loads((folder / "addon.json").read_bytes())
    data = canonical(dict(rgb=rgb))
    (folder / "blue.json").write_bytes(data)
    manifest.update(version=version, dependencies=deps, author="Harbor Studio", attribution="Original, CC0-1.0")
    manifest["entries"][0].update(target=target, sha256=sha(data))
    (folder / "addon.json").write_bytes(canonical(manifest))


gh = GitHub()
issuer = Ed25519PrivateKey.generate()
master = Directory(gh, issuer.public_key(), cli)
publisher = Publisher()
browser = Browser(publisher.key.public_key(), gh, cli, store)
server = start(master)
port = server.server_port
sweep = Nights(master)


def post(row, **changes):
    fields = claims(row, master.now)
    fields.update(changes)
    status, body, _ = request(port, row, token(issuer, fields))
    if status != 200:
        raise ValueError(status)
    return json.loads(body)


def workflow(info, archive, number, *, event="tag", success=True, draft=False, private=False):
    if event != "tag" or not success or draft or private:
        return None
    record = gh.publish(info, archive.read_bytes(), number)
    # Public metadata and a token-free HEAD must both succeed before submission.
    if gh.inspect(record, "workflow")[0] != 200:
        return None
    return record, post(record)


def publish():
    publisher.sign(master)
    master.now += 6
    return browser.browse(port, master.now, True)


def night(name, advance=DAY):
    master.now += advance
    assert not sweep.step(name, control=False)
    for _ in range(8):
        if sweep.step(name):
            break
        if master.now < sweep.retry_at:
            previous = gh.calls.copy()
            assert not sweep.step(name) and gh.calls == previous
            master.now = sweep.retry_at
    else:
        raise AssertionError("batch did not finish")
    previous = gh.calls.copy()
    assert sweep.step(name) and gh.calls == previous
    snapshot = publish()
    visible = [identity(v["row"]) for v in snapshot["listings"]]
    sweep.history[-1].update(sequence=snapshot["sequence"], visible=visible)
    return visible


def rehearse():
    dep = project("pigment")
    edit(dep, "1.0.0", "world.tint", [128, 174, 225], [])
    base, path = build(dep, "v1.0.0")
    for skip in [dict(event="pr"), dict(success=False), dict(draft=True), dict(private=True)]:
        assert workflow(base, path, 1, **skip) is None
    assert not master.calls
    record, receipt = workflow(base, path, 1)
    assert receipt == post(record) and receipt["state"] == "pending"
    master.outage = True
    reject("retryable outage", lambda: post(record))
    master.outage = False
    assert post(record) == receipt
    for field, value in [("repository_id", 42), ("repository_owner_id", 16), ("aud", "other"),
                         ("job_workflow_ref", "other"), ("iat", master.now - 600),
                         ("ref", "refs/heads/main"), ("sha", "0"*40), ("iss", "other")]:
        reject(field, lambda: post(record, **{field: value}))
    assert request(port, record, token(Ed25519PrivateKey.generate(), claims(record, master.now)))[0] == 400
    reject("conflicting digest", lambda: post(dict(record, sha256="0"*64)))
    reject("arbitrary URL", lambda: post(dict(record, url="invalid")))
    publisher.sign(master)
    calls = gh.calls.copy()
    with ThreadPoolExecutor(4) as pool:
        assert all(not x["listings"] for x in pool.map(lambda _: browser.browse(port, master.now), range(4)))
    assert master.calls["index"] == 1 and calls == gh.calls
    master.now += DAY
    browser.browse(port, master.now)
    assert master.calls["304"] == 1
    master.outage = True
    master.now += 6
    assert browser.browse(port, master.now, True) and browser.offline
    master.outage = False
    d = identity(record)
    master.review(d, True)
    tint = project("lagoon")
    deps = [dict(id=base["id"], version="^1")]
    versions = []
    for i, rgb in enumerate(([120, 195, 221], [100, 225, 180], [110, 200, 200])):
        v = f"1.{i}.0"
        edit(tint, v, "mech.tint", rgb, deps)
        reject("tag mismatch", lambda: build(tint, "v3.0.0", path))
        reject("missing dependency", lambda: build(tint, "v" + v))
        info, packed = build(tint, "v" + v, path)
        row, ack = workflow(info, packed, 2+i)
        assert ack["state"] == "pending"
        master.review(identity(row), i < 2)
        versions.append(identity(row))
    first, second, denied = versions
    snapshot = publish()
    assert len(snapshot["listings"]) == 3 and master.rows[denied]["state"] == "rejected"
    # Save the verified two-version milestone for the disconnected launcher.
    # A new clock and trust root keep it independent of later simulated nights.
    cache = out / "browse"
    cache.mkdir()
    fixture = Publisher()
    old_time = master.now
    master.now = int(time.time())
    (cache / "index.json").write_bytes(fixture.sign(master, interrupt=True))
    master.now = old_time
    public = fixture.key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
    (out / "catalogue.pub").write_text(public.hex(), encoding="ascii")
    for entry in snapshot["listings"]:
        row = entry["row"]
        (cache / (row["sha256"] + ".zip")).write_bytes(gh.assets[row["asset"]][1])
    reject("old sequence", lambda: browser.verify(publisher.history[0], master.now))
    reject("expired", lambda: browser.verify(master.snapshot, master.now + 4*DAY))
    reject("signature", lambda: browser.verify(master.snapshot.replace(b"lagoon", b"marina"), master.now))
    assert post(record)["state"] == "approved"
    reject("no consent", lambda: browser.apply([d, first], master.now))
    previous = browser.apply([d, first], master.now, True)
    assert previous == cli("snapshot") and len(previous["packages"]) == 2
    browser.pins[info["id"]] = first
    reject("pin", lambda: browser.apply([d, second], master.now, True))
    reject("failed activation", lambda: browser.apply([second], master.now, True, True))
    assert cli("snapshot") == previous
    original = gh.assets[3]
    gh.assets[3] = (original[0], b"x" * len(original[1]))
    reject("tampered ZIP", lambda: browser.apply([d, second], master.now, True, True))
    gh.assets[3] = original
    for state in [404, "redirect", "interrupted"]:
        gh.fail[3] = state
        reject(str(state), lambda: browser.apply([d, second], master.now, True, True))
    gh.fail.clear()
    for name, payload in [("../bad", b"x"), ("bomb", b"x"*500000)]:
        bad = out / ("invalid-" + str(len(checks)) + ".zip")
        with zipfile.ZipFile(bad, "x", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr(name, payload)
        reject(name, lambda: cli("inspect", bad))
    file = tint / "package/addon.json"
    old = file.read_bytes()
    file.write_bytes(canonical(dict(json.loads(old), engine="=1.0.0-rc.99")))
    reject("incompatible RC", lambda: cli("inspect", tint / "package"))
    file.write_bytes(old)
    assert previous == cli("snapshot")
    updated = browser.apply([d, second], master.now, True, True)
    assert updated != previous and updated == cli("snapshot")
    assert cli("snapshot", environment=dict(env, MERCS_ADDONS_SAFE="1"))["digest"] == "0"*64
    assert not cli("status", store, "isolated")["packages"]
    gh.fail[3] = 404
    assert second in night("first")
    assert second in night("early", 3600)
    visible = night("confirmed")
    assert visible == [first, d] and updated == cli("snapshot")
    assert previous == cli("rollback", store, "review")
    gh.fail.clear()
    assert second in night("recovered")
    for code in [429, 503, 403, "timeout", 404]:
        gh.fail = {i: code for i in (1, 2, 3)}
        assert len(night("bulk-" + str(code))) == 3
    gh.fail = {3: "changed"}
    assert second not in night("changed")
    gh.fail.clear()
    assert second not in night("review-required")
    master.rows[second]["availability"] = "visible"
    master.rows[second]["state"] = "revoked"
    last = master.snapshot
    publisher.sign(master, interrupt=True)
    assert master.snapshot == last
    assert second not in night("revoked") and second in browser.cache["revoked"]
    assert cli("snapshot") == previous
    return dict(receipt=receipt, packages=[item["row"] for item in master.rows.values()],
                before=previous, updated=updated, rollback=cli("snapshot"), nights=sweep.history,
                checks=checks, directory=master.calls, github=gh.calls, sequences=len(publisher.history))


try:
    result = rehearse()
    (out / "evidence.json").write_text(json.dumps(result, indent=2))
    print("PASS", len(checks), "negative checks", result["directory"], result["github"])
finally:
    server.shutdown()
    server.server_close()

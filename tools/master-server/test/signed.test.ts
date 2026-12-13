import { describe, expect, it } from "vitest";
import { LIMITS } from "../src/limits";
import { sign, stringToSign } from "../src/sign";
import { age, beat, call, errorCode, hbBody, list, nextTs, register, req, signedReq, sql } from "./helpers";

// A new address per server keeps the per-address rate limit out of these tests.
let n = 100;
async function fresh(ip?: string) {
  n++;
  return register({ port: 47000 + n }, ip ?? `203.0.113.${n}`);
}

describe("the signature scheme", () => {
  it("signs the documented string", async () => {
    const s = await stringToSign("PUT", "/v1/servers/abc", "1700000000000", "");
    expect(s).toBe(
      "OPENMERCS-MASTER-1\nPUT\n/v1/servers/abc\n1700000000000\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    );
  });

  it("matches a fixed test vector (PROTOCOL.md)", async () => {
    const secret = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const body = '{"players":3,"map":"luthien","state":"playing","reached":true}';
    const sig = await sign(secret, "PUT", "/v1/servers/0123456789abcdef0123456789abcdef", "1700000000000", body);
    // Computed independently with Python's hmac module.
    expect(sig).toBe("2195d66c07cacfe0198505555cc12c8cd3c844c226e57edf4dddda20c8242897");
  });
});

describe("PUT /v1/servers/{id} (heartbeat)", () => {
  it("refreshes the live fields", async () => {
    const s = await fresh();
    const res = await beat(s, hbBody({ players: 5, map: "black_hills", state: "playing", reached: true }));
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ next_heartbeat_s: 30, expires_in_s: 90 });
    const listed = (await list()).servers.find((x) => x.id === s.id);
    expect(listed).toMatchObject({ players: 5, map: "black_hills", state: "playing", last_reached_s: 0 });
    const [row] = await sql<{ last_seen: number }>("SELECT last_seen FROM servers WHERE id = ?", s.id);
    expect(Date.now() - row.last_seen).toBeLessThan(1000);
  });

  it("keeps the last reach time when a heartbeat says no client reached it", async () => {
    const s = await fresh();
    expect((await beat(s, hbBody({ reached: true }))).status).toBe(200);
    expect((await beat(s, hbBody({ reached: false }))).status).toBe(200);
    // `beat` ages the entry 6 s before each heartbeat.
    const listed = (await list()).servers.find((x) => x.id === s.id);
    expect(listed?.last_reached_s).toBe(6);
  });

  it("refuses an unsigned heartbeat", async () => {
    const s = await fresh();
    const res = await call(req("PUT", `/v1/servers/${s.id}`, { ip: s.address, body: hbBody() }));
    expect(res.status).toBe(401);
    expect(await errorCode(res)).toBe("unsigned");
  });

  it("refuses a wrong secret", async () => {
    const s = await fresh();
    const res = await beat(s, hbBody(), { secret: "11".repeat(32) });
    expect(res.status).toBe(401);
    expect(await errorCode(res)).toBe("bad_signature");
  });

  it("refuses another server's secret", async () => {
    const a = await fresh();
    const b = await fresh();
    const res = await beat(a, hbBody(), { secret: b.secret });
    expect(await errorCode(res)).toBe("bad_signature");
  });

  it("refuses a tampered body", async () => {
    const s = await fresh();
    const res = await beat(s, hbBody({ players: 1 }), { sendBody: hbBody({ players: 2 }) });
    expect(res.status).toBe(401);
    expect(await errorCode(res)).toBe("bad_signature");
  });

  it("refuses a signature made for another path or method", async () => {
    const s = await fresh();
    const other = await fresh();
    const res = await beat(s, hbBody(), { signPath: `/v1/servers/${other.id}` });
    expect(await errorCode(res)).toBe("bad_signature");

    await age(s.id, 6_000);
    const ts = String(nextTs());
    const sig = await sign(s.secret, "DELETE", `/v1/servers/${s.id}`, ts, hbBody());
    const res2 = await call(
      req("PUT", `/v1/servers/${s.id}`, {
        ip: s.address,
        body: hbBody(),
        headers: { "X-Mercs-Timestamp": ts, "X-Mercs-Signature": sig },
      }),
    );
    expect(await errorCode(res2)).toBe("bad_signature");
  });

  it("refuses malformed signatures and timestamps", async () => {
    const s = await fresh();
    for (const [ts, sig, code] of [
      ["soon", "00".repeat(32), "bad_timestamp"],
      ["-5", "00".repeat(32), "bad_timestamp"],
      [String(nextTs()), "nothex", "bad_signature"],
      [String(nextTs()), "00".repeat(31), "bad_signature"],
    ]) {
      const res = await call(
        req("PUT", `/v1/servers/${s.id}`, {
          ip: s.address,
          body: hbBody(),
          headers: { "X-Mercs-Timestamp": ts, "X-Mercs-Signature": sig },
        }),
      );
      expect(res.status, `${ts} ${sig}`).toBe(401);
      expect(await errorCode(res), `${ts} ${sig}`).toBe(code);
    }
  });

  it("refuses timestamps outside the replay window, past or future", async () => {
    const s = await fresh();
    for (const offset of [-(LIMITS.replayWindowMs + 5_000), LIMITS.replayWindowMs + 5_000]) {
      const res = await beat(s, hbBody(), { ts: Date.now() + offset });
      expect(res.status, String(offset)).toBe(401);
      expect(await errorCode(res), String(offset)).toBe("stale_timestamp");
    }
    // Just inside the window is fine.
    expect((await beat(s, hbBody(), { ts: Date.now() - LIMITS.replayWindowMs + 5_000 })).status).toBe(200);
  });

  it("refuses a replayed request, and an older timestamp than the last accepted", async () => {
    const s = await fresh();
    const request = await signedReq("PUT", `/v1/servers/${s.id}`, s.secret, hbBody(), { ip: s.address });
    const copy = request.clone();
    await age(s.id, 6_000);
    expect((await call(request)).status).toBe(200);
    await age(s.id, 6_000);
    const replay = await call(copy);
    expect(replay.status).toBe(401);
    expect(await errorCode(replay)).toBe("replayed");

    const older = await beat(s, hbBody(), { ts: Date.now() - 10_000 });
    expect(await errorCode(older)).toBe("replayed");
  });

  it("refuses a heartbeat from another address", async () => {
    const s = await fresh();
    const res = await beat(s, hbBody(), { ip: "198.51.100.77" });
    expect(res.status).toBe(409);
    expect(await errorCode(res)).toBe("address_changed");
  });

  it("refuses heartbeats closer together than the minimum gap", async () => {
    const s = await fresh();
    const res = await call(await signedReq("PUT", `/v1/servers/${s.id}`, s.secret, hbBody(), { ip: s.address }));
    expect(res.status).toBe(429);
    expect(await errorCode(res)).toBe("too_frequent");
    expect(Number(res.headers.get("Retry-After"))).toBeGreaterThanOrEqual(1);
  });

  it("refuses more players than slots, and bad shapes", async () => {
    const s = await fresh();
    const over = await beat(s, hbBody({ players: 9 }));
    expect(over.status).toBe(400);
    expect(await over.json()).toMatchObject({ error: { code: "invalid_field", field: "players" } });

    for (const [body, code] of [
      [hbBody({ reached: "yes" }), "invalid_field"],
      [hbBody({ state: "warming" }), "invalid_field"],
      [hbBody({ map: "a b" }), "invalid_field"],
      [hbBody({ players: LIMITS.slotsMax + 1 }), "invalid_field"],
      [hbBody({ name: "renamed" }), "unknown_field"],
      [JSON.stringify({ players: 1, map: "x", state: "lobby" }), "missing_field"],
      ["{", "bad_json"],
    ]) {
      const res = await beat(s, body);
      expect(res.status, body).toBe(400);
      expect(await errorCode(res), body).toBe(code);
    }
  });

  it("answers 404 for an unknown or expired server", async () => {
    const unknown = await call(
      await signedReq("PUT", `/v1/servers/${"f".repeat(32)}`, "00".repeat(32), hbBody()),
    );
    expect(unknown.status).toBe(404);

    const s = await fresh();
    await age(s.id, LIMITS.expiryMs + 1);
    const expired = await call(await signedReq("PUT", `/v1/servers/${s.id}`, s.secret, hbBody(), { ip: s.address }));
    expect(expired.status).toBe(404);
    expect(await errorCode(expired)).toBe("not_found");
  });
});

describe("DELETE /v1/servers/{id}", () => {
  it("removes a server with a signed request", async () => {
    const s = await fresh();
    const res = await call(await signedReq("DELETE", `/v1/servers/${s.id}`, s.secret, "", { ip: s.address }));
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ removed: true });
    expect((await list()).servers.find((x) => x.id === s.id)).toBeUndefined();

    const again = await call(await signedReq("DELETE", `/v1/servers/${s.id}`, s.secret, "", { ip: s.address }));
    expect(again.status).toBe(404);
  });

  it("refuses an unsigned or wrongly signed removal", async () => {
    const s = await fresh();
    const unsigned = await call(req("DELETE", `/v1/servers/${s.id}`, { ip: s.address }));
    expect(unsigned.status).toBe(401);
    const wrong = await call(
      await signedReq("DELETE", `/v1/servers/${s.id}`, s.secret, "", { ip: s.address, secret: "22".repeat(32) }),
    );
    expect(wrong.status).toBe(401);
    // A heartbeat's signature does not delete.
    const ts = String(nextTs());
    const sig = await sign(s.secret, "PUT", `/v1/servers/${s.id}`, ts, "");
    const crossed = await call(
      req("DELETE", `/v1/servers/${s.id}`, {
        ip: s.address,
        headers: { "X-Mercs-Timestamp": ts, "X-Mercs-Signature": sig },
      }),
    );
    expect(await errorCode(crossed)).toBe("bad_signature");
    expect((await list()).servers.find((x) => x.id === s.id)).toBeDefined();
  });

  it("refuses a removal from another address", async () => {
    const s = await fresh();
    const res = await call(await signedReq("DELETE", `/v1/servers/${s.id}`, s.secret, "", { ip: "198.51.100.78" }));
    expect(res.status).toBe(409);
    expect((await list()).servers.find((x) => x.id === s.id)).toBeDefined();
  });

  it("refuses a replayed removal after re-registering", async () => {
    const s = await fresh("203.0.113.41");
    const removal = await signedReq("DELETE", `/v1/servers/${s.id}`, s.secret, "", { ip: s.address });
    // The id is new on every registration, so an old removal cannot touch a new entry.
    const again = await register({ port: 47299 }, "203.0.113.41");
    expect(again.id).not.toBe(s.id);
    expect((await call(removal)).status).toBe(200);
    expect((await list()).servers.find((x) => x.id === again.id)).toBeDefined();
  });
});

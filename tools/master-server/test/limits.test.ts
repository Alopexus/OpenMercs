import { describe, expect, it } from "vitest";
import { LIMITS } from "../src/limits";
import { age, call, errorCode, regBody, register, req, sql } from "./helpers";

function post(ip: string, port: number) {
  return call(req("POST", "/v1/servers", { ip, body: regBody({ port }) }));
}

async function forgetRegistrations(): Promise<void> {
  await sql("UPDATE registrations SET at = at - ?", LIMITS.registrationWindowMs);
}

describe("the registration rate limit", () => {
  it(`allows ${LIMITS.registrationsPerWindow} registrations per address per window, then 429`, async () => {
    const ip = "203.0.113.60";
    for (let i = 0; i < LIMITS.registrationsPerWindow; i++) {
      expect((await post(ip, 47100 + i)).status, `registration ${i + 1}`).toBe(201);
    }
    const res = await post(ip, 47199);
    expect(res.status).toBe(429);
    expect(await errorCode(res)).toBe("rate_limited");
    const retry = Number(res.headers.get("Retry-After"));
    expect(retry).toBeGreaterThan(LIMITS.registrationWindowMs / 1000 - 10);
    expect(retry).toBeLessThanOrEqual(LIMITS.registrationWindowMs / 1000);

    // Another address is unaffected.
    expect((await post("203.0.113.61", 47100)).status).toBe(201);

    // Once the window has passed, the address may register again.
    await forgetRegistrations();
    expect((await post(ip, 47199)).status).toBe(201);
  });

  it("counts an IPv6 /64 as one address", async () => {
    for (let i = 0; i < LIMITS.registrationsPerWindow; i++) {
      expect((await post(`2001:db8:aaaa:1::${i + 1}`, 47100)).status).toBe(201);
    }
    const sameNet = await post("2001:db8:aaaa:1:ffff:ffff:ffff:ffff", 47100);
    expect(sameNet.status).toBe(429);
    const otherNet = await post("2001:db8:aaaa:2::1", 47100);
    expect(otherNet.status).toBe(201);
  });

  it("counts only accepted registrations", async () => {
    const ip = "203.0.113.62";
    const bad = await call(req("POST", "/v1/servers", { ip, body: regBody({ port: 0 }) }));
    expect(bad.status).toBe(400);
    const [{ n }] = await sql<{ n: number }>("SELECT COUNT(*) AS n FROM registrations WHERE address_key = ?", ip);
    expect(n).toBe(0);
  });
});

describe("the per-address cap", () => {
  it(`lists at most ${LIMITS.liveServersPerAddress} servers from one address`, async () => {
    const ip = "203.0.113.63";
    for (let i = 0; i < LIMITS.liveServersPerAddress; i++) {
      if (i > 0 && i % LIMITS.registrationsPerWindow === 0) await forgetRegistrations();
      expect((await post(ip, 47100 + i)).status, `server ${i + 1}`).toBe(201);
    }
    await forgetRegistrations();
    const res = await post(ip, 47150);
    expect(res.status).toBe(429);
    expect(await errorCode(res)).toBe("too_many_servers");

    // A restart on a port already listed replaces its entry, so it is allowed at the cap.
    expect((await post(ip, 47100)).status).toBe(201);
  });

  it("does not count expired entries", async () => {
    const ip = "203.0.113.64";
    const ids: string[] = [];
    for (let i = 0; i < LIMITS.liveServersPerAddress; i++) {
      if (i > 0 && i % LIMITS.registrationsPerWindow === 0) await forgetRegistrations();
      ids.push((await register({ port: 47100 + i }, ip)).id);
    }
    await forgetRegistrations();
    await age(ids[0], LIMITS.expiryMs);
    expect((await post(ip, 47150)).status).toBe(201);
  });
});

describe("the registry cap", () => {
  it(`refuses registrations once ${LIMITS.registryCap} servers are live`, async () => {
    const now = Date.now();
    // Fill the registry directly; registering 2000 servers through the API would trip the rate limit.
    await sql(
      `WITH RECURSIVE k(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < ?)
       INSERT INTO servers (id, secret, address, address_key, port, name, mode, map, slots, players, rules,
         version, fingerprint, state, region, registered_at, last_seen, last_ts, last_reached)
       SELECT printf('%032x', i), '', '192.0.2.' || (i % 250), '192.0.2.' || (i % 250), 1000 + i, 'filler', 'melee',
         'luthien', 8, 0, 'classic', '0.1.0', ?, 'lobby', NULL, ?, ?, 0, NULL FROM k`,
      LIMITS.registryCap,
      "cd".repeat(32),
      now,
      now,
    );
    const res = await post("203.0.113.65", 47100);
    expect(res.status).toBe(503);
    expect(await errorCode(res)).toBe("registry_full");
    expect(Number(res.headers.get("Retry-After"))).toBe(90);
    await sql("DELETE FROM servers WHERE name = 'filler'");
    expect((await post("203.0.113.65", 47100)).status).toBe(201);
  });
});

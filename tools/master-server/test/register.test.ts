import { describe, expect, it } from "vitest";
import { LIMITS } from "../src/limits";
import { call, errorCode, list, regBody, register, req, sql } from "./helpers";

describe("POST /v1/servers", () => {
  it("registers a server and returns an id and a secret", async () => {
    const res = await call(req("POST", "/v1/servers", { ip: "203.0.113.20", body: regBody(), cf: { continent: "EU" } }));
    expect(res.status).toBe(201);
    const body = await res.json<Record<string, unknown>>();
    expect(body.id).toMatch(/^[0-9a-f]{32}$/);
    expect(body.secret).toMatch(/^[0-9a-f]{64}$/);
    expect(body.address).toBe("203.0.113.20");
    expect(body.heartbeat_s).toBe(30);
    expect(body.expires_in_s).toBe(90);

    const listed = (await list()).servers.find((s) => s.id === body.id);
    expect(listed).toMatchObject({
      name: "Hanson's Roughriders",
      address: "203.0.113.20",
      port: 47100,
      endpoint: "203.0.113.20:47100",
      mode: "melee",
      map: "luthien",
      slots: 8,
      players: 0,
      rules: "classic",
      version: "0.1.0",
      state: "lobby",
      region: "EU",
      last_reached_s: null,
      unreached: false,
    });
    // The secret never appears in the list.
    expect(JSON.stringify(listed)).not.toContain(body.secret as string);
  });

  it("takes the address from CF-Connecting-IP and ignores forwarding headers", async () => {
    const res = await call(
      req("POST", "/v1/servers", {
        ip: "203.0.113.21",
        body: regBody({ port: 47101 }),
        headers: { "X-Forwarded-For": "8.8.8.8", "X-Real-IP": "8.8.4.4" },
      }),
    );
    expect(res.status).toBe(201);
    expect((await res.json<{ address: string }>()).address).toBe("203.0.113.21");
  });

  it("refuses an address claimed in the body", async () => {
    const res = await call(req("POST", "/v1/servers", { ip: "203.0.113.22", body: regBody({ address: "8.8.8.8" }) }));
    expect(res.status).toBe(400);
    expect(await res.json()).toEqual({
      error: { code: "unknown_field", message: 'unknown field "address"', field: "address" },
    });
  });

  it("stores IPv6 addresses canonically and lists them bracketed", async () => {
    const reg = await register({ port: 47102 }, "2001:DB8:0:0:1:0:0:1");
    expect(reg.address).toBe("2001:db8::1:0:0:1");
    const listed = (await list()).servers.find((s) => s.id === reg.id);
    expect(listed?.endpoint).toBe("[2001:db8::1:0:0:1]:47102");
  });

  it("accepts optional players and state", async () => {
    const reg = await register({ port: 47103, players: 2, state: "playing" }, "203.0.113.23");
    const listed = (await list()).servers.find((s) => s.id === reg.id);
    expect(listed).toMatchObject({ players: 2, state: "playing" });
  });

  it("stores no region it cannot read", async () => {
    const reg = await register({ port: 47104 }, "203.0.113.24", { continent: "XX" });
    expect((await list()).servers.find((s) => s.id === reg.id)?.region).toBeNull();
  });

  it("replaces an earlier entry for the same address and port", async () => {
    const first = await register({ port: 47105 }, "203.0.113.25");
    const second = await register({ port: 47105, name: "Restarted" }, "203.0.113.25");
    const servers = (await list()).servers;
    expect(servers.find((s) => s.id === first.id)).toBeUndefined();
    expect(servers.find((s) => s.id === second.id)?.name).toBe("Restarted");
  });

  it("refuses a request without CF-Connecting-IP", async () => {
    const res = await call(req("POST", "/v1/servers", { ip: null, body: regBody() }));
    expect(res.status).toBe(400);
    expect(await errorCode(res)).toBe("no_client_address");
  });

  it("refuses bodies that are not a JSON object", async () => {
    for (const body of ["not json", "[1,2]", "null", '"text"']) {
      const res = await call(req("POST", "/v1/servers", { ip: "203.0.113.26", body }));
      expect(res.status, body).toBe(400);
      expect(await errorCode(res), body).toBe("bad_json");
    }
  });

  it("refuses a body over the limit, declared or streamed", async () => {
    const big = JSON.stringify(regBody({ name: "x".repeat(LIMITS.bodyBytes) }));
    const res = await call(req("POST", "/v1/servers", { ip: "203.0.113.27", body: big }));
    expect(res.status).toBe(413);
    expect(await errorCode(res)).toBe("body_too_large");

    // No Content-Length: the stream is cut off at the limit.
    const stream = new ReadableStream<Uint8Array>({
      start(c) {
        c.enqueue(new TextEncoder().encode(big));
        c.close();
      },
    });
    const chunked = new Request("https://master.test/v1/servers", {
      method: "POST",
      headers: { "CF-Connecting-IP": "203.0.113.27" },
      body: stream,
    });
    const res2 = await call(chunked);
    expect(res2.status).toBe(413);
  });

  it("refuses a missing field", async () => {
    const body = regBody();
    delete body.fingerprint;
    const res = await call(req("POST", "/v1/servers", { ip: "203.0.113.28", body }));
    expect(res.status).toBe(400);
    expect(await res.json()).toMatchObject({ error: { code: "missing_field", field: "fingerprint" } });
  });

  const bad: [string, unknown][] = [
    ["name", ""],
    ["name", " leading space"],
    ["name", "trailing space "],
    ["name", "x".repeat(LIMITS.nameMaxChars + 1)],
    ["name", "tab\there"],
    ["name", "zero​width"],
    ["name", "line break"],
    ["name", "é"], // not NFC
    ["name", 7],
    ["port", 0],
    ["port", 65536],
    ["port", 47100.5],
    ["port", "47100"],
    ["mode", "Melee"],
    ["mode", "a".repeat(LIMITS.modeMaxChars + 1)],
    ["mode", "-melee"],
    ["map", "../etc"],
    ["map", "a".repeat(LIMITS.mapMaxChars + 1)],
    ["map", ""],
    ["slots", 0],
    ["slots", LIMITS.slotsMax + 1],
    ["rules", "Classic Rules"],
    ["version", "0.1 beta"],
    ["version", "v".repeat(LIMITS.versionMaxChars + 1)],
    ["fingerprint", "AB".repeat(32)],
    ["fingerprint", "ab".repeat(31)],
    ["fingerprint", "zz".repeat(32)],
    ["players", -1],
    ["players", 9], // more than the 8 slots
    ["state", "running"],
  ];
  for (const [field, value] of bad) {
    it(`refuses ${field} = ${JSON.stringify(value).slice(0, 40)}`, async () => {
      const res = await call(req("POST", "/v1/servers", { ip: "203.0.113.29", body: regBody({ [field]: value }) }));
      expect(res.status).toBe(400);
      expect(await res.json()).toMatchObject({ error: { code: "invalid_field", field } });
    });
  }

  it("accepts names at the bounds, including non-ASCII", async () => {
    const reg = await register({ port: 47106, name: "Ж".repeat(LIMITS.nameMaxChars) }, "203.0.113.30");
    expect((await list()).servers.find((s) => s.id === reg.id)?.name).toBe("Ж".repeat(LIMITS.nameMaxChars));
    const res = await call(req("POST", "/v1/servers", { ip: "203.0.113.30", body: regBody({ port: 47107, name: "A" }) }));
    expect(res.status).toBe(201);
  });

  it("accepts 48 four-byte characters, which is exactly the byte bound", async () => {
    // 48 characters cannot exceed 192 bytes of UTF-8; the byte bound guards a later
    // raise of the character bound.
    const res = await call(
      req("POST", "/v1/servers", { ip: "203.0.113.31", body: regBody({ name: "\u{1F916}".repeat(LIMITS.nameMaxChars) }) }),
    );
    expect(res.status).toBe(201);
  });

  it("stores nothing beyond the listing's fields and the secret", async () => {
    const reg = await register({ port: 47108 }, "203.0.113.32");
    const [row] = await sql("SELECT * FROM servers WHERE id = ?", reg.id);
    expect(Object.keys(row).sort()).toEqual(
      [
        "address",
        "address_key",
        "fingerprint",
        "id",
        "last_reached",
        "last_seen",
        "last_ts",
        "locked",
        "map",
        "mode",
        "name",
        "players",
        "port",
        "punch_count",
        "punch_window",
        "region",
        "registered_at",
        "rules",
        "secret",
        "slots",
        "state",
        "version",
      ].sort(),
    );
  });
});

describe("routing", () => {
  it("answers 405 with Allow for a wrong method", async () => {
    const res = await call(req("PATCH", "/v1/servers"));
    expect(res.status).toBe(405);
    expect(res.headers.get("Allow")).toBe("GET, POST");
    const res2 = await call(req("POST", `/v1/servers/${"0".repeat(32)}`));
    expect(res2.status).toBe(405);
    expect(res2.headers.get("Allow")).toBe("PUT, DELETE");
  });

  it("answers 404 for unknown routes and malformed ids", async () => {
    for (const path of ["/", "/v2/servers", "/v1/servers/nothex", `/v1/servers/${"0".repeat(32)}/other`]) {
      const res = await call(req("GET", path));
      expect(res.status, path).toBe(404);
      expect(await errorCode(res), path).toBe("not_found");
    }
  });

  it("describes itself at /v1", async () => {
    const res = await call(req("GET", "/v1"));
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ service: "openmercs-master", protocol: 1, heartbeat_s: 30, expires_in_s: 90 });
  });
});

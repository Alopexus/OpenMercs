import { describe, expect, it } from "vitest";
import { ADMIN, beat, call, connectServer, errorCode, hbBody, list, regBody, register, req, socket } from "./helpers";

function admin(method: string, body?: unknown, token = ADMIN) {
  return req(method, "/v1/admin/bans", { ip: "198.51.100.1", body, headers: { Authorization: `Bearer ${token}` } });
}

async function listed(id: string): Promise<boolean> {
  return (await list()).servers.some((s) => s.id === id);
}

describe("admin authentication", () => {
  it("does not exist without a configured token", async () => {
    const res = await call(admin("GET"), { ADMIN_TOKEN: "" });
    expect(res.status).toBe(404);
  });

  it("refuses a missing or wrong token", async () => {
    const none = await call(req("GET", "/v1/admin/bans"));
    expect(none.status).toBe(401);
    expect(none.headers.get("WWW-Authenticate")).toBe("Bearer");
    const wrong = await call(admin("GET", undefined, "not-the-token"));
    expect(wrong.status).toBe(401);
    expect(await errorCode(wrong)).toBe("unauthorised");
    const basic = await call(req("GET", "/v1/admin/bans", { headers: { Authorization: `Basic ${ADMIN}` } }));
    expect(basic.status).toBe(401);
  });

  it("refuses other methods", async () => {
    expect((await call(admin("PUT", {}))).status).toBe(405);
  });
});

describe("bans", () => {
  it("by fingerprint: delists the server, closes its socket and refuses it from any address", async () => {
    const fp = "01".repeat(32);
    const s = await register({ fingerprint: fp }, "203.0.113.80");
    const rendezvous = socket(await connectServer(s));
    await rendezvous.next();
    expect(await listed(s.id)).toBe(true);

    const res = await call(admin("POST", { kind: "fingerprint", value: fp, reason: "cheating" }));
    expect(res.status).toBe(201);
    expect(await res.json()).toEqual({ kind: "fingerprint", value: fp, delisted: 1 });
    expect(await listed(s.id)).toBe(false);
    expect(await rendezvous.next()).toEqual({ type: "removed", reason: "banned" });

    const again = await call(req("POST", "/v1/servers", { ip: "203.0.113.81", body: regBody({ fingerprint: fp }) }));
    expect(again.status).toBe(403);
    expect(await errorCode(again)).toBe("banned");
    // Its heartbeats now find nothing.
    expect((await beat(s, hbBody())).status).toBe(404);
    // Other fingerprints from the same address are fine.
    expect((await call(req("POST", "/v1/servers", { ip: "203.0.113.80", body: regBody({ fingerprint: "02".repeat(32) }) }))).status).toBe(201);
  });

  it("by IPv4 address: delists and refuses every server from it", async () => {
    const a = await register({ port: 47100 }, "203.0.113.82");
    const b = await register({ port: 47101 }, "203.0.113.82");
    const res = await call(admin("POST", { kind: "address", value: "203.0.113.82" }));
    expect(await res.json()).toEqual({ kind: "address", value: "203.0.113.82", delisted: 2 });
    expect(await listed(a.id)).toBe(false);
    expect(await listed(b.id)).toBe(false);
    const again = await call(req("POST", "/v1/servers", { ip: "203.0.113.82", body: regBody({ fingerprint: "03".repeat(32) }) }));
    expect(again.status).toBe(403);
  });

  it("by IPv6 address: covers its /64", async () => {
    const s = await register({}, "2001:db8:bbbb:1::5");
    const res = await call(admin("POST", { kind: "address", value: "2001:db8:bbbb:1::99" }));
    expect(await res.json()).toEqual({ kind: "address", value: "2001:db8:bbbb:1::/64", delisted: 1 });
    expect(await listed(s.id)).toBe(false);
    const sameNet = await call(req("POST", "/v1/servers", { ip: "2001:db8:bbbb:1:abcd::1", body: regBody() }));
    expect(sameNet.status).toBe(403);
    const otherNet = await call(req("POST", "/v1/servers", { ip: "2001:db8:bbbb:2::1", body: regBody() }));
    expect(otherNet.status).toBe(201);
  });

  it("lists bans and lifts them", async () => {
    const fp = "04".repeat(32);
    await call(admin("POST", { kind: "fingerprint", value: fp, reason: "test" }));
    const bans = await (await call(admin("GET"))).json<{ bans: { kind: string; value: string; reason: string }[] }>();
    expect(bans.bans).toContainEqual(expect.objectContaining({ kind: "fingerprint", value: fp, reason: "test" }));

    const lifted = await call(admin("DELETE", { kind: "fingerprint", value: fp }));
    expect(lifted.status).toBe(200);
    expect(await lifted.json()).toEqual({ removed: true });
    const twice = await call(admin("DELETE", { kind: "fingerprint", value: fp }));
    expect(await twice.json()).toEqual({ removed: false });
    expect((await call(req("POST", "/v1/servers", { ip: "203.0.113.83", body: regBody({ fingerprint: fp }) }))).status).toBe(201);
  });

  it("validates ban requests", async () => {
    for (const body of [
      { kind: "name", value: "x" },
      { kind: "fingerprint", value: "nothex" },
      { kind: "address", value: "example.com" },
      { kind: "address", value: "203.0.113.1", reason: "r".repeat(201) },
      { kind: "address", value: "203.0.113.1", extra: 1 },
    ]) {
      const res = await call(admin("POST", body));
      expect(res.status, JSON.stringify(body)).toBe(400);
    }
    // A reason is only for adding.
    expect((await call(admin("DELETE", { kind: "address", value: "203.0.113.1", reason: "x" }))).status).toBe(400);
  });
});

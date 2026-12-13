import { runDurableObjectAlarm, runInDurableObject } from "cloudflare:test";
import { describe, expect, it } from "vitest";
import { LIMITS } from "../src/limits";
import { age, beat, call, connectServer, hbBody, list, register, registry, signedReq, socket, sql } from "./helpers";

async function alarmAt(): Promise<number | null> {
  return runInDurableObject(registry(), (_i, state) => state.storage.getAlarm());
}

describe("expiry by alarm", () => {
  it("sets an alarm when a server registers", async () => {
    const before = Date.now();
    await register({}, "203.0.113.70");
    const at = await alarmAt();
    expect(at).not.toBeNull();
    expect(at!).toBeGreaterThanOrEqual(before + LIMITS.expiryMs - 1000);
    expect(at!).toBeLessThanOrEqual(Date.now() + LIMITS.expiryMs + 1000);
  });

  it("sweeps entries not refreshed for 90 s, keeps the rest, and re-arms for the next", async () => {
    const stale = await register({}, "203.0.113.71");
    const live = await register({}, "203.0.113.72");
    await age(stale.id, LIMITS.expiryMs + 1);
    await age(live.id, 30_000);

    expect(await runDurableObjectAlarm(registry())).toBe(true);

    const rows = await sql<{ id: string }>("SELECT id FROM servers");
    expect(rows.map((r) => r.id)).not.toContain(stale.id);
    expect(rows.map((r) => r.id)).toContain(live.id);
    const [{ m }] = await sql<{ m: number }>("SELECT MIN(last_seen) AS m FROM servers");
    expect(await alarmAt()).toBe(Math.max(m + LIMITS.expiryMs, Date.now() + 1000));
  });

  it("leaves no alarm once the registry is empty", async () => {
    await sql("DELETE FROM servers");
    await register({}, "203.0.113.73");
    await sql("UPDATE servers SET last_seen = last_seen - ?", LIMITS.expiryMs + 1);
    expect(await runDurableObjectAlarm(registry())).toBe(true);
    expect(await sql("SELECT id FROM servers")).toHaveLength(0);
    expect(await alarmAt()).toBeNull();
    expect(await runDurableObjectAlarm(registry())).toBe(false);
  });

  it("keeps a server that heartbeats", async () => {
    const s = await register({}, "203.0.113.74");
    for (let i = 0; i < 3; i++) {
      await age(s.id, 30_000);
      expect((await beat(s, hbBody())).status).toBe(200);
    }
    // 3 x 36 s have passed for it, past 90 s, but each heartbeat refreshed it.
    await runDurableObjectAlarm(registry());
    expect((await list()).servers.map((x) => x.id)).toContain(s.id);
  });

  it("refuses a heartbeat after the sweep, so the server registers again", async () => {
    const s = await register({}, "203.0.113.75");
    await age(s.id, LIMITS.expiryMs + 1);
    await runDurableObjectAlarm(registry());
    const res = await call(await signedReq("PUT", `/v1/servers/${s.id}`, s.secret, hbBody(), { ip: s.address }));
    expect(res.status).toBe(404);
  });

  it("closes an expired server's rendezvous socket", async () => {
    const s = await register({}, "203.0.113.76");
    const server = socket(await connectServer(s));
    expect(await server.next()).toEqual({ type: "ready", role: "server" });
    await age(s.id, LIMITS.expiryMs + 1);
    await runDurableObjectAlarm(registry());
    expect(await server.next()).toEqual({ type: "removed", reason: "expired" });
    expect((await server.closed).reason).toBe("expired");
  });

  it("prunes the registration log", async () => {
    await sql("DELETE FROM registrations");
    await register({}, "203.0.113.77");
    await register({}, "203.0.113.78");
    await sql("UPDATE registrations SET at = at - ? WHERE address_key = ?", LIMITS.registrationWindowMs + 1, "203.0.113.77");
    await runInDurableObject(registry(), (_i, state) => state.storage.setAlarm(Date.now()));
    await runDurableObjectAlarm(registry());
    const rows = await sql<{ address_key: string }>("SELECT address_key FROM registrations");
    expect(rows.map((r) => r.address_key)).toEqual(["203.0.113.78"]);
  });
});

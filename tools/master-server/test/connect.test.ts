import { runInDurableObject } from "cloudflare:test";
import { describe, expect, it } from "vitest";
import { LIMITS } from "../src/limits";
import {
  call,
  connectClient,
  connectServer,
  errorCode,
  register,
  registry,
  req,
  signedReq,
  socket,
  sql,
  type Registered,
  type Socket,
} from "./helpers";

let n = 100;
async function listening(): Promise<{ s: Registered; server: Socket }> {
  n++;
  const s = await register({ port: 47100, fingerprint: "ef".repeat(32) }, `203.0.113.${n}`);
  const res = await connectServer(s);
  expect(res.status).toBe(101);
  const server = socket(res);
  expect(await server.next()).toEqual({ type: "ready", role: "server" });
  return { s, server };
}

async function joining(id: string, ip: string): Promise<Socket> {
  const res = await connectClient(id, ip);
  expect(res.status).toBe(101);
  const client = socket(res);
  expect(await client.next()).toEqual({ type: "ready", role: "client" });
  return client;
}

describe("the server's rendezvous socket", () => {
  it("opens with a signed upgrade", async () => {
    const { server } = await listening();
    // The runtime answers "ping" itself, without waking the registry.
    server.ws.send("ping");
    expect(await server.next()).toEqual({ raw: "pong" });
  });

  it("needs a WebSocket upgrade", async () => {
    const s = await register({}, "203.0.113.200");
    const res = await call(await signedReq("GET", `/v1/servers/${s.id}/connect`, s.secret, "", { ip: s.address }));
    expect(res.status).toBe(426);
    expect(await errorCode(res)).toBe("upgrade_required");
    expect((await call(req("POST", `/v1/servers/${s.id}/connect`))).status).toBe(405);
  });

  it("refuses a bad signature, a replay and another address", async () => {
    const s = await register({}, "203.0.113.201");
    const bad = await connectServer(s, { secret: "33".repeat(32) });
    expect(bad.status).toBe(401);
    expect(bad.webSocket).toBeNull();

    const path = `/v1/servers/${s.id}/connect`;
    const first = await signedReq("GET", path, s.secret, "", { ip: s.address, extraHeaders: { Upgrade: "websocket" } });
    const replay = first.clone();
    expect((await call(first)).status).toBe(101);
    const again = await call(replay);
    expect(again.status).toBe(401);
    expect(await errorCode(again)).toBe("replayed");

    const moved = await connectServer(s, { ip: "198.51.100.9" });
    expect(moved.status).toBe(409);
  });

  it("replaces an older socket for the same server", async () => {
    const { s, server: old } = await listening();
    const res = await connectServer(s);
    const current = socket(res);
    expect(await current.next()).toEqual({ type: "ready", role: "server" });
    expect(await old.next()).toEqual({ type: "replaced" });
    expect((await old.closed).reason).toBe("replaced");
  });

  it("closes when the server removes itself", async () => {
    const { s, server } = await listening();
    const res = await call(await signedReq("DELETE", `/v1/servers/${s.id}`, s.secret, "", { ip: s.address }));
    expect(res.status).toBe(200);
    expect(await server.next()).toEqual({ type: "removed", reason: "removed" });
    expect((await server.closed).code).toBe(1000);
  });
});

describe("a joining client", () => {
  it("is introduced: each side learns the other's public address", async () => {
    const { s, server } = await listening();
    const client = await joining(s.id, "198.51.100.20");
    client.ws.send(JSON.stringify({ type: "punch", addr: "198.51.100.20:51234" }));

    const toServer = await server.next();
    const toClient = await client.next();
    expect(toServer).toMatchObject({ type: "punch", client: "198.51.100.20:51234" });
    expect(toClient).toMatchObject({ type: "punch", server: `${s.address}:47100`, fingerprint: "ef".repeat(32) });
    expect(toServer.token).toMatch(/^[0-9a-f]{32}$/);
    expect(toClient.token).toBe(toServer.token);
    expect(await client.closed).toEqual({ code: 1000, reason: "done" });

    // The server's socket stays open for the next player.
    const second = await joining(s.id, "198.51.100.21");
    second.ws.send(JSON.stringify({ type: "punch", addr: "198.51.100.21:40000" }));
    expect(await server.next()).toMatchObject({ type: "punch", client: "198.51.100.21:40000" });
  });

  it("works over IPv6", async () => {
    const { s, server } = await listening();
    const client = await joining(s.id, "2001:db8:cccc::7");
    client.ws.send(JSON.stringify({ type: "punch", addr: "[2001:db8:cccc:0::7]:5000" }));
    expect(await server.next()).toMatchObject({ type: "punch", client: "[2001:db8:cccc::7]:5000" });
    expect(await client.next()).toMatchObject({ type: "punch" });
  });

  it("may only claim the address it connects from", async () => {
    const { s, server } = await listening();
    const client = await joining(s.id, "198.51.100.22");
    client.ws.send(JSON.stringify({ type: "punch", addr: "192.0.2.99:51234" }));
    expect(await client.next()).toMatchObject({ type: "error", code: "address_mismatch" });
    expect((await client.closed).reason).toBe("address_mismatch");
    // Nothing reached the server: the next thing it hears is the following valid punch.
    const honest = await joining(s.id, "198.51.100.22");
    honest.ws.send(JSON.stringify({ type: "punch", addr: "198.51.100.22:1" }));
    expect(await server.next()).toMatchObject({ client: "198.51.100.22:1" });
  });

  it("refuses malformed messages", async () => {
    const { s } = await listening();
    for (const message of [
      "not json",
      JSON.stringify({ type: "hello", addr: "198.51.100.23:1" }),
      JSON.stringify({ type: "punch" }),
      JSON.stringify({ type: "punch", addr: "198.51.100.23:1", extra: true }),
      JSON.stringify({ type: "punch", addr: "198.51.100.23" }),
      JSON.stringify({ type: "punch", addr: "198.51.100.23:0" }),
      JSON.stringify({ type: "punch", addr: "198.51.100.23:65536" }),
      JSON.stringify({ type: "punch", addr: "host.example:1" }),
      JSON.stringify({ type: "punch", addr: `198.51.100.23:1${" ".repeat(LIMITS.socketMessageBytes)}` }),
      new Uint8Array([1, 2, 3]),
    ]) {
      const client = await joining(s.id, "198.51.100.23");
      client.ws.send(message);
      expect(await client.next(), String(message)).toMatchObject({ type: "error", code: "bad_message" });
      await client.closed;
    }
  });

  it("cannot join a server with no socket open, or no server at all", async () => {
    const s = await register({}, "203.0.113.202");
    const res = await connectClient(s.id, "198.51.100.24");
    expect(res.status).toBe(409);
    expect(await errorCode(res)).toBe("server_not_listening");
    const none = await connectClient("e".repeat(32), "198.51.100.24");
    expect(none.status).toBe(404);
  });

  it(`is limited to ${LIMITS.punchesPerServerPerMinute} introductions per server per minute`, async () => {
    const { s, server } = await listening();
    for (let i = 0; i < LIMITS.punchesPerServerPerMinute; i++) {
      const client = await joining(s.id, "198.51.100.25");
      client.ws.send(JSON.stringify({ type: "punch", addr: `198.51.100.25:${1000 + i}` }));
      expect(await client.next()).toMatchObject({ type: "punch" });
      await server.next();
    }
    const over = await joining(s.id, "198.51.100.25");
    over.ws.send(JSON.stringify({ type: "punch", addr: "198.51.100.25:2000" }));
    expect(await over.next()).toMatchObject({ type: "error", code: "rate_limited" });

    await sql("UPDATE servers SET punch_window = punch_window - 60000 WHERE id = ?", s.id);
    const later = await joining(s.id, "198.51.100.25");
    later.ws.send(JSON.stringify({ type: "punch", addr: "198.51.100.25:2001" }));
    expect(await later.next()).toMatchObject({ type: "punch" });
  });

  it(`holds at most ${LIMITS.clientSocketsPerServer} waiting clients, dropping idle ones`, async () => {
    const { s } = await listening();
    const waiting: Socket[] = [];
    for (let i = 0; i < LIMITS.clientSocketsPerServer; i++) waiting.push(await joining(s.id, `198.51.100.${30 + i}`));
    const full = await connectClient(s.id, "198.51.100.60");
    expect(full.status).toBe(429);
    expect(await errorCode(full)).toBe("rate_limited");

    // Let the first one sit past the idle limit; the next arrival closes it and gets its place.
    await runInDurableObject(registry(), (_i, state) => {
      const [first] = state.getWebSockets(`client:${s.id}`);
      const att = first.deserializeAttachment() as { at: number };
      first.serializeAttachment({ ...att, at: att.at - LIMITS.clientSocketIdleMs - 1 });
    });
    const res = await connectClient(s.id, "198.51.100.61");
    expect(res.status).toBe(101);
    const closedOne = await Promise.race(
      waiting.map((w) => w.next().then((m) => ({ m, w }))),
    );
    expect(closedOne.m).toMatchObject({ type: "error", code: "idle" });
  });

  it("is closed when the server is removed", async () => {
    const { s } = await listening();
    const client = await joining(s.id, "198.51.100.62");
    await call(await signedReq("DELETE", `/v1/servers/${s.id}`, s.secret, "", { ip: s.address }));
    expect(await client.next()).toEqual({ type: "removed", reason: "removed" });
  });
});

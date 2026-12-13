// Shared helpers: requests through the Worker's fetch with a controlled env,
// signing, and reaching into the registry's SQLite to age entries instead of
// waiting on the clock.

import { createExecutionContext, runInDurableObject, waitOnExecutionContext } from "cloudflare:test";
import { env } from "cloudflare:workers";
import worker from "../src/index";
import { sign } from "../src/sign";

export const BASE = "https://master.test";
export const ADMIN = "test-admin-token";
export const SERVER_IP = "203.0.113.10";
export const FINGERPRINT = "ab".repeat(32);

/** The list cache is off unless a test turns it on. */
export function testEnv(over: Partial<Env> = {}): Env {
  return { ...env, LIST_CACHE_SECONDS: "0", ADMIN_TOKEN: ADMIN, ...over };
}

export async function call(request: Request, over: Partial<Env> = {}): Promise<Response> {
  const ctx = createExecutionContext();
  const res = await worker.fetch(request as Parameters<typeof worker.fetch>[0], testEnv(over), ctx);
  await waitOnExecutionContext(ctx);
  return res;
}

export interface ReqOptions {
  ip?: string | null;
  body?: unknown;
  headers?: Record<string, string>;
  cf?: Record<string, unknown>;
}

export function req(method: string, path: string, opts: ReqOptions = {}): Request {
  const headers: Record<string, string> = { ...(opts.headers ?? {}) };
  const ip = opts.ip === undefined ? SERVER_IP : opts.ip;
  if (ip !== null) headers["CF-Connecting-IP"] = ip;
  let body: string | undefined;
  if (opts.body !== undefined) {
    body = typeof opts.body === "string" ? opts.body : JSON.stringify(opts.body);
    headers["Content-Type"] = "application/json";
  }
  return new Request(BASE + path, { method, headers, body, cf: opts.cf } as RequestInit);
}

export function regBody(over: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    name: "Hanson's Roughriders",
    port: 47100,
    mode: "melee",
    map: "luthien",
    slots: 8,
    rules: "classic",
    version: "0.1.0",
    fingerprint: FINGERPRINT,
    ...over,
  };
}

export interface Registered {
  id: string;
  secret: string;
  address: string;
}

export async function register(
  over: Record<string, unknown> = {},
  ip = SERVER_IP,
  cf?: Record<string, unknown>,
): Promise<Registered> {
  const res = await call(req("POST", "/v1/servers", { ip, body: regBody(over), cf }));
  if (res.status !== 201) throw new Error(`register failed: ${res.status} ${await res.text()}`);
  return res.json<Registered>();
}

let lastTs = 0;
/** A strictly increasing millisecond timestamp (the runtime's clock stands still between I/O). */
export function nextTs(): number {
  lastTs = Math.max(Date.now(), lastTs + 1);
  return lastTs;
}

export interface SignOptions {
  ip?: string;
  ts?: number | string;
  /** Sign this path instead of the one requested. */
  signPath?: string;
  /** Send this body instead of the one signed. */
  sendBody?: string;
  secret?: string;
  extraHeaders?: Record<string, string>;
}

export async function signedReq(
  method: string,
  path: string,
  secret: string,
  body: string,
  opts: SignOptions = {},
): Promise<Request> {
  const ts = String(opts.ts ?? nextTs());
  const sig = await sign(opts.secret ?? secret, method, opts.signPath ?? path, ts, body);
  const sent = opts.sendBody ?? body;
  return req(method, path, {
    ip: opts.ip ?? SERVER_IP,
    body: sent === "" ? undefined : sent,
    headers: { "X-Mercs-Timestamp": ts, "X-Mercs-Signature": sig, ...(opts.extraHeaders ?? {}) },
  });
}

export function hbBody(over: Record<string, unknown> = {}): string {
  return JSON.stringify({ players: 3, map: "luthien", state: "playing", reached: false, ...over });
}

/** Sends a heartbeat, first moving the entry's clock back past the minimum gap. */
export async function beat(server: Registered, body = hbBody(), opts: SignOptions = {}): Promise<Response> {
  await age(server.id, 6_000);
  return call(await signedReq("PUT", `/v1/servers/${server.id}`, server.secret, body, { ip: server.address, ...opts }));
}

export function registry() {
  return env.REGISTRY.getByName("registry");
}

export async function sql<T = Record<string, SqlStorageValue>>(query: string, ...bindings: unknown[]): Promise<T[]> {
  return runInDurableObject(registry(), (_instance, state) =>
    state.storage.sql.exec(query, ...bindings).toArray() as T[],
  );
}

/** Moves an entry's times `ms` into the past, as if that much time had gone by for it. */
export async function age(id: string, ms: number): Promise<void> {
  await sql(
    `UPDATE servers SET registered_at = registered_at - ?, last_seen = last_seen - ?,
       last_reached = CASE WHEN last_reached IS NULL THEN NULL ELSE last_reached - ? END
     WHERE id = ?`,
    ms,
    ms,
    ms,
    id,
  );
}

/** Moves the listing and reach times into the past but not the last heartbeat: a server kept alive that long. */
export async function ageListing(id: string, ms: number): Promise<void> {
  await sql(
    `UPDATE servers SET registered_at = registered_at - ?,
       last_reached = CASE WHEN last_reached IS NULL THEN NULL ELSE last_reached - ? END
     WHERE id = ?`,
    ms,
    ms,
    id,
  );
}

export interface ListBody {
  generated_at: number;
  servers: Array<Record<string, unknown> & { id: string; name: string; players: number; unreached: boolean }>;
}

export async function list(query = "", over: Partial<Env> = {}): Promise<ListBody> {
  const res = await call(req("GET", `/v1/servers${query}`, { ip: "198.51.100.200" }), over);
  if (res.status !== 200) throw new Error(`list failed: ${res.status} ${await res.text()}`);
  return res.json<ListBody>();
}

export async function errorCode(res: Response): Promise<string> {
  const body = await res.json<{ error?: { code?: string } }>();
  return body.error?.code ?? `(no error code, status ${res.status})`;
}

// ---- sockets ----

export interface Socket {
  ws: WebSocket;
  next(): Promise<Record<string, unknown>>;
  closed: Promise<{ code: number; reason: string }>;
}

export function socket(res: Response): Socket {
  const ws = res.webSocket;
  if (!ws) throw new Error(`no WebSocket in the response (status ${res.status})`);
  ws.accept();
  const queue: Record<string, unknown>[] = [];
  const waiters: ((m: Record<string, unknown>) => void)[] = [];
  ws.addEventListener("message", (e) => {
    let m: Record<string, unknown>;
    try {
      m = JSON.parse(e.data as string) as Record<string, unknown>;
    } catch {
      m = { raw: e.data };
    }
    const w = waiters.shift();
    if (w) w(m);
    else queue.push(m);
  });
  const closed = new Promise<{ code: number; reason: string }>((resolve) =>
    ws.addEventListener("close", (e) => resolve({ code: e.code, reason: e.reason })),
  );
  return {
    ws,
    closed,
    next() {
      const m = queue.shift();
      if (m) return Promise.resolve(m);
      return new Promise((resolve, reject) => {
        const t = setTimeout(() => reject(new Error("no message within 2 s")), 2000);
        waiters.push((msg) => {
          clearTimeout(t);
          resolve(msg);
        });
      });
    },
  };
}

export async function connectServer(server: Registered, opts: SignOptions = {}): Promise<Response> {
  const path = `/v1/servers/${server.id}/connect`;
  return call(
    await signedReq("GET", path, server.secret, "", {
      ip: server.address,
      ...opts,
      extraHeaders: { Upgrade: "websocket", ...(opts.extraHeaders ?? {}) },
    }),
  );
}

export async function connectClient(id: string, ip: string): Promise<Response> {
  return call(req("GET", `/v1/servers/${id}/connect`, { ip, headers: { Upgrade: "websocket" } }));
}

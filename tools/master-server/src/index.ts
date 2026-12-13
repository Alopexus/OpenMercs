// The OpenMercs master server's Worker: routing, validation, the list cache
// and the admin ban routes. State lives in the Registry Durable Object.
// PROTOCOL.md is the contract the game implements.

import { errorResponse, fail, json, readBoundedText, type ApiError, type Outcome } from "./http";
import { addressKey, formatIp, parseIp } from "./ip";
import { LIMITS, PROTOCOL_VERSION, REGIONS } from "./limits";
import { INTERNAL, type Registry, type SignedRequest, type Snapshot } from "./registry";
import { SIGNATURE_HEADER, TIMESTAMP_HEADER } from "./sign";
import {
  ID_RE,
  parseBan,
  parseFilters,
  parseHeartbeat,
  parseJsonObject,
  parseRegistration,
  type ListFilters,
} from "./validate";

import { sendReportZip, takeReport } from "./reports";

export { Registry } from "./registry";

/** The generated Env; ADMIN_TOKEN may still be unset at run time, which turns the admin routes off. */
export type MasterEnv = Env;


/** One registry for the whole list (see registry.ts for why one is enough). */
function registry(env: MasterEnv): DurableObjectStub<Registry> {
  return env.REGISTRY.getByName("registry");
}

function methodNotAllowed(allow: string[]): Response {
  const res = errorResponse({ status: 405, code: "method_not_allowed", message: `use ${allow.join(" or ")}` });
  res.headers.set("Allow", allow.join(", "));
  return res;
}

function notFound(): Response {
  return errorResponse({ status: 404, code: "not_found", message: "no such route or server" });
}

function respond<T>(outcome: Outcome<T>, status = 200): Response {
  return outcome.ok ? json(outcome.value, status) : errorResponse(outcome.error);
}

/** The caller's address, from Cloudflare's own header; never one the caller claims in a body. */
function callerAddress(request: Request): Outcome<{ address: string; key: string }> {
  const header = request.headers.get("CF-Connecting-IP");
  const ip = header === null ? null : parseIp(header.trim());
  if (!ip) return fail(400, "no_client_address", "the request carries no usable CF-Connecting-IP");
  return { ok: true, value: { address: formatIp(ip), key: addressKey(ip) } };
}

function region(request: Request): string | null {
  const continent = (request.cf as { continent?: unknown } | undefined)?.continent;
  return typeof continent === "string" && (REGIONS as readonly string[]).includes(continent) ? continent : null;
}

async function readJson(request: Request): Promise<Outcome<{ text: string; obj: Record<string, unknown> }>> {
  const text = await readBoundedText(request, LIMITS.bodyBytes);
  if (!text.ok) return text;
  const obj = parseJsonObject(text.value);
  if (!obj.ok) return obj;
  return { ok: true, value: { text: text.value, obj: obj.value } };
}

function signed(request: Request, path: string, body: string, address: string): SignedRequest {
  return {
    method: request.method,
    path,
    timestamp: request.headers.get(TIMESTAMP_HEADER),
    signature: request.headers.get(SIGNATURE_HEADER),
    body,
    address,
  };
}

// ---- the routes ----

async function register(request: Request, env: MasterEnv): Promise<Response> {
  const from = callerAddress(request);
  if (!from.ok) return errorResponse(from.error);
  const body = await readJson(request);
  if (!body.ok) return errorResponse(body.error);
  const reg = parseRegistration(body.value.obj);
  if (!reg.ok) return errorResponse(reg.error);
  const result = await registry(env).register(reg.value, from.value.address, from.value.key, region(request));
  if (!result.ok) return errorResponse(result.error);
  return json(
    {
      id: result.value.id,
      secret: result.value.secret,
      address: from.value.address,
      heartbeat_s: LIMITS.heartbeatIntervalMs / 1000,
      expires_in_s: LIMITS.expiryMs / 1000,
    },
    201,
  );
}

async function heartbeat(request: Request, env: MasterEnv, id: string, path: string): Promise<Response> {
  const from = callerAddress(request);
  if (!from.ok) return errorResponse(from.error);
  const body = await readJson(request);
  if (!body.ok) return errorResponse(body.error);
  const hb = parseHeartbeat(body.value.obj);
  if (!hb.ok) return errorResponse(hb.error);
  return respond(await registry(env).heartbeat(id, signed(request, path, body.value.text, from.value.address), hb.value));
}

async function remove(request: Request, env: MasterEnv, id: string, path: string): Promise<Response> {
  const from = callerAddress(request);
  if (!from.ok) return errorResponse(from.error);
  const text = await readBoundedText(request, LIMITS.bodyBytes);
  if (!text.ok) return errorResponse(text.error);
  return respond(await registry(env).remove(id, signed(request, path, text.value, from.value.address)));
}

function cacheSeconds(env: MasterEnv): number {
  const n = Number(env.LIST_CACHE_SECONDS);
  return Number.isFinite(n) && n > 0 ? Math.min(Math.floor(n), 60) : 0;
}

/**
 * The whole list, from this colo's cache when it is fresher than
 * LIST_CACHE_SECONDS, else from the registry (then cached). Filters are
 * applied afterwards, so one cache entry serves every query.
 */
async function snapshot(request: Request, env: MasterEnv, ctx: ExecutionContext): Promise<Snapshot> {
  const ttl = cacheSeconds(env);
  const key = new Request(new URL("/__cache/v1/servers", request.url).toString(), { method: "GET" });
  if (ttl > 0) {
    const hit = await caches.default.match(key);
    if (hit) return hit.json<Snapshot>();
  }
  const snap = await registry(env).list();
  if (ttl > 0) {
    const stored = new Response(JSON.stringify(snap), {
      headers: { "Content-Type": "application/json", "Cache-Control": `public, max-age=${ttl}` },
    });
    ctx.waitUntil(caches.default.put(key, stored));
  }
  return snap;
}

function matches(s: Snapshot["servers"][number], f: ListFilters): boolean {
  return (
    (f.mode === undefined || s.mode === f.mode) &&
    (f.map === undefined || s.map.toLowerCase() === f.map.toLowerCase()) &&
    (f.rules === undefined || s.rules === f.rules) &&
    (f.version === undefined || s.version === f.version) &&
    (f.region === undefined || s.region === f.region) &&
    (!f.notFull || s.players < s.slots)
  );
}

async function list(request: Request, env: MasterEnv, ctx: ExecutionContext): Promise<Response> {
  const filters = parseFilters(new URL(request.url).searchParams);
  if (!filters.ok) return errorResponse(filters.error);
  const snap = await snapshot(request, env, ctx);
  const servers = snap.servers.filter((s) => matches(s, filters.value));
  return json(
    { generated_at: snap.generated_at, servers },
    200,
    {
      "Cache-Control": `public, max-age=${cacheSeconds(env)}`,
      "Access-Control-Allow-Origin": "*",
    },
  );
}

async function connect(request: Request, env: MasterEnv, id: string): Promise<Response> {
  if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
    return errorResponse({ status: 426, code: "upgrade_required", message: "this endpoint is a WebSocket" });
  }
  const from = callerAddress(request);
  if (!from.ok) return errorResponse(from.error);
  const headers = new Headers(request.headers);
  for (const name of Object.values(INTERNAL)) headers.delete(name);
  // A signed upgrade is the server opening its socket; anything else is a joining client.
  headers.set(INTERNAL.role, request.headers.has(SIGNATURE_HEADER) ? "server" : "client");
  headers.set(INTERNAL.id, id);
  headers.set(INTERNAL.address, from.value.address);
  return registry(env).fetch(new Request(request.url, { method: "GET", headers }));
}

// ---- admin: the ban list ----

async function adminAuthorised(request: Request, env: MasterEnv): Promise<boolean> {
  const token = env.ADMIN_TOKEN;
  const header = request.headers.get("Authorization") ?? "";
  if (!token || !header.startsWith("Bearer ")) return false;
  const enc = new TextEncoder();
  const [a, b] = await Promise.all([
    crypto.subtle.digest("SHA-256", enc.encode(header.slice(7))),
    crypto.subtle.digest("SHA-256", enc.encode(token)),
  ]);
  return crypto.subtle.timingSafeEqual(a, b);
}

function banValue(kind: "fingerprint" | "address", value: string): Outcome<string> {
  if (kind === "fingerprint") return { ok: true, value };
  const ip = parseIp(value);
  if (!ip) return fail(400, "invalid_field", "an address ban takes an IPv4 or IPv6 address", { field: "value" });
  return { ok: true, value: addressKey(ip) };
}

async function bans(request: Request, env: MasterEnv): Promise<Response> {
  // Without a configured token the admin routes do not exist.
  if (!env.ADMIN_TOKEN) return notFound();
  if (!(await adminAuthorised(request, env))) {
    const res = errorResponse({ status: 401, code: "unauthorised", message: "a valid admin bearer token is required" });
    res.headers.set("WWW-Authenticate", "Bearer");
    return res;
  }
  if (request.method === "GET") return json({ bans: await registry(env).listBans() });
  if (request.method !== "POST" && request.method !== "DELETE") return methodNotAllowed(["GET", "POST", "DELETE"]);
  const body = await readJson(request);
  if (!body.ok) return errorResponse(body.error);
  const ban = parseBan(body.value.obj, request.method === "POST");
  if (!ban.ok) return errorResponse(ban.error);
  const value = banValue(ban.value.kind, ban.value.value);
  if (!value.ok) return errorResponse(value.error);
  if (request.method === "POST") {
    const added = await registry(env).addBan({ ...ban.value, value: value.value });
    if (!added.ok) return errorResponse(added.error);
    return json({ kind: ban.value.kind, value: value.value, delisted: added.value.delisted }, 201);
  }
  return json(await registry(env).removeBan(ban.value.kind, value.value));
}

// ---- the bug-report relay ----

async function reports(request: Request, env: MasterEnv): Promise<Response> {
  if (request.method !== "POST") return methodNotAllowed(["POST"]);
  return takeReport(request, env, (key) => registry(env).reserveReport(key), fetch);
}

async function adminReport(request: Request, env: MasterEnv, id: string): Promise<Response> {
  if (!env.ADMIN_TOKEN) return notFound();
  if (!(await adminAuthorised(request, env))) {
    const res = errorResponse({ status: 401, code: "unauthorised", message: "a valid admin bearer token is required" });
    res.headers.set("WWW-Authenticate", "Bearer");
    return res;
  }
  if (request.method !== "GET") return methodNotAllowed(["GET"]);
  return sendReportZip(env, id);
}

// ---- the entry point ----

async function route(request: Request, env: MasterEnv, ctx: ExecutionContext): Promise<Response> {
  const url = new URL(request.url);
  const path = url.pathname;

  if (path === "/v1" || path === "/v1/") {
    if (request.method !== "GET") return methodNotAllowed(["GET"]);
    return json({
      service: "openmercs-master",
      protocol: PROTOCOL_VERSION,
      heartbeat_s: LIMITS.heartbeatIntervalMs / 1000,
      expires_in_s: LIMITS.expiryMs / 1000,
    });
  }

  if (path === "/v1/servers") {
    if (request.method === "POST") return register(request, env);
    if (request.method === "GET") return list(request, env, ctx);
    return methodNotAllowed(["GET", "POST"]);
  }

  const m = /^\/v1\/servers\/([^/]+)(\/connect)?$/.exec(path);
  if (m) {
    const id = m[1];
    if (!ID_RE.test(id)) return notFound();
    if (m[2]) {
      if (request.method !== "GET") return methodNotAllowed(["GET"]);
      return connect(request, env, id);
    }
    if (request.method === "PUT") return heartbeat(request, env, id, path);
    if (request.method === "DELETE") return remove(request, env, id, path);
    return methodNotAllowed(["PUT", "DELETE"]);
  }

  if (path === "/v1/admin/bans") return bans(request, env);

  if (path === "/v1/reports") return reports(request, env);
  const report = /^\/v1\/admin\/reports\/([^/]+)$/.exec(path);
  if (report) return adminReport(request, env, report[1]);

  return notFound();
}

export default {
  async fetch(request, env, ctx): Promise<Response> {
    try {
      return await route(request, env, ctx);
    } catch (err) {
      console.error(JSON.stringify({ level: "error", message: "unhandled", error: String(err) }));
      const internal: ApiError = { status: 500, code: "internal", message: "internal error" };
      return errorResponse(internal);
    }
  },
} satisfies ExportedHandler<MasterEnv>;

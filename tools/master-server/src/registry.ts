// The registry: one Durable Object (SQLite storage) holding every listed
// server, the registration log the rate limit counts, the ban list, and the
// rendezvous sockets hole punching goes through.
//
// The expected scale is tens to hundreds of servers, which one object
// carries easily; the list is read through the Worker's cache, so browsing
// never queues here.

import { DurableObject } from "cloudflare:workers";
import { errorResponse, fail, type Outcome } from "./http";
import { formatEndpoint, parseEndpoint, parseIp, sameIp } from "./ip";
import { LIMITS } from "./limits";
import { randomHex, verify } from "./sign";
import type { BanRequest, Heartbeat, Registration } from "./validate";

type ServerRow = {
  id: string;
  secret: string;
  address: string;
  address_key: string;
  port: number;
  name: string;
  mode: string;
  map: string;
  slots: number;
  players: number;
  rules: string;
  version: string;
  fingerprint: string;
  state: string;
  region: string | null;
  registered_at: number;
  last_seen: number;
  last_ts: number;
  last_reached: number | null;
  punch_window: number;
  punch_count: number;
  locked: number;
};

/** One server as the list shows it. */
export interface ListedServer {
  id: string;
  name: string;
  address: string;
  port: number;
  endpoint: string;
  mode: string;
  map: string;
  slots: number;
  players: number;
  rules: string;
  version: string;
  fingerprint: string;
  state: string;
  region: string | null;
  /** The server asks for a password at the join. */
  locked: boolean;
  /** Seconds since the server registered. */
  listed_s: number;
  /** Seconds since a heartbeat last said a client reached the server; null if never. */
  last_reached_s: number | null;
  /** Listed for a while and no client has reached it in that while. */
  unreached: boolean;
}

export interface Snapshot {
  generated_at: number;
  servers: ListedServer[];
}

/** What the Worker hands over from a signed request. */
export interface SignedRequest {
  method: string;
  path: string;
  timestamp: string | null;
  signature: string | null;
  body: string;
  /** The caller's canonical address, from CF-Connecting-IP. */
  address: string;
}

export type Ban = {
  kind: string;
  value: string;
  reason: string;
  created_at: number;
};

type Attachment = { role: "server"; id: string } | { role: "client"; id: string; address: string; at: number };

/** Headers the Worker sets on the rendezvous request it forwards here. */
export const INTERNAL = {
  role: "X-Master-Role",
  id: "X-Master-Id",
  address: "X-Master-Address",
} as const;

export class Registry extends DurableObject<Env> {
  private readonly sql: SqlStorage;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    ctx.blockConcurrencyWhile(async () => {
      this.migrate();
    });
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  private migrate(): void {
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS servers (
        id TEXT PRIMARY KEY,
        secret TEXT NOT NULL,
        address TEXT NOT NULL,
        address_key TEXT NOT NULL,
        port INTEGER NOT NULL,
        name TEXT NOT NULL,
        mode TEXT NOT NULL,
        map TEXT NOT NULL,
        slots INTEGER NOT NULL,
        players INTEGER NOT NULL,
        rules TEXT NOT NULL,
        version TEXT NOT NULL,
        fingerprint TEXT NOT NULL,
        state TEXT NOT NULL,
        region TEXT,
        registered_at INTEGER NOT NULL,
        last_seen INTEGER NOT NULL,
        last_ts INTEGER NOT NULL,
        last_reached INTEGER,
        punch_window INTEGER NOT NULL DEFAULT 0,
        punch_count INTEGER NOT NULL DEFAULT 0
      );
      CREATE INDEX IF NOT EXISTS servers_by_key ON servers(address_key);
      CREATE INDEX IF NOT EXISTS servers_by_seen ON servers(last_seen);
      CREATE TABLE IF NOT EXISTS registrations (
        address_key TEXT NOT NULL,
        at INTEGER NOT NULL
      );
      CREATE INDEX IF NOT EXISTS registrations_by_key ON registrations(address_key, at);
      CREATE TABLE IF NOT EXISTS report_log (
        address_key TEXT NOT NULL,
        at INTEGER NOT NULL
      );
      CREATE INDEX IF NOT EXISTS report_log_by_key ON report_log(address_key, at);
      CREATE TABLE IF NOT EXISTS bans (
        kind TEXT NOT NULL,
        value TEXT NOT NULL,
        reason TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (kind, value)
      );
    `);
    // The lock column came after the first tables: a registry made before it gains it here.
    const columns = this.sql.exec<{ name: string }>("SELECT name FROM pragma_table_info('servers')").toArray();
    if (!columns.some((c) => c.name === "locked")) {
      this.sql.exec("ALTER TABLE servers ADD COLUMN locked INTEGER NOT NULL DEFAULT 0");
    }
  }

  // ---- registration and the signed calls ----

  async register(
    reg: Registration,
    address: string,
    addressKey: string,
    region: string | null,
  ): Promise<Outcome<{ id: string; secret: string }>> {
    const now = Date.now();
    if (this.isBanned(reg.fingerprint, addressKey)) {
      return fail(403, "banned", "this server may not be listed");
    }

    this.sql.exec("DELETE FROM registrations WHERE at <= ?", now - LIMITS.registrationWindowMs);
    const recent = this.sql
      .exec<{ n: number; oldest: number | null }>(
        "SELECT COUNT(*) AS n, MIN(at) AS oldest FROM registrations WHERE address_key = ?",
        addressKey,
      )
      .one();
    if (recent.n >= LIMITS.registrationsPerWindow) {
      const wait = ((recent.oldest ?? now) + LIMITS.registrationWindowMs - now) / 1000;
      return fail(429, "rate_limited", "too many registrations from this address; try again later", {
        retryAfter: wait,
      });
    }

    // A server registering again on the same address and port (a restart)
    // replaces its old entry, so it neither duplicates nor counts against
    // the caps below.
    const live = now - LIMITS.expiryMs;
    const fromHere = this.sql
      .exec<{ n: number }>(
        "SELECT COUNT(*) AS n FROM servers WHERE address_key = ? AND last_seen > ? AND NOT (address = ? AND port = ?)",
        addressKey,
        live,
        address,
        reg.port,
      )
      .one().n;
    if (fromHere >= LIMITS.liveServersPerAddress) {
      return fail(429, "too_many_servers", `at most ${LIMITS.liveServersPerAddress} servers may be listed from one address`, {
        retryAfter: LIMITS.expiryMs / 1000,
      });
    }
    const total = this.sql
      .exec<{ n: number }>(
        "SELECT COUNT(*) AS n FROM servers WHERE last_seen > ? AND NOT (address = ? AND port = ?)",
        live,
        address,
        reg.port,
      )
      .one().n;
    if (total >= LIMITS.registryCap) {
      return fail(503, "registry_full", "the master server is full; try again later", {
        retryAfter: LIMITS.expiryMs / 1000,
      });
    }

    for (const old of this.sql
      .exec<{ id: string }>("SELECT id FROM servers WHERE address = ? AND port = ?", address, reg.port)
      .toArray()) {
      this.removeServer(old.id, "replaced");
    }

    const id = randomHex(16);
    const secret = randomHex(32);
    this.sql.exec("INSERT INTO registrations (address_key, at) VALUES (?, ?)", addressKey, now);
    this.sql.exec(
      `INSERT INTO servers (id, secret, address, address_key, port, name, mode, map, slots, players,
         rules, version, fingerprint, state, region, registered_at, last_seen, last_ts, last_reached, locked)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, NULL, ?)`,
      id,
      secret,
      address,
      addressKey,
      reg.port,
      reg.name,
      reg.mode,
      reg.map,
      reg.slots,
      reg.players,
      reg.rules,
      reg.version,
      reg.fingerprint,
      reg.state,
      region,
      now,
      now,
      reg.locked ? 1 : 0,
    );
    if ((await this.ctx.storage.getAlarm()) === null) {
      await this.ctx.storage.setAlarm(now + LIMITS.expiryMs);
    }
    return { ok: true, value: { id, secret } };
  }

  async heartbeat(
    id: string,
    req: SignedRequest,
    hb: Heartbeat,
  ): Promise<Outcome<{ next_heartbeat_s: number; expires_in_s: number }>> {
    return this.authenticate(id, req, (row, now) => {
      if (now - row.last_seen < LIMITS.heartbeatMinGapMs) {
        return fail(429, "too_frequent", `heartbeats must be at least ${LIMITS.heartbeatMinGapMs / 1000} s apart`, {
          retryAfter: (row.last_seen + LIMITS.heartbeatMinGapMs - now) / 1000,
        });
      }
      if (hb.players > row.slots) {
        return fail(400, "invalid_field", `"players" may not exceed the ${row.slots} slots`, { field: "players" });
      }
      this.sql.exec(
        "UPDATE servers SET players = ?, map = ?, state = ?, last_seen = ?, last_reached = ? WHERE id = ?",
        hb.players,
        hb.map,
        hb.state,
        now,
        hb.reached ? now : row.last_reached,
        id,
      );
      return {
        ok: true,
        value: { next_heartbeat_s: LIMITS.heartbeatIntervalMs / 1000, expires_in_s: LIMITS.expiryMs / 1000 },
      };
    });
  }

  async remove(id: string, req: SignedRequest): Promise<Outcome<{ removed: true }>> {
    return this.authenticate(id, req, () => {
      this.removeServer(id, "removed");
      return { ok: true, value: { removed: true } };
    });
  }

  /**
   * Checks a signed request against a live entry, then runs `commit` with no
   * await in between, so two requests with the same timestamp cannot both
   * pass the replay check.
   */
  private async authenticate<T>(
    id: string,
    req: SignedRequest,
    commit: (row: ServerRow, now: number) => Outcome<T>,
  ): Promise<Outcome<T>> {
    if (req.timestamp === null || req.signature === null) {
      return fail(401, "unsigned", "this request must carry X-Mercs-Timestamp and X-Mercs-Signature");
    }
    if (!/^[0-9]{1,16}$/.test(req.timestamp)) {
      return fail(401, "bad_timestamp", "X-Mercs-Timestamp must be milliseconds since 1970 in decimal");
    }
    const ts = Number(req.timestamp);
    if (Math.abs(Date.now() - ts) > LIMITS.replayWindowMs) {
      return fail(401, "stale_timestamp", `the timestamp must be within ${LIMITS.replayWindowMs / 1000} s of the master's clock`);
    }
    const row = this.liveRow(id, Date.now());
    if (!row) return fail(404, "not_found", "no such server (expired or removed)");
    const good = await verify(row.secret, req.signature, req.method, req.path, req.timestamp, req.body);
    if (!good) return fail(401, "bad_signature", "the signature does not match");

    // From here to the end: synchronous.
    const now = Date.now();
    const fresh = this.liveRow(id, now);
    if (!fresh) return fail(404, "not_found", "no such server (expired or removed)");
    if (ts <= fresh.last_ts) return fail(401, "replayed", "the timestamp must be later than the last one accepted");
    this.sql.exec("UPDATE servers SET last_ts = ? WHERE id = ?", ts, id);
    fresh.last_ts = ts;
    if (req.address !== fresh.address) {
      return fail(409, "address_changed", "this server registered from another address; register again");
    }
    return commit(fresh, now);
  }

  private liveRow(id: string, now: number): ServerRow | null {
    const rows = this.sql
      .exec<ServerRow>("SELECT * FROM servers WHERE id = ? AND last_seen > ?", id, now - LIMITS.expiryMs)
      .toArray();
    return rows[0] ?? null;
  }

  private removeServer(id: string, why: string): void {
    this.sql.exec("DELETE FROM servers WHERE id = ?", id);
    for (const tag of [`server:${id}`, `client:${id}`]) {
      for (const ws of this.ctx.getWebSockets(tag)) {
        try {
          ws.send(JSON.stringify({ type: "removed", reason: why }));
          ws.close(1000, why);
        } catch {
          // Already closing.
        }
      }
    }
  }

  // ---- the list ----

  async list(): Promise<Snapshot> {
    const now = Date.now();
    const rows = this.sql
      .exec<ServerRow>("SELECT * FROM servers WHERE last_seen > ? ORDER BY registered_at, id", now - LIMITS.expiryMs)
      .toArray();
    const servers = rows.map((r): ListedServer => {
      const ip = parseIp(r.address);
      const listedMs = now - r.registered_at;
      const reachedMs = r.last_reached === null ? null : now - r.last_reached;
      return {
        id: r.id,
        name: r.name,
        address: r.address,
        port: r.port,
        endpoint: ip ? formatEndpoint(ip, r.port) : `${r.address}:${r.port}`,
        mode: r.mode,
        map: r.map,
        slots: r.slots,
        players: r.players,
        rules: r.rules,
        version: r.version,
        fingerprint: r.fingerprint,
        state: r.state,
        region: r.region,
        locked: r.locked !== 0,
        listed_s: Math.floor(listedMs / 1000),
        last_reached_s: reachedMs === null ? null : Math.floor(reachedMs / 1000),
        unreached:
          listedMs >= LIMITS.unreachedAfterMs && (reachedMs === null || reachedMs >= LIMITS.unreachedAfterMs),
      };
    });
    return { generated_at: now, servers };
  }

  // ---- expiry ----

  async alarm(): Promise<void> {
    const now = Date.now();
    const expired = this.sql
      .exec<{ id: string }>("SELECT id FROM servers WHERE last_seen <= ?", now - LIMITS.expiryMs)
      .toArray();
    for (const { id } of expired) this.removeServer(id, "expired");
    this.sql.exec("DELETE FROM registrations WHERE at <= ?", now - LIMITS.registrationWindowMs);
    const next = this.sql.exec<{ m: number | null }>("SELECT MIN(last_seen) AS m FROM servers").one().m;
    if (next !== null) {
      await this.ctx.storage.setAlarm(Math.max(next + LIMITS.expiryMs, now + 1000));
    }
  }

  // ---- the report relay's rate limit ----

  /**
   * Counts one report against the caller's address key (and the day's
   * ceiling for all callers), or refuses it with the time to wait. The
   * registry holds the count because it is the one object every request
   * reaches; the report itself never passes through it.
   */
  async reserveReport(addressKey: string): Promise<Outcome<{ used: number }>> {
    const now = Date.now();
    this.sql.exec("DELETE FROM report_log WHERE at <= ?", now - 24 * 60 * 60_000);
    const day = this.sql.exec<{ n: number }>("SELECT COUNT(*) AS n FROM report_log").one().n;
    if (day >= LIMITS.reportsPerDay) {
      return fail(503, "reports_full", "the relay has taken its reports for today; try tomorrow", {
        retryAfter: 3600,
      });
    }
    const recent = this.sql
      .exec<{ n: number; oldest: number | null }>(
        "SELECT COUNT(*) AS n, MIN(at) AS oldest FROM report_log WHERE address_key = ? AND at > ?",
        addressKey,
        now - LIMITS.reportWindowMs,
      )
      .one();
    if (recent.n >= LIMITS.reportsPerWindow) {
      const wait = ((recent.oldest ?? now) + LIMITS.reportWindowMs - now) / 1000;
      return fail(429, "rate_limited", "too many reports from this address; try again later", { retryAfter: wait });
    }
    this.sql.exec("INSERT INTO report_log (address_key, at) VALUES (?, ?)", addressKey, now);
    return { ok: true, value: { used: recent.n + 1 } };
  }

  // ---- bans ----

  private isBanned(fingerprint: string, addressKey: string): boolean {
    return (
      this.sql
        .exec<{ n: number }>(
          "SELECT COUNT(*) AS n FROM bans WHERE (kind = 'fingerprint' AND value = ?) OR (kind = 'address' AND value = ?)",
          fingerprint,
          addressKey,
        )
        .one().n > 0
    );
  }

  /** `ban.value` is a fingerprint, or an address key (see ip.ts `addressKey`). */
  async addBan(ban: BanRequest): Promise<Outcome<{ delisted: number }>> {
    const exists =
      this.sql
        .exec<{ n: number }>("SELECT COUNT(*) AS n FROM bans WHERE kind = ? AND value = ?", ban.kind, ban.value)
        .one().n > 0;
    if (!exists) {
      const count = this.sql.exec<{ n: number }>("SELECT COUNT(*) AS n FROM bans").one().n;
      if (count >= LIMITS.bansMax) return fail(409, "ban_list_full", `the ban list holds at most ${LIMITS.bansMax}`);
    }
    this.sql.exec(
      "INSERT OR REPLACE INTO bans (kind, value, reason, created_at) VALUES (?, ?, ?, ?)",
      ban.kind,
      ban.value,
      ban.reason,
      Date.now(),
    );
    const column = ban.kind === "fingerprint" ? "fingerprint" : "address_key";
    const hits = this.sql.exec<{ id: string }>(`SELECT id FROM servers WHERE ${column} = ?`, ban.value).toArray();
    for (const { id } of hits) this.removeServer(id, "banned");
    return { ok: true, value: { delisted: hits.length } };
  }

  async removeBan(kind: string, value: string): Promise<{ removed: boolean }> {
    const before = this.sql.exec<{ n: number }>("SELECT COUNT(*) AS n FROM bans").one().n;
    this.sql.exec("DELETE FROM bans WHERE kind = ? AND value = ?", kind, value);
    const after = this.sql.exec<{ n: number }>("SELECT COUNT(*) AS n FROM bans").one().n;
    return { removed: after < before };
  }

  async listBans(): Promise<Ban[]> {
    return this.sql.exec<Ban>("SELECT kind, value, reason, created_at FROM bans ORDER BY created_at").toArray();
  }

  // ---- the rendezvous ----

  /** Only reached through the Worker, which has checked the route and set INTERNAL headers. */
  async fetch(request: Request): Promise<Response> {
    const role = request.headers.get(INTERNAL.role);
    const id = request.headers.get(INTERNAL.id) ?? "";
    const address = request.headers.get(INTERNAL.address) ?? "";
    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return errorResponse({ status: 426, code: "upgrade_required", message: "this endpoint is a WebSocket" });
    }
    if (role === "server") return this.acceptServer(request, id, address);
    if (role === "client") return this.acceptClient(id, address);
    return errorResponse({ status: 400, code: "bad_request", message: "unknown role" });
  }

  private async acceptServer(request: Request, id: string, address: string): Promise<Response> {
    const auth = await this.authenticate(
      id,
      {
        method: "GET",
        path: `/v1/servers/${id}/connect`,
        timestamp: request.headers.get("X-Mercs-Timestamp"),
        signature: request.headers.get("X-Mercs-Signature"),
        body: "",
        address,
      },
      (row) => ({ ok: true, value: row }),
    );
    if (!auth.ok) return errorResponse(auth.error);
    for (const old of this.ctx.getWebSockets(`server:${id}`)) {
      try {
        old.send(JSON.stringify({ type: "replaced" }));
        old.close(1000, "replaced");
      } catch {
        // Already closing.
      }
    }
    const pair = new WebSocketPair();
    const [outside, inside] = Object.values(pair);
    this.ctx.acceptWebSocket(inside, [`server:${id}`]);
    inside.serializeAttachment({ role: "server", id } satisfies Attachment);
    inside.send(JSON.stringify({ type: "ready", role: "server" }));
    return new Response(null, { status: 101, webSocket: outside });
  }

  private acceptClient(id: string, address: string): Response {
    const now = Date.now();
    if (!this.liveRow(id, now)) {
      return errorResponse({ status: 404, code: "not_found", message: "no such server (expired or removed)" });
    }
    if (this.ctx.getWebSockets(`server:${id}`).length === 0) {
      return errorResponse({
        status: 409,
        code: "server_not_listening",
        message: "the server has no rendezvous socket open; try a direct connection",
      });
    }
    let waiting = 0;
    for (const ws of this.ctx.getWebSockets(`client:${id}`)) {
      const att = ws.deserializeAttachment() as Attachment | null;
      if (att?.role === "client" && now - att.at > LIMITS.clientSocketIdleMs) {
        this.refuse(ws, "idle", "no punch request in time");
      } else if (ws.readyState === WebSocket.OPEN) {
        waiting++;
      }
    }
    if (waiting >= LIMITS.clientSocketsPerServer) {
      return errorResponse({
        status: 429,
        code: "rate_limited",
        message: "too many players are joining this server at once; try again",
        retryAfter: 5,
      });
    }
    const pair = new WebSocketPair();
    const [outside, inside] = Object.values(pair);
    this.ctx.acceptWebSocket(inside, [`client:${id}`]);
    inside.serializeAttachment({ role: "client", id, address, at: now } satisfies Attachment);
    inside.send(JSON.stringify({ type: "ready", role: "client" }));
    return new Response(null, { status: 101, webSocket: outside });
  }

  private refuse(ws: WebSocket, code: string, message: string): void {
    try {
      ws.send(JSON.stringify({ type: "error", code, message }));
      ws.close(1000, code);
    } catch {
      // Already closing.
    }
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    const att = ws.deserializeAttachment() as Attachment | null;
    // A server sends nothing but "ping", which the runtime answers itself.
    if (!att || att.role !== "client") return;
    if (typeof message !== "string" || message.length > LIMITS.socketMessageBytes) {
      return this.refuse(ws, "bad_message", `send one JSON text message of at most ${LIMITS.socketMessageBytes} bytes`);
    }
    let msg: unknown;
    try {
      msg = JSON.parse(message);
    } catch {
      return this.refuse(ws, "bad_message", "the message is not JSON");
    }
    if (
      typeof msg !== "object" ||
      msg === null ||
      Array.isArray(msg) ||
      Object.keys(msg).length !== 2 ||
      (msg as Record<string, unknown>).type !== "punch" ||
      typeof (msg as Record<string, unknown>).addr !== "string"
    ) {
      return this.refuse(ws, "bad_message", `expected {"type":"punch","addr":"<ip>:<port>"}`);
    }
    const endpoint = parseEndpoint((msg as Record<string, string>).addr);
    if (!endpoint) return this.refuse(ws, "bad_message", `"addr" must be "a.b.c.d:port" or "[v6]:port"`);
    const from = parseIp(att.address);
    if (!from || !sameIp(endpoint.ip, from)) {
      return this.refuse(
        ws,
        "address_mismatch",
        "the address must be the one this socket connects from; reach the master over the same IP family as the STUN query",
      );
    }
    const now = Date.now();
    const row = this.liveRow(att.id, now);
    if (!row) return this.refuse(ws, "not_found", "no such server (expired or removed)");
    const servers = this.ctx.getWebSockets(`server:${att.id}`);
    if (servers.length === 0) return this.refuse(ws, "server_not_listening", "the server's rendezvous socket closed");

    let window = row.punch_window;
    let count = row.punch_count;
    if (now - window >= 60_000) {
      window = now;
      count = 0;
    }
    if (count >= LIMITS.punchesPerServerPerMinute) {
      return this.refuse(ws, "rate_limited", "this server is being joined too often; try again in a minute");
    }
    this.sql.exec("UPDATE servers SET punch_window = ?, punch_count = ? WHERE id = ?", window, count + 1, att.id);

    const serverIp = parseIp(row.address);
    if (!serverIp) return this.refuse(ws, "internal", "the server's address is unreadable");
    const token = randomHex(16);
    const client = formatEndpoint(endpoint.ip, endpoint.port);
    for (const s of servers) {
      try {
        s.send(JSON.stringify({ type: "punch", token, client }));
      } catch {
        // A closing server socket; the client still gets its answer.
      }
    }
    ws.send(
      JSON.stringify({ type: "punch", token, server: formatEndpoint(serverIp, row.port), fingerprint: row.fingerprint }),
    );
    ws.close(1000, "done");
  }

  async webSocketClose(ws: WebSocket, _code: number, _reason: string, _wasClean: boolean): Promise<void> {
    try {
      ws.close();
    } catch {
      // Already closed.
    }
  }

  async webSocketError(_ws: WebSocket, _error: unknown): Promise<void> {
    // Nothing kept per socket outside its attachment.
  }
}

/** The JSON a rendezvous refusal or answer carries, for tests. */
export type RendezvousMessage =
  | { type: "ready"; role: "server" | "client" }
  | { type: "punch"; token: string; client: string }
  | { type: "punch"; token: string; server: string; fingerprint: string }
  | { type: "error"; code: string; message: string }
  | { type: "removed"; reason: string }
  | { type: "replaced" };

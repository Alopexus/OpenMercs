// Field validation for every body and query the master server accepts.
// Unknown fields are refused, so a typo on the game's side fails loudly.

import { fail, type Outcome } from "./http";
import { LIMITS, REGIONS, SERVER_STATES, type Region, type ServerState } from "./limits";

export interface Registration {
  name: string;
  port: number;
  mode: string;
  map: string;
  slots: number;
  rules: string;
  version: string;
  fingerprint: string;
  players: number;
  state: ServerState;
  /** The server asks for a password at the join (the browser draws a lock). */
  locked: boolean;
}

export interface Heartbeat {
  players: number;
  map: string;
  state: ServerState;
  reached: boolean;
}

export interface ListFilters {
  mode?: string;
  map?: string;
  rules?: string;
  version?: string;
  region?: Region;
  notFull: boolean;
}

const MODE_RE = new RegExp(`^[a-z0-9][a-z0-9_-]{0,${LIMITS.modeMaxChars - 1}}$`);
const RULES_RE = new RegExp(`^[a-z0-9][a-z0-9_-]{0,${LIMITS.rulesMaxChars - 1}}$`);
const MAP_RE = new RegExp(`^[A-Za-z0-9][A-Za-z0-9_.-]{0,${LIMITS.mapMaxChars - 1}}$`);
const VERSION_RE = new RegExp(`^[A-Za-z0-9][A-Za-z0-9._+-]{0,${LIMITS.versionMaxChars - 1}}$`);
const FINGERPRINT_RE = /^[0-9a-f]{64}$/;
export const ID_RE = /^[0-9a-f]{32}$/;

function invalid(field: string, message: string) {
  return fail(400, "invalid_field", message, { field });
}

export function parseJsonObject(text: string): Outcome<Record<string, unknown>> {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return fail(400, "bad_json", "the body is not JSON");
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return fail(400, "bad_json", "the body must be a JSON object");
  }
  return { ok: true, value: value as Record<string, unknown> };
}

function checkKeys(obj: Record<string, unknown>, required: string[], optional: string[] = []) {
  for (const key of Object.keys(obj)) {
    if (!required.includes(key) && !optional.includes(key)) {
      return fail(400, "unknown_field", `unknown field "${key}"`, { field: key });
    }
  }
  for (const key of required) {
    if (!(key in obj)) return fail(400, "missing_field", `missing field "${key}"`, { field: key });
  }
  return null;
}

function int(obj: Record<string, unknown>, field: string, min: number, max: number): Outcome<number> {
  const v = obj[field];
  if (typeof v !== "number" || !Number.isInteger(v) || v < min || v > max) {
    return invalid(field, `"${field}" must be an integer from ${min} to ${max}`);
  }
  return { ok: true, value: v };
}

function pattern(obj: Record<string, unknown>, field: string, re: RegExp, what: string): Outcome<string> {
  const v = obj[field];
  if (typeof v !== "string" || !re.test(v)) return invalid(field, `"${field}" must be ${what}`);
  return { ok: true, value: v };
}

function state(obj: Record<string, unknown>, field: string): Outcome<ServerState> {
  const v = obj[field];
  if (typeof v !== "string" || !(SERVER_STATES as readonly string[]).includes(v)) {
    return invalid(field, `"${field}" must be one of ${SERVER_STATES.join(", ")}`);
  }
  return { ok: true, value: v as ServerState };
}

/** A display name: NFC, no control or invisible formatting characters, no edge whitespace. */
export function checkName(v: unknown): Outcome<string> {
  const msg = `"name" must be 1 to ${LIMITS.nameMaxChars} printable characters with no leading or trailing space`;
  if (typeof v !== "string") return invalid("name", msg);
  if (v !== v.normalize("NFC")) return invalid("name", `"name" must be in Unicode NFC form`);
  const chars = Array.from(v).length;
  if (chars < 1 || chars > LIMITS.nameMaxChars) return invalid("name", msg);
  if (new TextEncoder().encode(v).byteLength > LIMITS.nameMaxBytes) return invalid("name", msg);
  if (/[\p{C}\p{Zl}\p{Zp}]/u.test(v)) return invalid("name", msg);
  if (v.trim() !== v) return invalid("name", msg);
  return { ok: true, value: v };
}

export function parseRegistration(obj: Record<string, unknown>): Outcome<Registration> {
  const keys = checkKeys(
    obj,
    ["name", "port", "mode", "map", "slots", "rules", "version", "fingerprint"],
    ["players", "state", "locked"],
  );
  if (keys) return keys;
  const name = checkName(obj.name);
  if (!name.ok) return name;
  const port = int(obj, "port", 1, 65535);
  if (!port.ok) return port;
  const mode = pattern(obj, "mode", MODE_RE, `a lower-case identifier of up to ${LIMITS.modeMaxChars} characters`);
  if (!mode.ok) return mode;
  const map = pattern(obj, "map", MAP_RE, `a map name of up to ${LIMITS.mapMaxChars} letters, digits, ".", "_" or "-"`);
  if (!map.ok) return map;
  const slots = int(obj, "slots", 1, LIMITS.slotsMax);
  if (!slots.ok) return slots;
  const rules = pattern(obj, "rules", RULES_RE, `a lower-case identifier of up to ${LIMITS.rulesMaxChars} characters`);
  if (!rules.ok) return rules;
  const version = pattern(obj, "version", VERSION_RE, `a version of up to ${LIMITS.versionMaxChars} characters`);
  if (!version.ok) return version;
  const fingerprint = pattern(obj, "fingerprint", FINGERPRINT_RE, "64 lower-case hex digits (SHA-256 of the certificate)");
  if (!fingerprint.ok) return fingerprint;
  let players = 0;
  if ("players" in obj) {
    const p = int(obj, "players", 0, slots.value);
    if (!p.ok) return p;
    players = p.value;
  }
  let st: ServerState = "lobby";
  if ("state" in obj) {
    const s = state(obj, "state");
    if (!s.ok) return s;
    st = s.value;
  }
  let locked = false;
  if ("locked" in obj) {
    if (typeof obj.locked !== "boolean") return invalid("locked", `"locked" must be true or false`);
    locked = obj.locked;
  }
  return {
    ok: true,
    value: {
      name: name.value,
      port: port.value,
      mode: mode.value,
      map: map.value,
      slots: slots.value,
      rules: rules.value,
      version: version.value,
      fingerprint: fingerprint.value,
      players,
      state: st,
      locked,
    },
  };
}

/** Checks a heartbeat's shape; `players` against the slots is checked by the registry. */
export function parseHeartbeat(obj: Record<string, unknown>): Outcome<Heartbeat> {
  const keys = checkKeys(obj, ["players", "map", "state", "reached"]);
  if (keys) return keys;
  const players = int(obj, "players", 0, LIMITS.slotsMax);
  if (!players.ok) return players;
  const map = pattern(obj, "map", MAP_RE, `a map name of up to ${LIMITS.mapMaxChars} letters, digits, ".", "_" or "-"`);
  if (!map.ok) return map;
  const st = state(obj, "state");
  if (!st.ok) return st;
  if (typeof obj.reached !== "boolean") return invalid("reached", `"reached" must be true or false`);
  return { ok: true, value: { players: players.value, map: map.value, state: st.value, reached: obj.reached } };
}

/** The list's query string. Unknown parameters are ignored so older masters accept newer clients. */
export function parseFilters(params: URLSearchParams): Outcome<ListFilters> {
  const out: ListFilters = { notFull: false };
  const checks = [
    ["mode", MODE_RE],
    ["map", MAP_RE],
    ["rules", RULES_RE],
    ["version", VERSION_RE],
  ] as const;
  for (const [key, re] of checks) {
    const v = params.get(key);
    if (v === null) continue;
    if (!re.test(v)) return invalid(key, `the "${key}" filter is not a valid value`);
    out[key] = v;
  }
  const region = params.get("region");
  if (region !== null) {
    if (!(REGIONS as readonly string[]).includes(region)) {
      return invalid("region", `"region" must be one of ${REGIONS.join(", ")}`);
    }
    out.region = region as Region;
  }
  const notFull = params.get("not_full");
  if (notFull !== null) {
    if (notFull !== "1" && notFull !== "true" && notFull !== "0" && notFull !== "false") {
      return invalid("not_full", `"not_full" must be 1, true, 0 or false`);
    }
    out.notFull = notFull === "1" || notFull === "true";
  }
  return { ok: true, value: out };
}

export interface BanRequest {
  kind: "fingerprint" | "address";
  value: string;
  reason: string;
}

export function parseBan(obj: Record<string, unknown>, needReason: boolean): Outcome<BanRequest> {
  const keys = checkKeys(obj, ["kind", "value"], needReason ? ["reason"] : []);
  if (keys) return keys;
  if (obj.kind !== "fingerprint" && obj.kind !== "address") {
    return invalid("kind", `"kind" must be "fingerprint" or "address"`);
  }
  if (typeof obj.value !== "string" || obj.value.length > 64) return invalid("value", `"value" must be a string`);
  if (obj.kind === "fingerprint" && !FINGERPRINT_RE.test(obj.value)) {
    return invalid("value", "a fingerprint is 64 lower-case hex digits");
  }
  let reason = "";
  if ("reason" in obj) {
    if (typeof obj.reason !== "string" || Array.from(obj.reason).length > LIMITS.banReasonMaxChars) {
      return invalid("reason", `"reason" must be a string of up to ${LIMITS.banReasonMaxChars} characters`);
    }
    reason = obj.reason;
  }
  return { ok: true, value: { kind: obj.kind, value: obj.value, reason } };
}

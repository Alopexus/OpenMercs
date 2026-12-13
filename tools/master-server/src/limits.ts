// Every bound the master server enforces, in one place. PROTOCOL.md lists the
// same numbers for the game's side; change both together.

/**
 * The protocol's version, which `GET /v1` reports. It lives here and not in
 * index.ts: workerd takes every named value the main module exports as an
 * entrypoint, and refused to start the Worker with a number among them.
 */
export const PROTOCOL_VERSION = 1;

export const LIMITS = {
  /** Largest request body accepted, in bytes. */
  bodyBytes: 2048,
  /** Largest WebSocket message accepted from a joining client, in bytes. */
  socketMessageBytes: 256,

  nameMaxChars: 48,
  nameMaxBytes: 192,
  modeMaxChars: 24,
  rulesMaxChars: 24,
  mapMaxChars: 32,
  versionMaxChars: 32,
  slotsMax: 32,

  /** How often a server is asked to send its heartbeat. */
  heartbeatIntervalMs: 30_000,
  /** An entry not refreshed for this long is gone (hidden at once, swept by the alarm). */
  expiryMs: 90_000,
  /** Heartbeats closer together than this are refused. */
  heartbeatMinGapMs: 5_000,
  /** A signed request's timestamp must be within this of the master's clock. */
  replayWindowMs: 60_000,

  /** Registrations accepted from one address (an IPv6 /64) per window. */
  registrationsPerWindow: 6,
  registrationWindowMs: 10 * 60_000,
  /** Live servers listed from one address (an IPv6 /64) at once. */
  liveServersPerAddress: 8,
  /** Live servers in the whole registry. */
  registryCap: 2000,

  /** A server listed this long with no client reaching it is marked unreached. */
  unreachedAfterMs: 10 * 60_000,

  /** Joining clients waiting on one server's rendezvous at once. */
  clientSocketsPerServer: 8,
  /** A joining client's socket is closed if it has not punched within this. */
  clientSocketIdleMs: 30_000,
  /** Hole-punch introductions per server per minute. */
  punchesPerServerPerMinute: 30,

  /** The bug-report relay (PROTOCOL.md, "Reports"). Largest scrubbed zip accepted, in bytes. */
  reportZipBytes: 4 * 1024 * 1024,
  /** Largest report request, the zip and the form's other fields together. */
  reportBodyBytes: 4 * 1024 * 1024 + 16 * 1024,
  reportTitleMaxChars: 120,
  reportTextMaxChars: 4000,
  /** Reports accepted from one address (an IPv6 /64) per window. */
  reportsPerWindow: 3,
  reportWindowMs: 60 * 60_000,
  /** Reports accepted in all per day: the relay's own ceiling on what reaches the tracker. */
  reportsPerDay: 500,

  /** Entries in the ban list. */
  bansMax: 10_000,
  banReasonMaxChars: 200,
} as const;

export const SERVER_STATES = ["lobby", "playing", "debrief"] as const;
export type ServerState = (typeof SERVER_STATES)[number];

/** Continent codes as Cloudflare reports them in `request.cf.continent`. */
export const REGIONS = ["AF", "AN", "AS", "EU", "NA", "OC", "SA"] as const;
export type Region = (typeof REGIONS)[number];

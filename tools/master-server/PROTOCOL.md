# Master server protocol, version 1

Version 1 still: everything below was added without taking anything away
(2026-12-08: `locked` and the `coop` mode, then *Reports*). An older
master refuses a registration that carries `locked` (`unknown_field`); the
game registers again without it. An older client's list reads a newer
master's, because the game's reader ignores fields it does not know.

This is the contract between the OpenMercs master server (this folder) and
the game. A dedicated or listen server registers, heartbeats and removes
itself. A client reads the list and, when a server sits behind a NAT that
needs it, asks for a hole-punching introduction. The game's Rust side
implements this document. The tests in `test/` check the master's side of
every rule below, and `src/limits.ts` holds the numbers.

The master never carries game traffic, never learns who the players are,
and stores no player address. It stores a server's public address, the
fields below and its secret.

## Conventions

- Base URL: decided at deploy time (see `README.md`). Every path starts
  with `/v1`.
- Bodies are JSON objects in UTF-8, at most **2048 bytes**. Send
  `Content-Type: application/json`. Unknown fields are refused, so a typo
  fails loudly.
- Times on the wire are integers: milliseconds since 1970 (UTC) for
  `X-Mercs-Timestamp` and `generated_at`, whole seconds for durations
  (fields ending `_s`).
- The master takes the caller's address from Cloudflare's
  `CF-Connecting-IP` header. A server never states its own address. A
  server reaching the master over IPv6 is listed at its IPv6 address, so a
  server that wants an IPv4 listing must reach the master over IPv4.
- IPv6 addresses are written in RFC 5952 form (`2001:db8::1`), and as
  `[2001:db8::1]:47100` with a port. IPv4 as `203.0.113.7:47100`.
- An **address key** is the IPv4 address itself, or the IPv6 /64 the
  address sits in (`2001:db8:1:2::/64`). Rate limits, caps and address
  bans count by address key, because one home holds a whole /64.

### Errors

Every refusal has a 4xx or 5xx status and this body:

```json
{ "error": { "code": "invalid_field", "message": "\"port\" must be an integer from 1 to 65535", "field": "port" } }
```

`field` is present only when one field is at fault. `message` is for logs
and may change; act on `code`. A 429 or 503 carries `Retry-After` in
seconds.

| Code | Status | Meaning | What the game does |
| --- | --- | --- | --- |
| `bad_json` | 400 | not UTF-8, not JSON, or not an object | fix the request |
| `missing_field` | 400 | a required field is absent (`field` names it) | fix the request |
| `unknown_field` | 400 | a field the master does not know (`field` names it) | fix the request |
| `invalid_field` | 400 | a field is out of bounds (`field` names it) | fix the request |
| `no_client_address` | 400 | no usable `CF-Connecting-IP` (only seen off Cloudflare) | report |
| `unsigned` | 401 | a signed route without the two signature headers | sign it |
| `bad_timestamp` | 401 | `X-Mercs-Timestamp` is not decimal milliseconds | fix the request |
| `stale_timestamp` | 401 | the timestamp is more than 60 s from the master's clock | check the system clock, retry |
| `bad_signature` | 401 | the signature does not match | re-register (the secret may be lost) |
| `replayed` | 401 | the timestamp is not later than the last one accepted for this server | send a later timestamp |
| `unauthorised` | 401 | admin routes only: a missing or wrong bearer token | |
| `banned` | 403 | this fingerprint or address may not be listed | stop; tell the host |
| `not_found` | 404 | no such route, or the server expired or was removed | for a server: register again |
| `method_not_allowed` | 405 | wrong method; `Allow` lists the right ones | fix the request |
| `address_changed` | 409 | a signed call from an address other than the one registered | register again from the new address |
| `server_not_listening` | 409 | a join was asked of a server with no rendezvous socket open | try a direct connection |
| `ban_list_full` | 409 | admin only | |
| `body_too_large` | 413 | the body is over 2048 bytes | fix the request |
| `upgrade_required` | 426 | `/connect` without a WebSocket upgrade | fix the request |
| `rate_limited` | 429 | too many registrations from this address, too many joins at once, or too many reports | wait `Retry-After` |
| `too_many_servers` | 429 | this address already lists 8 live servers | wait, or stop one |
| `too_frequent` | 429 | heartbeats less than 5 s apart | wait `Retry-After` |
| `registry_full` | 503 | the master lists 2000 servers | wait `Retry-After` |
| `bad_form` | 400 | a report that is not a multipart form | fix the request |
| `reports_full` | 503 | the relay has taken its day's reports | wait `Retry-After` |
| `issue_failed` | 502 | the report is stored but the tracker did not open the issue | tell the player the report was kept |
| `internal` | 500 | a fault in the master | retry later |

## Limits

| Limit | Value |
| --- | --- |
| request body | 2048 bytes |
| `name` | 1 to 48 characters (Unicode NFC), at most 192 bytes of UTF-8, no control or invisible formatting characters, no line or paragraph separators, no leading or trailing white space |
| `mode`, `rules` | `^[a-z0-9][a-z0-9_-]{0,23}$` (the game lists `melee`, `team` and `coop`) |
| `map` | `^[A-Za-z0-9][A-Za-z0-9_.-]{0,31}$` |
| `version` | `^[A-Za-z0-9][A-Za-z0-9._+-]{0,31}$` |
| `fingerprint` | `^[0-9a-f]{64}$` |
| `slots` | 1 to 32 |
| `players` | 0 to `slots` |
| `state` | `lobby`, `playing` or `debrief` |
| heartbeat interval | 30 s (the master's suggestion; it returns it) |
| expiry | an entry with no heartbeat for 90 s is gone |
| heartbeat gap | at least 5 s between heartbeats |
| replay window | a signed timestamp within 60 s of the master's clock |
| registrations | 6 per address key per 10 minutes |
| live servers | 8 per address key; 2000 in all |
| unreached mark | listed 10 minutes with no client reaching it in the last 10 minutes |
| joining clients | 8 waiting per server at once; a waiting client is dropped after 30 s without a punch request |
| introductions | 30 per server per minute |
| rendezvous message | 256 bytes |
| report | 4 MiB zip, 4 MiB and 16 KiB request; title 120 characters, text 4000 |
| reports | 3 per address key per hour; 100 a day in all |

## Signing

A server signs its heartbeats, its removal and the opening of its
rendezvous socket with the `secret` it got when it registered.

```text
string_to_sign = "OPENMERCS-MASTER-1" + "\n"
               + METHOD              + "\n"    (PUT, DELETE or GET, upper case)
               + PATH                + "\n"    (the URL path exactly, no query: /v1/servers/{id})
               + TIMESTAMP           + "\n"    (the X-Mercs-Timestamp value, as sent)
               + hex(SHA-256(BODY))            (the exact body bytes sent; an empty body hashes "")
signature      = hex(HMAC-SHA-256(key = the secret's 32 bytes, string_to_sign))
```

- `secret` is 64 lower-case hex digits. The HMAC key is the 32 bytes those
  digits decode to, not the 64 ASCII characters.
- `hex` is lower case.
- Send `X-Mercs-Timestamp: <milliseconds since 1970>` and
  `X-Mercs-Signature: <signature>`.
- The timestamp must be within 60 s of the master's clock and strictly
  greater than the last timestamp the master accepted from this server.
  Keep the last one sent and use `max(now_ms, last + 1)`.
- The master checks the window first, then the signature, then that the
  timestamp is new. An authentic request uses up its timestamp even if it
  is then refused for another reason (`too_frequent`, `address_changed`),
  so it cannot be replayed later.
- A signed call must come from the address the server registered from
  (`address_changed` otherwise).

Test vector (also in `test/signed.test.ts`, computed independently):

```text
secret    000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
method    PUT
path      /v1/servers/0123456789abcdef0123456789abcdef
timestamp 1700000000000
body      {"players":3,"map":"luthien","state":"playing","reached":true}
body hash cd7fab03f9942d88d037df2d05ce280abbbfa996fd859f4992704437a2a78626
signature 2195d66c07cacfe0198505555cc12c8cd3c844c226e57edf4dddda20c8242897
```

## Endpoints

### `GET /v1`

What the master is. No authentication.

```json
{ "service": "openmercs-master", "protocol": 1, "heartbeat_s": 30, "expires_in_s": 90 }
```

### `POST /v1/servers`: register

Called by a server when it starts accepting internet players.

Request:

```json
{
  "name": "Hanson's Roughriders",
  "port": 47100,
  "mode": "melee",
  "map": "luthien",
  "slots": 8,
  "rules": "classic",
  "version": "0.1.0",
  "fingerprint": "<64 hex: SHA-256 of the server's certificate (DER)>",
  "players": 0,
  "state": "lobby",
  "locked": false
}
```

`players` (default 0), `state` (default `lobby`) and `locked` (default
`false`) are optional. `locked` says the host asks for a password at the
join: the browser draws a padlock, and the join asks for the password
(the master never sees it; the host's own handshake checks it). `port` is
the server's UDP game port as seen from the internet (after any router
mapping). Anything else, an `address` included, is refused.

Response `201 Created`:

```json
{
  "id": "<32 hex>",
  "secret": "<64 hex>",
  "address": "203.0.113.7",
  "heartbeat_s": 30,
  "expires_in_s": 90
}
```

`address` is the public address the master saw. The host page compares it
with the router's and STUN's (the plan's carrier-grade NAT check). Keep
`id` and `secret` in memory only. They die with the entry.

Registering again from the same address with the same port replaces the
older entry (a restart). Refusals: `banned`, `rate_limited`,
`too_many_servers`, `registry_full`, and the 400s.

### `PUT /v1/servers/{id}`: heartbeat (signed)

Every 30 s. All four fields are required.

```json
{ "players": 3, "map": "luthien", "state": "playing", "reached": true }
```

`reached` is true when at least one client completed a connection to the
server since the previous heartbeat. The master keeps the time of the last
`true`, and the list marks a server no client has reached in a while.

Response `200`:

```json
{ "next_heartbeat_s": 30, "expires_in_s": 90 }
```

On `not_found` (the entry expired, say after a sleep or a network outage)
or `address_changed`, register again and carry on with the new id and
secret. Refusals also include `too_frequent`, `invalid_field` (`players`
over the registered `slots`) and the signature codes.

### `DELETE /v1/servers/{id}`: removal (signed)

On shutdown. Send an empty body and sign the empty string. Response `200`:
`{ "removed": true }`. The rendezvous socket closes.

### `GET /v1/servers`: the list

No authentication. Optional query parameters, all combined with AND:

| Parameter | Matches |
| --- | --- |
| `mode`, `rules`, `version` | exactly |
| `map` | ignoring case |
| `region` | one of `AF`, `AN`, `AS`, `EU`, `NA`, `OC`, `SA` (the server's continent, from Cloudflare's geolocation of its address when it registered; servers it could not place have `null` and match no region) |
| `not_full` | `1` or `true`: only servers with `players < slots` |

A malformed value is refused (`invalid_field`). Unknown parameters are
ignored.

Response `200`:

```json
{
  "generated_at": 1793423142963,
  "servers": [
    {
      "id": "<32 hex>",
      "name": "Hanson's Roughriders",
      "address": "203.0.113.7",
      "port": 47100,
      "endpoint": "203.0.113.7:47100",
      "mode": "melee",
      "map": "luthien",
      "slots": 8,
      "players": 3,
      "rules": "classic",
      "version": "0.1.0",
      "fingerprint": "<64 hex>",
      "state": "playing",
      "locked": false,
      "region": "EU",
      "listed_s": 1260,
      "last_reached_s": 45,
      "unreached": false
    }
  ]
}
```

- `locked` is true when the host asks for a password. An entry from before
  the field reads as unlocked.
- `endpoint` is ready to connect to (IPv6 in brackets).
- `fingerprint` is what the client pins when it connects (QUIC/TLS). A
  server presenting another certificate is not the server listed.
- `last_reached_s` is null if no heartbeat has ever said `reached`.
- `unreached` is true when the server has been listed for 10 minutes and
  no heartbeat in the last 10 minutes said `reached`. The browser shows it
  as "nobody has reached this server in a while".
- `listed_s` and `last_reached_s` are as of `generated_at`.

The list comes from a per-data-centre cache up to `LIST_CACHE_SECONDS`
(5 s) old, so a new server can take that long to appear. `generated_at`
says when the snapshot was taken. The response carries
`Cache-Control: public, max-age=5` and `Access-Control-Allow-Origin: *`.

### `GET /v1/servers/{id}/connect`: the hole-punching rendezvous (WebSocket)

One route, two roles. An upgrade carrying `X-Mercs-Signature` is the
server; one without is a joining client. A request without
`Upgrade: websocket` gets `upgrade_required`.

All messages are JSON text. The master answers the text message `ping`
with `pong` on any socket (a keep-alive that costs nothing).

**The server** opens its socket right after registering and keeps it open
for as long as it is listed. Sign `GET`, the path
`/v1/servers/{id}/connect` and the empty body. On success:

```json
{ "type": "ready", "role": "server" }
```

Then it waits. For each joining client it receives:

```json
{ "type": "punch", "token": "<32 hex>", "client": "198.51.100.20:51234" }
```

and starts sending its QUIC handshake packets (or any small UDP packet) to
`client` from its game port at once, for a few seconds, which opens its
NAT towards the client. It may also receive `{ "type": "replaced" }` (a
newer socket for the same id took over), or `{ "type": "removed",
"reason": "removed" | "expired" | "banned" | "replaced" }` before the
master closes the socket. On any close it reconnects (with a fresh
timestamp) unless it is shutting down, and on `not_found` it registers
again. The server sends nothing else; anything else it sends is ignored.

**A joining client** first learns its own public UDP address and port from
a STUN server (`stun.cloudflare.com:3478`), from the same local UDP socket
it will play on. It then opens the socket without signing. Refusals before
the upgrade: `not_found`, `server_not_listening` (try a direct connection;
the server may be reachable through port mapping), and `rate_limited` (8
clients already waiting). On success it receives
`{ "type": "ready", "role": "client" }` and sends one message within 30 s:

```json
{ "type": "punch", "addr": "198.51.100.20:51234" }
```

`addr` must carry the same IP the socket comes from, so the client reaches
the master over the same IP family it used for STUN. The port is the STUN
one. The master then sends the server its `punch` and the client:

```json
{ "type": "punch", "token": "<32 hex>", "server": "203.0.113.7:47100", "fingerprint": "<64 hex>" }
```

and closes the client's socket (code 1000, reason `done`). Both sides now
send to each other at once, and the client's QUIC connection goes through
the holes. `token` is the same on both sides, for logs.

On a refusal the client receives

```json
{ "type": "error", "code": "address_mismatch", "message": "..." }
```

and the socket closes with code 1000 and the code as its reason. Codes:
`bad_message` (not one JSON text message of the shape above, at most 256
bytes), `address_mismatch`, `not_found`, `server_not_listening`,
`rate_limited` (30 introductions per server per minute), `idle` (no punch
within 30 s).

### Admin: `GET`, `POST`, `DELETE /v1/admin/bans`

For the project only. `Authorization: Bearer <ADMIN_TOKEN>` (a Wrangler
secret). Without the secret configured these routes answer 404.

- `POST` `{ "kind": "fingerprint" | "address", "value": "...", "reason": "..." }`
  (reason optional, at most 200 characters) bans and delists every
  matching server at once: `201 { "kind", "value", "delisted": <count> }`.
  An address ban takes an IPv4 or IPv6 address. An IPv6 ban covers its
  /64, and `value` in the answer is the stored key.
- `DELETE` `{ "kind", "value" }` lifts a ban: `{ "removed": true | false }`.
- `GET` lists them: `{ "bans": [ { "kind", "value", "reason", "created_at" } ] }`.

A banned server's registration gets `banned`. Its heartbeats get
`not_found` because it is no longer listed.

### Co-op lobbies

A commander hosting a co-op campaign (ADR 0222) may list his lobby while it
forms. It registers as any server does, with `mode` `coop`, and reads in the
same fields: `map` is the contract's scene (`lobby` before one is chosen),
`slots` the pilots wanted (4: the commander and three), `players` the pilots
in (the commander among them), `rules` the preset (`classic`, `enhanced` or
`custom`), `locked` the password, `port` the lobby's UDP port and
`fingerprint` the lobby's certificate. `?mode=coop` lists the lobbies alone,
`?mode=melee` the free-for-all games without them. The lobby heartbeats as
any server does and **leaves the list** (a signed removal) when a mission
launches and while it is flown, and when the lobby closes; it lists again
when the mission is settled. A join goes through the same rendezvous a
listed game's does (`/connect`, the lobby's game port beside its transport),
then the lobby's own hello, which carries the password's proof.

## Reports

`POST /v1/reports`: the game's bug report, from its REPORT A PROBLEM form
(go-live plan, section 16; ADR 0195's amendment). The relay keeps the
scrubbed zip in R2 and opens an issue at the tracker with the player's text
and a link to the zip, labelled by build. **The game holds no token**: the
tracker's repository (`REPORT_REPO`) and token (`GITHUB_TOKEN`) are this
Worker's configuration, and without both the route answers `not_found`.
**The repository is public**: the title, text, build and scene can be read by
anyone. The game cleans them and shows them to the player before it sends; the
relay passes them on as they came.

Request: `multipart/form-data`, at most 4 MiB and 16 KiB in all, with exactly
these parts (any other is `unknown_field`):

| Part | Value |
| --- | --- |
| `title` | one printable line, 1 to 120 characters |
| `text` | the player's words, at most 4000 characters (may be empty) |
| `build` | the build, `^[A-Za-z0-9][A-Za-z0-9._+-]{0,31}$` (the game's listing version) |
| `scene` | `^[A-Za-z0-9][A-Za-z0-9_.-]{0,31}$`, or empty |
| `zip` | a file part: a zip (`PK` header), at most 4 MiB |

Response `201 Created`: `{ "id": "<32 hex>", "issue": 42, "url": "<the issue>" }`.
The issue's body names the build and scene, carries the player's text inside
a code fence (so it cannot become markup or a mention) and links
`/v1/admin/reports/{id}`, which needs the admin bearer token: the zip is not
public even where the issue is.

Refusals: `body_too_large` (413), `bad_form` (400: not a multipart form),
`unknown_field`, `invalid_field` (`field` names the part), `rate_limited`
(429: 3 reports per address key per hour; `Retry-After` says when),
`reports_full` (503: 100 a day in all), `issue_failed` (502: the zip and
the words are stored, the tracker did not take the issue), `no_client_address`, and
`not_found` when the relay is not configured. A report refused for its form or its size is not counted against the
address; one the tracker would not take (`issue_failed`) is.

`GET /v1/admin/reports/{id}` (admin only): the stored zip.

## What the game's side needs to do

The server:

1. Register when internet hosting starts. Keep `id`, `secret`, and the
   last timestamp sent.
2. Open the rendezvous socket. Reconnect it if it closes.
3. Heartbeat every `heartbeat_s`. On `not_found` or `address_changed`,
   register again. On `too_frequent`, wait. On 5xx or a network error,
   retry at the next interval. Three missed intervals expire the entry.
4. On a `punch`, send to the client's endpoint from the game port.
5. Remove itself on shutdown.

The client:

0. The browser lists `coop` rows with the others (a padlock where `locked`);
   a `coop` row is joined through the co-op lobby, the password asked first.
1. `GET /v1/servers` with the browser's filters. Refresh no more often
   than every 5 s.
2. Connect to `endpoint` and pin `fingerprint`.
3. If the direct attempt times out, run STUN, open `/connect`, send
   `punch`, and on the answer send to `server` and connect again.

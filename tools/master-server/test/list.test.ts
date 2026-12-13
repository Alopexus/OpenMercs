import { beforeAll, describe, expect, it } from "vitest";
import { LIMITS } from "../src/limits";
import { age, ageListing, beat, call, errorCode, hbBody, list, regBody, register, req, signedReq, type Registered } from "./helpers";

// One fixed population, each on its own address, filtered several ways.
const servers: Record<string, Registered> = {};

beforeAll(async () => {
  servers.melee = await register({ mode: "melee", map: "luthien", rules: "classic", version: "0.1.0", slots: 8 }, "203.0.113.50", {
    continent: "EU",
  });
  servers.teams = await register({ mode: "teams", map: "luthien", rules: "enhanced", version: "0.1.0", slots: 4 }, "203.0.113.51", {
    continent: "NA",
  });
  servers.full = await register(
    { mode: "melee", map: "Black_Hills", rules: "classic", version: "0.2.0", slots: 2, players: 2 },
    "203.0.113.52",
    { continent: "NA" },
  );
});

function ids(body: Awaited<ReturnType<typeof list>>): string[] {
  return body.servers.map((s) => s.id).sort();
}

describe("GET /v1/servers", () => {
  it("lists every live server with no filter", async () => {
    const body = await list();
    expect(ids(body)).toEqual([servers.melee.id, servers.teams.id, servers.full.id].sort());
    expect(Math.abs(body.generated_at - Date.now())).toBeLessThan(5_000);
  });

  it("filters by mode, map, rules, version, region and fullness", async () => {
    expect(ids(await list("?mode=melee"))).toEqual([servers.melee.id, servers.full.id].sort());
    expect(ids(await list("?map=luthien"))).toEqual([servers.melee.id, servers.teams.id].sort());
    // Map names compare without case (the archive's names are upper case).
    expect(ids(await list("?map=BLACK_HILLS"))).toEqual([servers.full.id]);
    expect(ids(await list("?rules=enhanced"))).toEqual([servers.teams.id]);
    expect(ids(await list("?version=0.2.0"))).toEqual([servers.full.id]);
    expect(ids(await list("?region=EU"))).toEqual([servers.melee.id]);
    expect(ids(await list("?not_full=1"))).toEqual([servers.melee.id, servers.teams.id].sort());
    expect(ids(await list("?not_full=false"))).toHaveLength(3);
    expect(ids(await list("?mode=melee&region=NA"))).toEqual([servers.full.id]);
    expect(ids(await list("?mode=melee&not_full=true"))).toEqual([servers.melee.id]);
    expect(ids(await list("?mode=duel"))).toEqual([]);
  });

  it("ignores unknown query parameters", async () => {
    expect(ids(await list("?sort=ping"))).toHaveLength(3);
  });

  it("refuses malformed filters", async () => {
    for (const q of ["?mode=Melee", "?map=../x", "?region=EUROPE", "?not_full=maybe", "?version=a%20b"]) {
      const res = await call(req("GET", `/v1/servers${q}`));
      expect(res.status, q).toBe(400);
      expect(await errorCode(res), q).toBe("invalid_field");
    }
  });

  it("is public, short-lived and readable from a web page", async () => {
    const res = await call(req("GET", "/v1/servers"), { LIST_CACHE_SECONDS: "5" });
    expect(res.headers.get("Cache-Control")).toBe("public, max-age=5");
    expect(res.headers.get("Access-Control-Allow-Origin")).toBe("*");
    expect(res.headers.get("Content-Type")).toContain("application/json");
  });

  it("hides an entry past its expiry even before the alarm sweeps it", async () => {
    const s = await register({}, "203.0.113.53");
    expect(ids(await list())).toContain(s.id);
    await age(s.id, LIMITS.expiryMs);
    expect(ids(await list())).not.toContain(s.id);
  });
});

describe("the unreached mark", () => {
  it("is off for a newly listed server", async () => {
    const s = await register({}, "203.0.113.54");
    const listed = (await list()).servers.find((x) => x.id === s.id);
    expect(listed).toMatchObject({ unreached: false, last_reached_s: null, listed_s: 0 });
  });

  it("is on for a server listed a while with no client reaching it", async () => {
    const s = await register({}, "203.0.113.55");
    await ageListing(s.id, LIMITS.unreachedAfterMs);
    expect((await beat(s, hbBody({ reached: false }))).status).toBe(200);
    const listed = (await list()).servers.find((x) => x.id === s.id);
    expect(listed?.unreached).toBe(true);
    expect(listed?.last_reached_s).toBeNull();
  });

  it("clears when a heartbeat reports a client reached it, and returns when that goes stale", async () => {
    const s = await register({}, "203.0.113.56");
    await ageListing(s.id, LIMITS.unreachedAfterMs);
    expect((await beat(s, hbBody({ reached: true }))).status).toBe(200);
    expect((await list()).servers.find((x) => x.id === s.id)?.unreached).toBe(false);

    await ageListing(s.id, LIMITS.unreachedAfterMs);
    expect((await beat(s, hbBody({ reached: false }))).status).toBe(200);
    const listed = (await list()).servers.find((x) => x.id === s.id);
    expect(listed?.unreached).toBe(true);
    // `beat` itself moves the entry 6 s back before heartbeating.
    expect(listed?.last_reached_s).toBe((LIMITS.unreachedAfterMs + 6_000) / 1000);
  });
});

describe("co-op lobbies", () => {
  it("register, list with their lock, filter by mode and leave the list when removed or expired", async () => {
    const coop = { mode: "coop", map: "sig2scn1", rules: "enhanced", slots: 4, players: 1, state: "lobby" };
    const locked = await register({ ...coop, name: "Locked lance", locked: true }, "203.0.113.60");
    const open = await register({ ...coop, name: "Open lance" }, "203.0.113.61");
    const ffa = await register({ mode: "melee", locked: true }, "203.0.113.62");

    const all = await list();
    const row = (id: string) => all.servers.find((s) => s.id === id);
    expect(row(locked.id)).toMatchObject({ mode: "coop", map: "sig2scn1", slots: 4, players: 1, rules: "enhanced", locked: true });
    expect(row(open.id)?.locked).toBe(false);
    // An entry that never said `locked` is unlocked (every master before this one listed none).
    expect(row(servers.melee.id)?.locked).toBe(false);
    // A free-for-all game may carry the lock too.
    expect(row(ffa.id)?.locked).toBe(true);
    expect(ids(await list("?mode=coop"))).toEqual([locked.id, open.id].sort());
    expect(ids(await list("?mode=coop&not_full=1"))).toEqual([locked.id, open.id].sort());

    // The lobby heartbeats its pilots in, and a wrong `locked` is refused.
    expect((await beat(locked, hbBody({ players: 3, map: "sig2scn1", state: "lobby" }))).status).toBe(200);
    expect((await list("?mode=coop")).servers.find((s) => s.id === locked.id)?.players).toBe(3);
    const bad = await call(req("POST", "/v1/servers", { ip: "203.0.113.63", body: { ...regBody(), locked: "yes" } }));
    expect([bad.status, await errorCode(bad)]).toEqual([400, "invalid_field"]);

    // Closing the lobby (a signed removal) and an expiry both end the entry.
    const gone = await call(await signedReq("DELETE", `/v1/servers/${open.id}`, open.secret, "", { ip: open.address }));
    expect(gone.status).toBe(200);
    expect(ids(await list("?mode=coop"))).toEqual([locked.id]);
    await age(locked.id, LIMITS.expiryMs);
    expect(ids(await list("?mode=coop"))).toEqual([]);
  });
});

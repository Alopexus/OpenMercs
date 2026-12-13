import { describe, expect, it } from "vitest";
import { list, register } from "./helpers";

const KEY = "https://master.test/__cache/v1/servers";
const TTL = { LIST_CACHE_SECONDS: "2" };

describe("the list cache", () => {
  it("serves a snapshot until it is LIST_CACHE_SECONDS old, then asks the registry again", async () => {
    const first = await list("", TTL);
    expect(await caches.default.match(KEY)).toBeDefined();

    const s = await register({}, "203.0.113.90");
    const cached = await list("", TTL);
    expect(cached.generated_at).toBe(first.generated_at);
    expect(cached.servers.map((x) => x.id)).not.toContain(s.id);

    // Filters run on the cached snapshot too.
    const filtered = await list("?mode=melee", TTL);
    expect(filtered.generated_at).toBe(first.generated_at);

    await new Promise((r) => setTimeout(r, 2_300));
    const refreshed = await list("", TTL);
    expect(refreshed.generated_at).toBeGreaterThan(first.generated_at);
    expect(refreshed.servers.map((x) => x.id)).toContain(s.id);
  });

  it("is off at LIST_CACHE_SECONDS = 0", async () => {
    await caches.default.delete(KEY);
    const before = await list("", { LIST_CACHE_SECONDS: "0" });
    const s = await register({}, "203.0.113.91");
    const after = await list("", { LIST_CACHE_SECONDS: "0" });
    expect(after.servers.map((x) => x.id)).toContain(s.id);
    expect(before.servers.map((x) => x.id)).not.toContain(s.id);
    expect(await caches.default.match(KEY)).toBeUndefined();
  });

  it("caps a misconfigured freshness at 60 s and treats nonsense as off", async () => {
    await caches.default.delete(KEY);
    await list("", { LIST_CACHE_SECONDS: "3600" });
    const hit = await caches.default.match(KEY);
    expect(hit?.headers.get("Cache-Control")).toBe("public, max-age=60");
    await caches.default.delete(KEY);
    await list("", { LIST_CACHE_SECONDS: "soon" });
    expect(await caches.default.match(KEY)).toBeUndefined();
  });
});

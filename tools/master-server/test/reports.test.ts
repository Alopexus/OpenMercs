import { afterEach, describe, expect, it, vi } from "vitest";
import { env } from "cloudflare:workers";
import { LIMITS } from "../src/limits";
import { unopenedKey } from "../src/reports";
import { ADMIN, BASE, call, errorCode, req } from "./helpers";

// The tracker is a double: what the relay would have posted to it is recorded.
// The token below stands in for the real one; no real one is ever written down.
const RELAY = { REPORT_REPO: "stand-in/reports", GITHUB_API: "https://tracker.test", GITHUB_TOKEN: "stand-in-token" } as Partial<Env>;
const ZIP = new Uint8Array([0x50, 0x4b, 0x03, 0x04, 1, 2, 3, 4, 5, 6]);

interface Posted {
  url: string;
  headers: Record<string, string>;
  body: { title: string; body: string; labels: string[] };
}

function tracker(status = 201): Posted[] {
  const seen: Posted[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      seen.push({
        url,
        headers: Object.fromEntries(new Headers(init.headers).entries()),
        body: JSON.parse(init.body as string),
      });
      return new Response(JSON.stringify({ number: 41 + seen.length, html_url: `https://tracker.test/stand-in/reports/issues/${41 + seen.length}` }), { status });
    }),
  );
  return seen;
}

afterEach(() => vi.unstubAllGlobals());

function form(over: Record<string, string | Uint8Array | null> = {}): FormData {
  const f = new FormData();
  const parts: Record<string, string | Uint8Array | null> = {
    title: "Crash on the second mission",
    text: "It froze when the dropship landed.\n```\nnot markup\n```\n@someone",
    build: "0.1.0-p27-785c7d49",
    scene: "sig2scn1",
    zip: ZIP,
    ...over,
  };
  for (const [key, value] of Object.entries(parts)) {
    if (value === null) continue;
    if (typeof value === "string") f.append(key, value);
    else f.append(key, new Blob([value], { type: "application/zip" }), "report.zip");
  }
  return f;
}

function post(body: BodyInit, ip: string, headers: Record<string, string> = {}): Request {
  return new Request(`${BASE}/v1/reports`, { method: "POST", body, headers: { "CF-Connecting-IP": ip, ...headers } });
}

describe("POST /v1/reports", () => {
  it("stores the zip, opens a labelled issue with the text and a link, and limits an address", async () => {
    const seen = tracker();
    const ip = "198.51.100.71";
    const res = await call(post(form(), ip), RELAY);
    expect(res.status).toBe(201);
    const made = await res.json<{ id: string; issue: number; url: string }>();
    expect(made).toMatchObject({ issue: 42, url: "https://tracker.test/stand-in/reports/issues/42" });

    // The zip is in the store, byte for byte, and only the admin may fetch it.
    const stored = await env.REPORTS.get(`reports/${made.id}.zip`);
    expect(new Uint8Array(await stored!.arrayBuffer())).toEqual(ZIP);
    const link = `${BASE}/v1/admin/reports/${made.id}`;
    expect((await call(req("GET", `/v1/admin/reports/${made.id}`, { ip: null }), RELAY)).status).toBe(401);
    const fetched = await call(req("GET", `/v1/admin/reports/${made.id}`, { ip: null, headers: { Authorization: `Bearer ${ADMIN}` } }), RELAY);
    expect(new Uint8Array(await fetched.arrayBuffer())).toEqual(ZIP);

    // One issue, to the configured repository, as the configured token, labelled by build.
    expect(seen).toHaveLength(1);
    expect(seen[0].url).toBe("https://tracker.test/repos/stand-in/reports/issues");
    expect(seen[0].headers.authorization).toBe("Bearer stand-in-token");
    expect(seen[0].body.title).toBe("Crash on the second mission");
    expect(seen[0].body.labels).toEqual(["bug-report", "build:0.1.0-p27-785c7d49"]);
    const body = seen[0].body.body;
    expect(body).toContain(link);
    expect(body).toContain("`sig2scn1`");
    // The player's text sits inside a fence longer than any run in it, so it cannot become markup.
    expect(body).toContain("````text\nIt froze when the dropship landed.\n```\nnot markup\n```\n@someone\n````");

    // The address's allowance: LIMITS.reportsPerWindow in all, then a refusal that says when to come back.
    for (let n = 1; n < LIMITS.reportsPerWindow; n++) expect((await call(post(form(), ip), RELAY)).status).toBe(201);
    const refused = await call(post(form(), ip), RELAY);
    expect([refused.status, await errorCode(refused)]).toEqual([429, "rate_limited"]);
    expect(Number(refused.headers.get("Retry-After"))).toBeGreaterThan(3000);
    expect(seen).toHaveLength(LIMITS.reportsPerWindow);
    // Another address is not held up by it.
    expect((await call(post(form(), "198.51.100.72"), RELAY)).status).toBe(201);
  });

  it("refuses an oversize, malformed or incomplete post, and does nothing while unconfigured", async () => {
    const seen = tracker();
    const ip = "198.51.100.73";
    const code = async (r: Request, over = RELAY) => {
      const res = await call(r, over);
      return [res.status, await errorCode(res)];
    };
    expect(await code(post(form({ zip: new Uint8Array(LIMITS.reportZipBytes + 1).fill(0x50) }), ip))).toEqual([413, "body_too_large"]);
    expect(await code(post(form({ zip: new Uint8Array(LIMITS.reportBodyBytes + 10).fill(0x50) }), ip))).toEqual([413, "body_too_large"]);
    expect(await code(post("{}", ip, { "Content-Type": "application/json" }))).toEqual([400, "bad_form"]);
    expect(await code(post("not a form", ip, { "Content-Type": "multipart/form-data; boundary=zz" }))).toEqual([400, "bad_form"]);
    expect(await code(post(form({ zip: null }), ip))).toEqual([400, "invalid_field"]);
    expect(await code(post(form({ zip: new Uint8Array([1, 2, 3, 4, 5]) }), ip))).toEqual([400, "invalid_field"]);
    expect(await code(post(form({ title: "x".repeat(LIMITS.reportTitleMaxChars + 1) }), ip))).toEqual([400, "invalid_field"]);
    expect(await code(post(form({ title: "two\nlines" }), ip))).toEqual([400, "invalid_field"]);
    expect(await code(post(form({ text: "x".repeat(LIMITS.reportTextMaxChars + 1) }), ip))).toEqual([400, "invalid_field"]);
    expect(await code(post(form({ build: "a b" }), ip))).toEqual([400, "invalid_field"]);
    expect(await code(post(form({ extra: "?" }), ip))).toEqual([400, "unknown_field"]);
    expect(await code(post(form(), ip), { ...RELAY, GITHUB_TOKEN: undefined } as Partial<Env>)).toEqual([404, "not_found"]);
    expect(await code(post(form(), ip), { ...RELAY, REPORT_REPO: "" })).toEqual([404, "not_found"]);
    expect(await code(new Request(`${BASE}/v1/reports`, { method: "GET" }), RELAY)).toEqual([405, "method_not_allowed"]);
    // Nothing refused reached the tracker or counted against the address.
    expect(seen).toHaveLength(0);
    expect((await call(post(form(), ip), RELAY)).status).toBe(201);

    // A tracker that fails leaves the zip stored and says so (a 502, never a made-up issue).
    tracker(500);
    const failed = await call(post(form(), "198.51.100.74"), RELAY);
    expect([failed.status, await errorCode(failed)]).toEqual([502, "issue_failed"]);
    // The player is told the developers have it: the words are kept, beside the zip they came with.
    const kept = (await env.REPORTS.list({ prefix: "unopened/" })).objects;
    expect(kept).toHaveLength(1);
    const words = await (await env.REPORTS.get(kept[0].key))!.json<Record<string, string>>();
    expect(words).toMatchObject({ title: "Crash on the second mission", build: "0.1.0-p27-785c7d49", why: "the tracker answered 500" });
    expect(words.text).toContain("It froze when the dropship landed.");
    expect(kept[0].key).toBe(unopenedKey(words.id));
    expect(await env.REPORTS.head(`reports/${words.id}.zip`)).not.toBeNull();
  });
});

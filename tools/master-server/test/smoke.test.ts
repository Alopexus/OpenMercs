// Through the runtime's own entry point with the env wrangler.jsonc gives,
// rather than calling the handler directly: proves the wiring and bindings.

import { exports } from "cloudflare:workers";
import { describe, expect, it } from "vitest";
import * as entry from "../src/index";
import { regBody } from "./helpers";

describe("the deployed shape", () => {
  it("registers and lists through the Worker's real entry point", async () => {
    const info = await exports.default.fetch("https://master.test/v1");
    expect(info.status).toBe(200);

    const reg = await exports.default.fetch("https://master.test/v1/servers", {
      method: "POST",
      headers: { "CF-Connecting-IP": "203.0.113.250", "Content-Type": "application/json" },
      body: JSON.stringify(regBody()),
    });
    expect(reg.status).toBe(201);
    const { id } = await reg.json<{ id: string }>();

    const res = await exports.default.fetch("https://master.test/v1/servers");
    expect(res.status).toBe(200);
    // wrangler.jsonc's LIST_CACHE_SECONDS.
    expect(res.headers.get("Cache-Control")).toBe("public, max-age=5");
    const body = await res.json<{ servers: { id: string }[] }>();
    expect(body.servers.map((s) => s.id)).toContain(id);
  });
});

describe("the main module", () => {
  // workerd takes every named value the main module exports as an
  // entrypoint (a handler object or a class) and refuses to start the
  // Worker otherwise. The Vitest pool does not start it that way, so a
  // `export const` here passed every test while `wrangler dev` (and a
  // deploy) failed: "Incorrect type for map entry 'PROTOCOL_VERSION'".
  it("exports nothing but entrypoints", () => {
    for (const [name, value] of Object.entries(entry)) {
      const ok = name === "default" ? typeof value === "object" : typeof value === "function";
      expect(ok, `${name} is a ${typeof value}`).toBe(true);
    }
  });
});

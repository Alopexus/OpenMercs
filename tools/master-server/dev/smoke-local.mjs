// An end-to-end run of the master server and its report relay on this machine,
// the way the owner can repeat it before deploying: `wrangler dev` in local mode
// (local SQLite, local R2, no account, no login) beside a stand-in for the
// issue tracker. It talks to 127.0.0.1 and nothing else.
//
//   node dev/smoke-local.mjs [workerPort] [trackerPort]      (8791 and 8792)
//   node dev/smoke-local.mjs 8791 8792 -- <program> [argument...]
//
// The second form then runs a program with MERCS_TEST_RELAY naming the worker
// (the launcher's and the client's tests that send a report), and checks that
// each issue it opened holds nothing of this machine's user or name.
//
// What it checks: a free-for-all and a co-op lobby register, the co-op one with
// its lock, and the list shows both and filters by mode; a report posted to the
// relay is stored in R2 and opens one labelled issue at the stand-in; a second
// and third pass, a fourth from the same address is refused; the stored zip is
// fetched with the admin token and refused without it. The credentials below
// stand in for real ones and exist for this run only.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { hostname, tmpdir, userInfo } from "node:os";
import { join } from "node:path";
import { standIn } from "./github-stand-in.mjs";

const split = process.argv.indexOf("--");
const own = process.argv.slice(2, split < 0 ? undefined : split);
const program = split < 0 ? [] : process.argv.slice(split + 1);
const workerPort = Number(own[0] ?? 8791);
const trackerPort = Number(own[1] ?? 8792);
// A store of this run's own, so an earlier run's reports are not counted.
const state = mkdtempSync(join(tmpdir(), "openmercs-smoke-"));
const base = `http://127.0.0.1:${workerPort}`;
const ADMIN = "stand-in-admin-token";

const { server: tracker, recorded } = standIn();
await new Promise((resolve) => tracker.listen(trackerPort, "127.0.0.1", resolve));

const launched = Date.now();
const worker = spawn(
  process.execPath,
  [
    "node_modules/wrangler/bin/wrangler.js",
    "dev",
    "--local",
    "--persist-to",
    state,
    "--ip",
    "127.0.0.1",
    "--port",
    String(workerPort),
    "--var",
    `ADMIN_TOKEN:${ADMIN}`,
    "--var",
    "GITHUB_TOKEN:stand-in-tracker-token",
    "--var",
    "REPORT_REPO:stand-in/reports",
    "--var",
    `GITHUB_API:http://127.0.0.1:${trackerPort}`,
    "--var",
    "LIST_CACHE_SECONDS:0",
  ],
  {
    env: { ...process.env, WRANGLER_SEND_METRICS: "false", CLOUDFLARE_CF_FETCH_ENABLED: "false", CI: "1" },
    stdio: ["ignore", "pipe", "pipe"],
  },
);
let log = "";
worker.stdout.on("data", (d) => (log += d));
worker.stderr.on("data", (d) => (log += d));

function stop() {
  // wrangler starts workerd as a child: end the whole tree.
  if (worker.pid && worker.exitCode === null) {
    if (process.platform === "win32") {
      // Never terminate a recycled PID. Use the launch window and the unique
      // local port as well as the executable and parent.
      const guard = [
        "$ErrorActionPreference='Stop'",
        "$p=Get-CimInstance Win32_Process -Filter 'ProcessId=" + worker.pid + "'",
        "if (!$p) {exit 0}",
        "$t=([DateTimeOffset]$p.CreationDate).ToUnixTimeMilliseconds()",
        "if ($t -lt " + (launched-1000) + " -or $t -gt " + (launched+15000) +
          " -or $p.ParentProcessId -ne " + process.pid + " -or $p.Name -ne 'node.exe'" +
          " -or !$p.CommandLine.Contains('wrangler/bin/wrangler.js')" +
          " -or !$p.CommandLine.Contains('--port " + workerPort + "')) {exit 2}",
        "taskkill /PID " + worker.pid + " /T /F",
        "exit $LASTEXITCODE",
      ].join("; ");
      const stopped = spawnSync("powershell.exe", ["-NoProfile","-Command",guard], {stdio:"inherit"});
      if (stopped.status !== 0) { console.error("Worker cleanup needs review"); failed++; }
    } else {
      worker.kill("SIGTERM");
    }
  }
  tracker.close();
}

let failed = 0;
function check(what, ok, detail = "") {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok ? "" : ` ${detail}`}`);
  if (!ok) failed++;
}

async function up() {
  for (let i = 0; i < 120; i++) {
    try {
      const res = await fetch(`${base}/v1`);
      if (res.ok) return true;
    } catch {
      // not yet
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  return false;
}

function registration(over) {
  return {
    name: "Smoke lobby",
    port: 47100,
    mode: "coop",
    map: "sig2scn1",
    slots: 4,
    rules: "enhanced",
    version: "1.0.0-rc.1-p28-smoke",
    fingerprint: createHash("sha256").update("smoke").digest("hex"),
    players: 1,
    state: "lobby",
    ...over,
  };
}

const json = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

try {
  if (!(await up())) {
    console.log(log.slice(-2000));
    throw new Error("wrangler dev did not come up");
  }
  const info = await (await fetch(`${base}/v1`)).json();
  check("GET /v1 answers", info.service === "openmercs-master", JSON.stringify(info));

  // Co-op lobbies in the list.
  const lobby = await fetch(`${base}/v1/servers`, json(registration({ locked: true })));
  check("a locked co-op lobby registers", lobby.status === 201, String(lobby.status));
  const ffa = await fetch(
    `${base}/v1/servers`,
    json(registration({ mode: "melee", name: "Smoke melee", port: 47200, slots: 8, map: "FRE2" })),
  );
  check("a free-for-all game registers", ffa.status === 201, String(ffa.status));
  const all = await (await fetch(`${base}/v1/servers`)).json();
  const coop = await (await fetch(`${base}/v1/servers?mode=coop`)).json();
  check("the list shows both", all.servers.length === 2, JSON.stringify(all.servers.map((s) => s.mode)));
  check(
    "?mode=coop lists the lobby alone, with its lock",
    coop.servers.length === 1 && coop.servers[0].locked === true && coop.servers[0].players === 1,
    JSON.stringify(coop.servers),
  );
  check("a game with no lock lists as unlocked", all.servers.find((s) => s.mode === "melee")?.locked === false);

  // The relay.
  const zip = Buffer.from([0x50, 0x4b, 0x03, 0x04, 9, 9, 9, 9]);
  const send = () => {
    const form = new FormData();
    form.append("title", "Smoke report");
    form.append("text", "It froze.");
    form.append("build", "1.0.0-rc.1-p28-smoke");
    form.append("scene", "sig2scn1");
    form.append("zip", new Blob([zip], { type: "application/zip" }), "report.zip");
    // An address of its own: the loopback's allowance is the program's.
    return fetch(`${base}/v1/reports`, { method: "POST", body: form, headers: { "CF-Connecting-IP": "203.0.113.9" } });
  };
  const first = await send();
  const made = await first.json();
  check("a report is taken", first.status === 201 && typeof made.id === "string", JSON.stringify(made));
  check(
    "one labelled issue reached the tracker stand-in",
    recorded.length === 1 &&
      recorded[0].repo === "stand-in/reports" &&
      recorded[0].issue.labels.includes("build:1.0.0-rc.1-p28-smoke") &&
      recorded[0].issue.body.includes(`/v1/admin/reports/${made.id}`),
    JSON.stringify(recorded),
  );
  await send();
  await send();
  const fourth = await send();
  check("a fourth from one address is refused", fourth.status === 429, String(fourth.status));
  const bare = await fetch(`${base}/v1/admin/reports/${made.id}`);
  check("the stored zip is refused without the admin token", bare.status === 401, String(bare.status));
  const stored = await fetch(`${base}/v1/admin/reports/${made.id}`, { headers: { Authorization: `Bearer ${ADMIN}` } });
  check(
    "the stored zip comes back byte for byte with it",
    stored.status === 200 && Buffer.from(await stored.arrayBuffer()).equals(zip),
    String(stored.status),
  );

  if (program.length > 0) {
    const before = recorded.length;
    // The stand-in answers from this process, so the program must not block it.
    const code = await new Promise((resolve) => {
      spawn(program[0], program.slice(1), { stdio: "inherit", env: { ...process.env, MERCS_TEST_RELAY: base } })
        .on("error", (err) => resolve(String(err)))
        .on("exit", resolve);
    });
    check("the program ran", code === 0, String(code));
    const issues = recorded.slice(before).map((r) => r.issue);
    check("it opened an issue", issues.length > 0);
    for (const issue of issues) {
      const said = JSON.stringify(issue);
      const names = [userInfo().username, hostname()].filter((n) => said.toLowerCase().includes(n.toLowerCase()));
      check("an issue names nobody", names.length === 0 && issue.body.includes("<user>") && issue.body.includes("<email>"), said);
      const id = /\/v1\/admin\/reports\/([0-9a-f]{32})/.exec(issue.body)?.[1];
      const zip = await fetch(`${base}/v1/admin/reports/${id}`, { headers: { Authorization: `Bearer ${ADMIN}` } });
      check("its zip is the developers' alone", zip.status === 200 && (await fetch(`${base}/v1/admin/reports/${id}`)).status === 401);
      console.log(`\n--- ${issue.title}\n${issue.body}\n--- ${issue.labels.join(", ")}\n`);
    }
  }
} catch (err) {
  console.log(String(err));
  failed++;
} finally {
  stop();
  // The worker lets go of its store a moment after it ends.
  for (let left = 20; ; left--) {
    try {
      rmSync(state, { recursive: true, force: true });
      break;
    } catch (err) {
      if (left === 0) {
        console.log(`the run's store is left in ${state}: ${err.code}`);
        break;
      }
      await new Promise((r) => setTimeout(r, 250));
    }
  }
}
console.log(failed === 0 ? "smoke: all passed" : `smoke: ${failed} failed`);
process.exit(failed === 0 ? 0 : 1);

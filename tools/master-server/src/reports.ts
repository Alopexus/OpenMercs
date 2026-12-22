// The bug-report relay (go-live plan, section 16): the game posts a title, the
// player's text, its build, the scene and the scrubbed zip; the relay keeps the
// zip in R2, opens an issue that carries the text and a link to the zip, labels
// it by build and rate-limits by address. The game holds no token: the
// tracker's repository and token are this Worker's configuration (README.md,
// "Reports"), and without them the route answers 404 as if it did not exist.

import { addressKey, parseIp } from "./ip";
import { errorResponse, fail, json, type Outcome } from "./http";
import { LIMITS } from "./limits";
import { randomHex } from "./sign";
import { ID_RE } from "./validate";

export interface ReportEnv {
  REPORTS: R2Bucket;
  /** "owner/name" of the tracker's repository; empty turns the relay off. */
  REPORT_REPO: string;
  /** The tracker's API, `https://api.github.com` unless a test or a stand-in says otherwise. */
  GITHUB_API: string;
  /** The tracker's token: a secret the owner sets; unset turns the relay off. */
  GITHUB_TOKEN?: string;
  ADMIN_TOKEN?: string;
}

export interface Report {
  title: string;
  text: string;
  build: string;
  scene: string;
  zip: Uint8Array;
}

const BUILD_RE = /^[A-Za-z0-9][A-Za-z0-9._+-]{0,31}$/;
const SCENE_RE = /^[A-Za-z0-9][A-Za-z0-9_.-]{0,31}$/;
const FIELDS = ["title", "text", "build", "scene", "zip"];

/** Whether the relay has the two things it needs to open an issue. */
export function relayConfigured(env: ReportEnv): boolean {
  return Boolean(env.GITHUB_TOKEN) && /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(env.REPORT_REPO ?? "");
}

/** Reads a body of at most `max` bytes, without buffering more than that. */
async function readBoundedBytes(request: Request, max: number): Promise<Outcome<Uint8Array>> {
  const declared = request.headers.get("Content-Length");
  if (declared !== null && Number(declared) > max) {
    return fail(413, "body_too_large", `a report may be at most ${max} bytes`);
  }
  if (!request.body) return { ok: true, value: new Uint8Array() };
  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > max) {
      await reader.cancel();
      return fail(413, "body_too_large", `a report may be at most ${max} bytes`);
    }
    chunks.push(value);
  }
  const all = new Uint8Array(total);
  let at = 0;
  for (const c of chunks) {
    all.set(c, at);
    at += c.byteLength;
  }
  return { ok: true, value: all };
}

function invalid(field: string, message: string) {
  return fail(400, "invalid_field", message, { field });
}

/** A line of text with no control characters (the title). */
function oneLine(v: string | File | null, field: string, max: number): Outcome<string> {
  if (typeof v !== "string") return invalid(field, `"${field}" is required`);
  const text = v.trim();
  const chars = Array.from(text).length;
  if (chars < 1 || chars > max || /[\p{C}\p{Zl}\p{Zp}]/u.test(text)) {
    return invalid(field, `"${field}" must be 1 to ${max} printable characters on one line`);
  }
  return { ok: true, value: text };
}

/** Parses and bounds the report's form. Unknown parts are refused, so a typo fails loudly. */
export async function parseReport(request: Request): Promise<Outcome<Report>> {
  const type = request.headers.get("Content-Type") ?? "";
  if (!/^multipart\/form-data;\s*boundary=/i.test(type)) {
    return fail(400, "bad_form", "a report is a multipart/form-data post");
  }
  const body = await readBoundedBytes(request, LIMITS.reportBodyBytes);
  if (!body.ok) return body;
  let form: FormData;
  try {
    form = await new Response(body.value, { headers: { "Content-Type": type } }).formData();
  } catch {
    return fail(400, "bad_form", "the body is not a well-formed multipart form");
  }
  for (const key of form.keys()) {
    if (!FIELDS.includes(key)) return fail(400, "unknown_field", `unknown part "${key}"`, { field: key });
  }
  const title = oneLine(form.get("title"), "title", LIMITS.reportTitleMaxChars);
  if (!title.ok) return title;
  const text = form.get("text");
  if (typeof text !== "string") return invalid("text", `"text" is required (it may be empty)`);
  if (Array.from(text).length > LIMITS.reportTextMaxChars || /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/.test(text)) {
    return invalid("text", `"text" must be at most ${LIMITS.reportTextMaxChars} characters of text`);
  }
  const build = form.get("build");
  if (typeof build !== "string" || !BUILD_RE.test(build)) {
    return invalid("build", `"build" must be a build of up to 32 letters, digits, ".", "_", "+" or "-"`);
  }
  const scene = form.get("scene") ?? "";
  if (typeof scene !== "string" || (scene !== "" && !SCENE_RE.test(scene))) {
    return invalid("scene", `"scene" must be empty or a scene name of up to 32 letters, digits, ".", "_" or "-"`);
  }
  const zip = form.get("zip");
  if (typeof zip === "string" || zip === null) return invalid("zip", `"zip" must be the scrubbed zip as a file part`);
  const bytes = new Uint8Array(await zip.arrayBuffer());
  if (bytes.byteLength > LIMITS.reportZipBytes) {
    return fail(413, "body_too_large", `the zip may be at most ${LIMITS.reportZipBytes} bytes`, { field: "zip" });
  }
  // A zip begins with a local file header ("PK\x03\x04"), or is empty ("PK\x05\x06").
  const magic = bytes.byteLength >= 4 && bytes[0] === 0x50 && bytes[1] === 0x4b && (bytes[2] === 3 || bytes[2] === 5);
  if (!magic) return invalid("zip", `"zip" is not a zip file`);
  return { ok: true, value: { title: title.value, text, build, scene, zip: bytes } };
}

/**
 * The issue's body. The player's text goes inside a code fence longer than any
 * run of backticks in it, so it cannot become markup, a mention or a link; the
 * zip is linked, not attached, and the link needs the project's admin token.
 */
export function issueBody(report: Report, id: string, link: string, receivedAt: string): string {
  const longest = Math.max(0, ...Array.from(report.text.matchAll(/`+/g), (m) => m[0].length));
  const fence = "`".repeat(Math.max(3, longest + 1));
  const lines = [
    `Sent by OpenMercs' REPORT A PROBLEM form (report \`${id}\`, ${receivedAt}).`,
    "",
    `- Build: \`${report.build}\``,
    `- Scene: ${report.scene === "" ? "none" : `\`${report.scene}\``}`,
    `- Scrubbed zip: ${link} (${report.zip.byteLength} bytes; only the developers can open it)`,
    "",
    "The player wrote:",
    "",
    fence + "text",
    report.text === "" ? "(nothing)" : report.text,
    fence,
  ];
  return lines.join("\n");
}

/** What the tracker was asked and what it said. */
export interface IssueOpened {
  number: number;
  url: string;
}

/** Opens the issue. `fetcher` is the global fetch; a test hands a double. */
export async function openIssue(
  env: ReportEnv,
  report: Report,
  body: string,
  fetcher: typeof fetch,
): Promise<Outcome<IssueOpened>> {
  const api = (env.GITHUB_API || "https://api.github.com").replace(/\/+$/, "");
  let res: Response;
  try {
    res = await fetcher(`${api}/repos/${env.REPORT_REPO}/issues`, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${env.GITHUB_TOKEN}`,
        Accept: "application/vnd.github+json",
        "Content-Type": "application/json",
        "User-Agent": "openmercs-report-relay",
        "X-GitHub-Api-Version": "2022-11-28",
      },
      body: JSON.stringify({
        title: report.title,
        body,
        labels: ["bug-report", `build:${report.build}`.slice(0, 50)],
      }),
    });
  } catch (err) {
    return fail(502, "issue_failed", `the tracker could not be reached: ${String(err)}`);
  }
  if (res.status !== 201) {
    return fail(502, "issue_failed", `the tracker answered ${res.status}`);
  }
  const made = await res.json<{ number?: unknown; html_url?: unknown }>().catch(() => ({}) as Record<string, unknown>);
  if (typeof made.number !== "number" || typeof made.html_url !== "string") {
    return fail(502, "issue_failed", "the tracker's answer carried no issue");
  }
  return { ok: true, value: { number: made.number, url: made.html_url } };
}

/**
 * `POST /v1/reports`. `reserve` counts the report against the caller's
 * address (the registry's); everything else is this module's.
 */
export async function takeReport(
  request: Request,
  env: ReportEnv,
  reserve: (key: string) => Promise<Outcome<{ used: number }>>,
  fetcher: typeof fetch,
): Promise<Response> {
  if (!relayConfigured(env)) {
    return errorResponse({ status: 404, code: "not_found", message: "no such route or server" });
  }
  const header = request.headers.get("CF-Connecting-IP");
  const ip = header === null ? null : parseIp(header.trim());
  if (!ip) return errorResponse({ status: 400, code: "no_client_address", message: "the request carries no usable CF-Connecting-IP" });
  const parsed = await parseReport(request);
  if (!parsed.ok) return errorResponse(parsed.error);
  const allowed = await reserve(addressKey(ip));
  if (!allowed.ok) return errorResponse(allowed.error);

  const report = parsed.value;
  const id = randomHex(16);
  const receivedAt = new Date().toISOString();
  await env.REPORTS.put(`reports/${id}.zip`, report.zip, {
    httpMetadata: { contentType: "application/zip" },
    customMetadata: { build: report.build, scene: report.scene, title: report.title.slice(0, 120), at: receivedAt },
  });
  const link = `${new URL(request.url).origin}/v1/admin/reports/${id}`;
  const issue = await openIssue(env, report, issueBody(report, id, link, receivedAt), fetcher);
  if (!issue.ok) {
    const { zip: _, ...words } = report;
    await env.REPORTS.put(unopenedKey(id), JSON.stringify({ ...words, id, at: receivedAt, why: issue.error.message, zip: link }, null, 2), {
      httpMetadata: { contentType: "application/json" },
    });
    return errorResponse(issue.error);
  }
  return json({ id, issue: issue.value.number, url: issue.value.url }, 201);
}

/** Where a report's words are kept when the tracker took no issue, so that they are not lost with it. */
export function unopenedKey(id: string): string {
  return `unopened/${id}.json`;
}

/** `GET /v1/admin/reports/{id}`: the stored zip, for the project's own eyes (the caller has checked the token). */
export async function sendReportZip(env: ReportEnv, id: string): Promise<Response> {
  if (!ID_RE.test(id)) return errorResponse({ status: 404, code: "not_found", message: "no such route or server" });
  const object = await env.REPORTS.get(`reports/${id}.zip`);
  if (!object) return errorResponse({ status: 404, code: "not_found", message: "no such route or server" });
  return new Response(object.body, {
    headers: { "Content-Type": "application/zip", "Content-Disposition": `attachment; filename="report-${id}.zip"` },
  });
}

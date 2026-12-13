// JSON responses, the error shape and bounded body reading.

export interface ApiError {
  status: number;
  code: string;
  message: string;
  field?: string;
  /** Seconds, sent as Retry-After. */
  retryAfter?: number;
}

export type Outcome<T> = { ok: true; value: T } | { ok: false; error: ApiError };

export function fail(status: number, code: string, message: string, extra: Partial<ApiError> = {}): {
  ok: false;
  error: ApiError;
} {
  return { ok: false, error: { status, code, message, ...extra } };
}

export function json(body: unknown, status = 200, headers: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", ...headers },
  });
}

export function errorResponse(error: ApiError): Response {
  const headers: Record<string, string> = {};
  if (error.retryAfter !== undefined) headers["Retry-After"] = String(Math.max(1, Math.ceil(error.retryAfter)));
  const body: Record<string, unknown> = { code: error.code, message: error.message };
  if (error.field !== undefined) body.field = error.field;
  return json({ error: body }, error.status, headers);
}

/** Reads a body of at most `max` bytes as UTF-8, without buffering more than that. */
export async function readBoundedText(request: Request, max: number): Promise<Outcome<string>> {
  const declared = request.headers.get("Content-Length");
  if (declared !== null && Number(declared) > max) {
    return fail(413, "body_too_large", `the body may be at most ${max} bytes`);
  }
  if (!request.body) return { ok: true, value: "" };
  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > max) {
      await reader.cancel();
      return fail(413, "body_too_large", `the body may be at most ${max} bytes`);
    }
    chunks.push(value);
  }
  const all = new Uint8Array(total);
  let at = 0;
  for (const c of chunks) {
    all.set(c, at);
    at += c.byteLength;
  }
  try {
    return { ok: true, value: new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(all) };
  } catch {
    return fail(400, "bad_json", "the body is not UTF-8");
  }
}

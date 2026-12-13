// The request signature a registered server puts on its heartbeats, its
// removal and its rendezvous socket. PROTOCOL.md, "Signing", is the contract.
//
//   string to sign = "OPENMERCS-MASTER-1\n" + METHOD + "\n" + path + "\n"
//                    + timestamp + "\n" + hex(SHA-256(body))
//   signature      = hex(HMAC-SHA-256(key = the secret's 32 bytes, string to sign))

export const SIGNATURE_SCHEME = "OPENMERCS-MASTER-1";
export const TIMESTAMP_HEADER = "X-Mercs-Timestamp";
export const SIGNATURE_HEADER = "X-Mercs-Signature";

const encoder = new TextEncoder();

export function toHex(bytes: ArrayBuffer | Uint8Array): string {
  const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  let out = "";
  for (const b of view) out += b.toString(16).padStart(2, "0");
  return out;
}

export function fromHex(hex: string): Uint8Array | null {
  if (hex.length % 2 !== 0 || !/^[0-9a-f]*$/.test(hex)) return null;
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return out;
}

export function randomHex(bytes: number): string {
  return toHex(crypto.getRandomValues(new Uint8Array(bytes)));
}

export async function stringToSign(
  method: string,
  path: string,
  timestamp: string,
  body: string,
): Promise<string> {
  const bodyHash = toHex(await crypto.subtle.digest("SHA-256", encoder.encode(body)));
  return `${SIGNATURE_SCHEME}\n${method}\n${path}\n${timestamp}\n${bodyHash}`;
}

async function hmacKey(secretHex: string, usage: "sign" | "verify"): Promise<CryptoKey | null> {
  const raw = fromHex(secretHex);
  if (!raw || raw.length !== 32) return null;
  return crypto.subtle.importKey("raw", raw, { name: "HMAC", hash: "SHA-256" }, false, [usage]);
}

/** Signs a request; the tests and any JavaScript tool use this. */
export async function sign(
  secretHex: string,
  method: string,
  path: string,
  timestamp: string,
  body: string,
): Promise<string> {
  const key = await hmacKey(secretHex, "sign");
  if (!key) throw new Error("the secret must be 64 hex digits");
  const mac = await crypto.subtle.sign("HMAC", key, encoder.encode(await stringToSign(method, path, timestamp, body)));
  return toHex(mac);
}

/** Checks a signature in constant time (HMAC verify). */
export async function verify(
  secretHex: string,
  signatureHex: string,
  method: string,
  path: string,
  timestamp: string,
  body: string,
): Promise<boolean> {
  const sig = fromHex(signatureHex);
  if (!sig || sig.length !== 32) return false;
  const key = await hmacKey(secretHex, "verify");
  if (!key) return false;
  return crypto.subtle.verify("HMAC", key, sig, encoder.encode(await stringToSign(method, path, timestamp, body)));
}

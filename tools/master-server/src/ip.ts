// IPv4 and IPv6 addresses: parsing, canonical text, the rate-limit key and
// "address:port" endpoints. No zone ids, no hostnames.

export interface Ip {
  family: 4 | 6;
  bytes: Uint8Array;
}

function parseV4(s: string): Uint8Array | null {
  const parts = s.split(".");
  if (parts.length !== 4) return null;
  const out = new Uint8Array(4);
  for (let i = 0; i < 4; i++) {
    const p = parts[i];
    if (!/^(0|[1-9][0-9]{0,2})$/.test(p)) return null;
    const n = Number(p);
    if (n > 255) return null;
    out[i] = n;
  }
  return out;
}

function parseV6(s: string): Uint8Array | null {
  if (!/^[0-9a-fA-F:.]+$/.test(s)) return null;
  let str = s;
  let tail4: Uint8Array | null = null;
  if (s.includes(".")) {
    const lastColon = s.lastIndexOf(":");
    if (lastColon < 0) return null;
    tail4 = parseV4(s.slice(lastColon + 1));
    if (!tail4) return null;
    str = `${s.slice(0, lastColon + 1)}0:0`;
  }
  const halves = str.split("::");
  if (halves.length > 2) return null;
  const head = halves[0] ? halves[0].split(":") : [];
  const tail = halves.length === 2 && halves[1] ? halves[1].split(":") : [];
  let groups: string[];
  if (halves.length === 1) {
    if (head.length !== 8) return null;
    groups = head;
  } else {
    if (head.length + tail.length > 7) return null;
    groups = [...head, ...new Array<string>(8 - head.length - tail.length).fill("0"), ...tail];
  }
  const out = new Uint8Array(16);
  for (let i = 0; i < 8; i++) {
    const g = groups[i];
    if (!/^[0-9a-fA-F]{1,4}$/.test(g)) return null;
    const n = parseInt(g, 16);
    out[i * 2] = n >> 8;
    out[i * 2 + 1] = n & 0xff;
  }
  if (tail4) out.set(tail4, 12);
  return out;
}

/** Parses an IPv4 or IPv6 address. An IPv4-mapped IPv6 address is IPv4. */
export function parseIp(s: string): Ip | null {
  if (s.length === 0 || s.length > 45) return null;
  const v4 = parseV4(s);
  if (v4) return { family: 4, bytes: v4 };
  const v6 = parseV6(s);
  if (!v6) return null;
  const mapped = v6.slice(0, 10).every((b) => b === 0) && v6[10] === 0xff && v6[11] === 0xff;
  if (mapped) return { family: 4, bytes: v6.slice(12) };
  return { family: 6, bytes: v6 };
}

/** Canonical text: dotted IPv4, or RFC 5952 IPv6 (lower case, longest zero run compressed). */
export function formatIp(ip: Ip): string {
  if (ip.family === 4) return Array.from(ip.bytes).join(".");
  const groups: number[] = [];
  for (let i = 0; i < 8; i++) groups.push((ip.bytes[i * 2] << 8) | ip.bytes[i * 2 + 1]);
  let bestStart = -1;
  let bestLen = 0;
  for (let i = 0; i < 8; ) {
    if (groups[i] !== 0) {
      i++;
      continue;
    }
    let j = i;
    while (j < 8 && groups[j] === 0) j++;
    if (j - i > bestLen) {
      bestStart = i;
      bestLen = j - i;
    }
    i = j;
  }
  const hex = groups.map((g) => g.toString(16));
  if (bestLen < 2) return hex.join(":");
  const left = hex.slice(0, bestStart).join(":");
  const right = hex.slice(bestStart + bestLen).join(":");
  return `${left}::${right}`;
}

/**
 * The key rate limits, caps and address bans count by: the IPv4 address
 * itself, or the /64 an IPv6 address sits in (one home's IPv6 allocation is a
 * /64 or larger, and a host picks any address inside it).
 */
export function addressKey(ip: Ip): string {
  if (ip.family === 4) return formatIp(ip);
  const net = new Uint8Array(16);
  net.set(ip.bytes.slice(0, 8));
  return `${formatIp({ family: 6, bytes: net })}/64`;
}

export function sameIp(a: Ip, b: Ip): boolean {
  return a.family === b.family && a.bytes.every((v, i) => v === b.bytes[i]);
}

export function formatEndpoint(ip: Ip, port: number): string {
  return ip.family === 4 ? `${formatIp(ip)}:${port}` : `[${formatIp(ip)}]:${port}`;
}

export function parsePort(s: string): number | null {
  if (!/^[1-9][0-9]{0,4}$/.test(s)) return null;
  const n = Number(s);
  return n <= 65535 ? n : null;
}

/** Parses "a.b.c.d:port" or "[v6]:port". */
export function parseEndpoint(s: string): { ip: Ip; port: number } | null {
  if (s.length > 64) return null;
  let host: string;
  let portText: string;
  if (s.startsWith("[")) {
    const close = s.indexOf("]:");
    if (close < 0) return null;
    host = s.slice(1, close);
    portText = s.slice(close + 2);
    const ip = parseIp(host);
    if (!ip || ip.family !== 6) return null;
    const port = parsePort(portText);
    return port === null ? null : { ip, port };
  }
  const colon = s.indexOf(":");
  if (colon < 0 || colon !== s.lastIndexOf(":")) return null;
  host = s.slice(0, colon);
  portText = s.slice(colon + 1);
  const v4 = parseV4(host);
  const port = parsePort(portText);
  if (!v4 || port === null) return null;
  return { ip: { family: 4, bytes: v4 }, port };
}

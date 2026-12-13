// The Mech IK lab's server: the page and its module from tools/ik-lab/,
// /archive/MW2.PRJ from the archive (read, never copied), and /remake/ from
// assets/remake/. Localhost only.
//
//   node tools/ik-lab/serve.mjs [--port 8737]
//
// MERCS_PRJ names another archive; MERCS_REMAKE another package folder.
//
// **The remote** (/control, for the agent tuning with the owner; remote.mjs
// drives it): the page listens on /control/events and applies what is
// posted to /control (settings, tuning, actions); it posts its readouts to
// /control/state every quarter second and a still of the view to
// /control/snapshot when asked. A request from another origin is refused.

import http from 'node:http';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..');
const archive =
  process.env.MERCS_PRJ ??
  path.join(root, 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ');
const remake = process.env.MERCS_REMAKE ?? path.join(root, 'assets', 'remake');
const portAt = process.argv.indexOf('--port');
const port = portAt > 0 ? Number(process.argv[portAt + 1]) : 8737;

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.png': 'image/png',
  '.glb': 'model/gltf-binary',
  '.css': 'text/css; charset=utf-8',
  '.md': 'text/plain; charset=utf-8',
};

// A path under `base`, or null where the request would leave it.
function under(base, rest) {
  const decoded = decodeURIComponent(rest);
  if (decoded.includes('\0')) return null;
  const full = path.resolve(base, '.' + path.posix.normalize('/' + decoded));
  const rel = path.relative(base, full);
  if (rel.startsWith('..') || path.isAbsolute(rel)) return null;
  return full;
}

async function send(res, file, head) {
  let info;
  try {
    info = await stat(file);
  } catch {
    res.writeHead(404, { 'content-type': 'text/plain' }).end('not found');
    return;
  }
  if (!info.isFile()) {
    res.writeHead(404, { 'content-type': 'text/plain' }).end('not found');
    return;
  }
  res.writeHead(200, {
    'content-type': TYPES[path.extname(file).toLowerCase()] ?? 'application/octet-stream',
    'content-length': info.size,
    'cache-control': 'no-store',
  });
  if (head) {
    res.end();
    return;
  }
  createReadStream(file).pipe(res);
}

// ------------------------------------------------------------------ remote

const listeners = new Set();
let state = null;
let still = null;
const stillWaiters = [];

function broadcast(command) {
  const line = `data: ${JSON.stringify(command)}\n\n`;
  for (const res of listeners) res.write(line);
  return listeners.size;
}

function body(req, limit) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let size = 0;
    req.on('data', (c) => {
      size += c.length;
      if (size > limit) {
        reject(new Error('too large'));
        req.destroy();
      } else chunks.push(c);
    });
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

const json = (res, code, value) =>
  res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' })
    .end(JSON.stringify(value));

async function control(req, res, p, url) {
  // A page from another origin may not drive the lab: a browser sends its
  // Origin, and a JSON or PNG body needs a preflight this server never
  // answers. curl sends none.
  const origin = req.headers.origin;
  if (origin && origin !== `http://127.0.0.1:${port}` && origin !== `http://localhost:${port}`) {
    res.writeHead(403).end();
    return;
  }
  const type = req.headers['content-type'] ?? '';
  if (p === '/control/events' && req.method === 'GET') {
    res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store', connection: 'keep-alive' });
    res.write(': the ik lab remote\n\n');
    listeners.add(res);
    const ping = setInterval(() => res.write(': ping\n\n'), 15000);
    req.on('close', () => {
      clearInterval(ping);
      listeners.delete(res);
    });
    return;
  }
  if (p === '/control' && req.method === 'POST') {
    if (!type.startsWith('application/json')) return json(res, 415, { error: 'send JSON' });
    const command = JSON.parse((await body(req, 1 << 16)).toString('utf8'));
    return json(res, 200, { pages: broadcast(command) });
  }
  if (p === '/control/state' && req.method === 'POST') {
    if (!type.startsWith('application/json')) return json(res, 415, { error: 'send JSON' });
    state = { received: Date.now(), ...JSON.parse((await body(req, 1 << 20)).toString('utf8')) };
    return json(res, 200, { ok: true });
  }
  if (p === '/control/state' && req.method === 'GET') {
    if (!state) return json(res, 404, { error: 'no page has reported yet', pages: listeners.size });
    return json(res, 200, { age_ms: Date.now() - state.received, pages: listeners.size, ...state });
  }
  if (p === '/control/snapshot' && req.method === 'POST') {
    if (type !== 'image/png') return json(res, 415, { error: 'send a PNG' });
    still = await body(req, 64 << 20);
    for (const w of stillWaiters.splice(0)) w();
    return json(res, 200, { ok: true });
  }
  if (p === '/control/snapshot.png' && req.method === 'GET') {
    // ?fresh asks the page for a new still and waits up to 5 s for it.
    if (url.searchParams.has('fresh')) {
      if (!broadcast({ action: 'snapshot' })) return json(res, 503, { error: 'no page is listening' });
      const arrived = await new Promise((resolve) => {
        const timer = setTimeout(() => resolve(false), 5000);
        stillWaiters.push(() => {
          clearTimeout(timer);
          resolve(true);
        });
      });
      if (!arrived) return json(res, 504, { error: 'the page sent no still' });
    }
    if (!still) return json(res, 404, { error: 'no still yet' });
    res.writeHead(200, { 'content-type': 'image/png', 'content-length': still.length, 'cache-control': 'no-store' });
    res.end(still);
    return;
  }
  res.writeHead(405).end();
}

// ------------------------------------------------------------------ server

const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://localhost');
  if (url.pathname === '/control' || url.pathname.startsWith('/control/')) {
    control(req, res, url.pathname, url).catch((e) => {
      if (!res.headersSent) json(res, 400, { error: e.message });
      else res.destroy();
    });
    return;
  }
  if (req.method !== 'GET' && req.method !== 'HEAD') {
    res.writeHead(405).end();
    return;
  }
  const head = req.method === 'HEAD';
  const p = url.pathname;
  let file;
  if (p === '/archive/MW2.PRJ') file = archive;
  else if (p.startsWith('/remake/')) file = under(remake, p.slice('/remake/'.length));
  else file = under(here, p === '/' ? 'index.html' : p.slice(1));
  if (!file) {
    res.writeHead(403).end();
    return;
  }
  send(res, file, head).catch(() => res.destroy());
});

server.listen(port, '127.0.0.1', () => {
  console.log(`ik lab: http://127.0.0.1:${port}/`);
  console.log(`  archive ${archive}`);
  console.log(`  remake  ${remake}`);
  console.log(`  remote  /control (node tools/ik-lab/remote.mjs)`);
});

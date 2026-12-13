// The Mech IK lab's remote: drive the open page through serve.mjs's
// /control, as the agent tuning with the owner does.
//
//   node tools/ik-lab/remote.mjs bob=0.5 stride=0.8      # tuning fields
//   node tools/ik-lab/remote.mjs chassis=commando ground=hill throttle=0.5
//   node tools/ik-lab/remote.mjs bench                   # an action
//   node tools/ik-lab/remote.mjs state [--json]          # the readouts
//   node tools/ik-lab/remote.mjs snap out.png            # a still of the view
//
// `name=value` sets a `Tuning` field where it names one and a page setting
// (the `ui` object in lab.js) otherwise. A bare word is an action: reset,
// bench, stop, defaults (the game's tuning), step (with frames=N), reload
// (after a rebuild; the settings survive). Several go in one command,
// applied together. --port picks another port.

import { writeFile } from 'node:fs/promises';

const args = process.argv.slice(2);
const portAt = args.indexOf('--port');
const port = portAt >= 0 ? Number(args.splice(portAt, 2)[1]) : 8737;
const base = `http://127.0.0.1:${port}`;

async function state() {
  const res = await fetch(`${base}/control/state`);
  const text = await res.text();
  let value;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Error('the server has no remote: restart serve.mjs and reload the page');
  }
  if (!res.ok) throw new Error(value.error ?? res.status);
  return value;
}

const fmt = (v, d = 1) => (typeof v === 'number' && Number.isFinite(v) ? v.toFixed(d) : String(v ?? '-'));

function summary(s) {
  const r = s.readouts;
  const changed = Object.entries(s.tuning).filter(([k, v]) => Math.fround(v) !== Math.fround(s.defaults[k]));
  const u = s.ui;
  const lines = [
    `${r.chassis}${r.remade ? ' (remade)' : ''}, ${u.ground}, t ${fmt(s.time, 1)} s, reported ${s.age_ms} ms ago` +
      `${u.paused ? ', paused' : ''}; program ${r.program}`,
    `drive: throttle ${u.throttle}, turn ${u.turn}, speed ${fmt(r.speed, 0)} u/s, ramp ${fmt(r.ramp, 2)}, ` +
      `run share ${fmt(r.run_share, 2)}; going ${fmt(r.along, 0)} along, ${fmt(r.drift, 0)} across (lag ${u.lag} s)`,
    `cadence ${fmt(r.cadence, 2)} steps/s, speed/cycles ${fmt(r.speed_over_cycles, 0)}, pelvis ${fmt(r.pelvis_above, 0)} ` +
      `(ghost ${fmt(r.ghost_pelvis_above, 0)}, ${r.ghost_gait}), phase ${fmt(r.phase, 3)}${r.settled ? ' settled' : ''}`,
    'foot   state   slide  gap    slide max  buried max  hang max  stance  stride  ghost gap',
    ...r.feet.map(
      (f, l) =>
        `${l ? 'right' : 'left '}  ${f.down ? 'stance' : 'swing '}${f.clamped ? '*' : ' '} ${fmt(f.slide).padStart(5)}  ` +
        `${fmt(f.gap).padStart(5)}  ${fmt(f.slide_max).padStart(9)}  ${fmt(f.buried_max).padStart(10)}  ` +
        `${fmt(f.hanging_max).padStart(8)}  ${fmt(f.stance_share, 2).padStart(6)}  ${fmt(f.stride, 0).padStart(6)}  ` +
        `${fmt(f.ghost_gap).padStart(9)}`,
    ),
    `tuning changed: ${changed.length ? changed.map(([k, v]) => `${k}=${v}`).join(' ') : 'none (the game defaults)'}`,
  ];
  return lines.join('\n');
}

async function main() {
  if (args[0] === 'state') {
    const s = await state();
    console.log(args.includes('--json') ? JSON.stringify(s, null, 2) : summary(s));
    return;
  }
  if (args[0] === 'snap') {
    const out = args[1] ?? 'ik-lab-still.png';
    const res = await fetch(`${base}/control/snapshot.png?fresh`);
    if (!res.ok) throw new Error((await res.json()).error ?? res.status);
    await writeFile(out, Buffer.from(await res.arrayBuffer()));
    console.log(out);
    return;
  }
  const s = await state();
  const command = {};
  for (const a of args) {
    const eq = a.indexOf('=');
    if (eq < 0) {
      if (command.action) throw new Error(`one action a command: ${command.action} and ${a}`);
      command.action = a;
      continue;
    }
    const k = a.slice(0, eq);
    const v = a.slice(eq + 1);
    if (k === 'frames') command.frames = Number(v);
    else if (k in s.tuning) (command.tuning ??= {})[k] = Number(v);
    else if (k in s.ui) (command.ui ??= {})[k] = v;
    else throw new Error(`${k} is neither a tuning field nor a setting`);
  }
  const res = await fetch(`${base}/control`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(command),
  });
  const said = await res.json();
  if (!res.ok) throw new Error(said.error ?? res.status);
  if (!said.pages) throw new Error('no page is listening: open or reload the lab');
  console.log(`sent to ${said.pages} page${said.pages > 1 ? 's' : ''}: ${JSON.stringify(command)}`);
}

main().catch((e) => {
  console.error(`remote: ${e.message}`);
  // Not process.exit: on Windows it can abort while fetch's socket closes.
  process.exitCode = 1;
});

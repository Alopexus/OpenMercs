// **The planted walk under an erratic throttle**: seeded schedules of
// throttle settings held 0.1 to 2 s (forward and reverse, sudden flips),
// through the lab's throttle ramp (0.6 a second) and a near-instant one (4),
// on the remade Mechs, 30 s each. Every frame where a foot snaps rather than
// being solved is flagged: a planted foot that moves, a kick (the sole's
// acceleration) on landing, lift-off, in the stance or the swing, a heading
// that jumps, a planted sole buried or hanging. The limits are the walk's own
// range at steady speeds (a creep to a full run, forward and reverse), well
// past it, with floors.
//
//   node tools/ik-lab/stress.mjs [chassis,...] [--seeds N] [--rates 0.6,4] [--tuning '{...}'] [--turn 90] [--lag 0.5] [--top 1200|stock]
//
// --turn holds a turn through every schedule, degrees a second (the
// simulation's for a held A or D is 90); --lag drives them as the simulation
// does (its speed ramp, seconds: the velocity trails a turning heading); the
// limits stay the straight walk's, driven along the heading. --top is the
// full throttle's speed (1,200 by default, every chassis alike; `stock`,
// each chassis's own, its movement times 300).
//
// MERCS_PRJ names the archive; the remade packages come from assets/remake.

import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const arg = (k, d) => {
  const i = process.argv.indexOf(k);
  return i > 0 ? process.argv[i + 1] : d;
};
const names = (process.argv[2] && !process.argv[2].startsWith('--') ? process.argv[2] : 'catapult,timbrwlf,commando').split(',');
const seeds = Number(arg('--seeds', 6));
const rates = arg('--rates', '0.6,4').split(',').map(Number);
const turnRate = Number(arg('--turn', 0));
const lag = Number(arg('--lag', 0));
const extra = JSON.parse(arg('--tuning', '{}'));
const here = path.join(repo, 'tools', 'ik-lab');
const { instantiate } = await import(pathToFileURL(path.join(here, 'lab-api.js')).href);
const lab = await instantiate(await readFile(process.env.IK_LAB_WASM ?? path.join(here, 'pkg', 'ik_lab.wasm')));
const prj = process.env.MERCS_PRJ ?? path.join(repo, 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ');
lab.loadArchive(await readFile(prj), names, false);
const fields = Object.fromEntries(lab.tuningFields().map((f) => [f.name, f.default]));
const DT = Math.fround(1 / 60);
const TOP = arg('--top', '1200');
const REVERSE = 0.5;

function rng(seed) {
  let s = seed >>> 0 || 1;
  return () => {
    s ^= s << 13; s >>>= 0; s ^= s >> 17; s ^= s << 5; s >>>= 0;
    return s / 4294967296;
  };
}

// A schedule: [seconds, throttle] pairs, 30 s long.
function schedule(seed) {
  const r = rng(seed);
  const out = [];
  let t = 0;
  while (t < 30) {
    const hold = 0.1 + r() * 1.9;
    const kind = r();
    const throttle = kind < 0.2 ? -(0.3 + r() * 0.7) : kind < 0.3 ? 0 : kind < 0.45 ? 1 : r() * 2 - 1;
    out.push([hold, Math.max(-1, Math.min(1, throttle))]);
    t += hold;
  }
  return out;
}

async function run(name, plan, rate, tuning, turn = 0, lagged = 0) {
  const info = lab.select(name);
  const top = TOP === 'stock' ? info.stock_speed : Number(TOP);
  const dir = path.join(repo, 'assets', 'remake', name);
  lab.remade(await readFile(path.join(dir, 'remake.json')), await readFile(path.join(dir, 'model.glb')));
  lab.useRemade(true);
  lab.setTuning({ ...fields, ...tuning });
  lab.reset(); lab.setOptions({ liftOrigin: true, ghostOffset: 0 }); lab.setGround(0);
  const frames = [];
  let ramp = 0, k = 0, left = plan[0][0];
  for (let f = 0; f < 30 / DT; f++) {
    left -= DT;
    while (left <= 0 && k < plan.length - 1) { k++; left += plan[k][0]; }
    const demand = plan[k][1];
    const most = rate * DT;
    ramp += Math.max(-most, Math.min(most, demand - ramp));
    const speed = Math.fround(ramp >= 0 ? ramp * top : ramp * top * REVERSE);
    const share = lab.runShare(Math.max(0, ramp));
    const r = lab.step(DT, speed, turn, share, ramp, lagged);
    frames.push({ t: f * DT, demand, ramp, speed, r });
  }
  return { info, frames };
}

// The measures a frame gives, per foot.
function measures(frames) {
  const out = [];
  for (let f = 2; f < frames.length; f++) {
    const [a, b, c] = [frames[f - 2].r, frames[f - 1].r, frames[f].r];
    for (let l = 0; l < 2; l++) {
      const [x0, x1, x2] = [a.feet[l], b.feet[l], c.feet[l]];
      const d = (p, q) => Math.hypot(p.sole[0] - q.sole[0], p.sole[1] - q.sole[1], p.sole[2] - q.sole[2]);
      const acc = Math.hypot(
        x2.sole[0] - 2 * x1.sole[0] + x0.sole[0],
        x2.sole[1] - 2 * x1.sole[1] + x0.sole[1],
        x2.sole[2] - 2 * x1.sole[2] + x0.sole[2],
      );
      let turn = Math.abs(x2.yaw - x1.yaw);
      if (turn > 180) turn = 360 - turn;
      out.push({
        f, l,
        stanceMove: x1.down && x2.down ? d(x2, x1) : 0,
        accel: acc,
        landing: !x1.down && x2.down,
        liftoff: x1.down && !x2.down,
        turn,
        buried: x2.down ? -x2.gap : 0,
        hanging: x2.down ? x2.gap : 0,
        clamped: x2.clamped,
      });
    }
  }
  return out;
}

// The normal range: steady speeds from a creep to a full run, forward and
// reverse, each 8 s, from the second second; straight, so a held --turn is
// counted against the straight walk's range whatever the tuning.
async function baseline(name, tuning) {
  const top = { stanceMove: 0, accel: 0, turn: 0, buried: 0, hanging: 0 };
  for (const th of [0.1, 0.25, 0.5, 0.75, 1, -0.3, -1]) {
    const { frames } = await run(name, [[30, th]], 100, tuning);
    for (const m of measures(frames.slice(120, 600))) {
      for (const k of Object.keys(top)) top[k] = Math.max(top[k], m[k]);
    }
  }
  return top;
}

const tuning = { ...extra };
for (const name of names) {
  const base = await baseline(name, tuning);
  // A flag is well past the steady range, with a floor so a still walk's
  // near-zero range does not flag noise.
  const limit = {
    stanceMove: Math.max(1.5, base.stanceMove * 3),
    accel: Math.max(12, base.accel * 2),
    turn: Math.max(3, base.turn * 3),
    buried: Math.max(8, base.buried * 2),
    hanging: Math.max(8, base.hanging * 2),
  };
  console.log(`\n${name}: steady range ${JSON.stringify(Object.fromEntries(Object.entries(base).map(([k, v]) => [k, +v.toFixed(1)])))}`);
  console.log(`  flags past ${JSON.stringify(Object.fromEntries(Object.entries(limit).map(([k, v]) => [k, +v.toFixed(1)])))}`);
  const counts = {};
  const worst = {};
  for (const rate of rates) {
    for (let seed = 1; seed <= seeds; seed++) {
      const plan = schedule(seed * 7919 + (rate > 1 ? 1 : 0));
      const { frames } = await run(name, plan, rate, tuning, turnRate, lag);
      for (const m of measures(frames)) {
        for (const k of Object.keys(limit)) {
          if (m[k] > limit[k]) {
            const kind = k === 'accel' ? (m.landing ? 'landing kick' : m.liftoff ? 'lift-off kick' : frames[m.f].r.feet[m.l].down ? 'stance kick' : 'swing kick') : k;
            counts[`${kind} @${rate}`] = (counts[`${kind} @${rate}`] ?? 0) + 1;
            const fr = frames[m.f];
            const prev = frames[m.f - 6] ?? fr;
            if (!worst[kind] || m[k] > worst[kind].v) {
              worst[kind] = { v: m[k], rate, seed, t: fr.t, foot: m.l ? 'right' : 'left', demand: fr.demand, ramp: fr.ramp, speed: fr.speed, speedBefore: prev.speed };
            }
          }
        }
      }
    }
  }
  console.log(`  flagged frames: ${Object.keys(counts).length ? JSON.stringify(counts) : 'none'}`);
  for (const [kind, w] of Object.entries(worst)) {
    console.log(`  worst ${kind.padEnd(14)} ${w.v.toFixed(1).padStart(6)}  ramp rate ${w.rate}, seed ${w.seed}, t ${w.t.toFixed(2)} s, ${w.foot}; throttle demand ${w.demand.toFixed(2)}, ramp ${w.ramp.toFixed(2)}, speed ${w.speed.toFixed(0)} (0.1 s before ${w.speedBefore.toFixed(0)})`);
  }
}

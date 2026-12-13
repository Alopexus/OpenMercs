// **The wasm build reproduces the game's numbers.** Loads the lab's module
// and the archive, and drives the Catapult, the Commando, the Timber Wolf
// and the Stormcrow through `corpus_planted_walk.rs`'s `drive`: each case at
// its speed for 8 s, then stopped for 3, at 60 frames a second, the measure
// taken from the second second on. Prints slide, buried and hanging per case
// (and the clamped legs, the plants and the settle) in the native test's
// columns, so the two outputs can be laid side by side.
//
//   node tools/ik-lab/check.mjs [--all] [--remade] [--tuning '{...}']
//
// MERCS_PRJ names the archive (default: ref_env's installed tree). --all
// runs every walking chassis; --remade also walks the five remade packages
// on their own hinges and soles (no native counterpart: a smoke test);
// --tuning changes tuning fields for the run (the native test reads the
// game's defaults only).

import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { instantiate } from './lab-api.js';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..');
const prj =
  process.env.MERCS_PRJ ??
  path.join(root, 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ');
const wasmPath = process.env.IK_LAB_WASM ?? path.join(here, 'pkg', 'ik_lab.wasm');
const all = process.argv.includes('--all');
const remadeToo = process.argv.includes('--remade');

const DT = Math.fround(1 / 60);
const lab = await instantiate(await readFile(wasmPath));
let started = performance.now();
const names = all ? [] : ['catapult', 'commando', 'timbrwlf', 'strmcrow'];
const loaded = lab.loadArchive(await readFile(prj), names, false);
const tuningAt = process.argv.indexOf('--tuning');
if (tuningAt > 0) {
  const fields = Object.fromEntries(lab.tuningFields().map((f) => [f.name, f.default]));
  lab.setTuning({ ...fields, ...JSON.parse(process.argv[tuningAt + 1]) });
}
console.log(
  `archive ${prj}: ${loaded.chassis.length} chassis in ${((performance.now() - started) / 1000).toFixed(1)} s`,
);

// The two halves of a case: the corpus's `drive`.
function drive(speed, run, ground) {
  lab.reset();
  lab.setOptions({ liftOrigin: false, ghostOffset: 0 });
  lab.setGround(ground);
  const moving = Math.trunc(8 / DT);
  const total = moving + Math.trunc(3 / DT);
  let clamped = 0;
  let plants = 0;
  let lastFeet = null;
  let lastMoved = moving;
  let r = null;
  let micros = 0;
  for (let frame = 0; frame < total; frame++) {
    const v = frame < moving ? speed : 0;
    // The corpus measures from frame 60: nothing before it counts.
    if (frame === 60) lab.measureReset();
    r = lab.step(DT, v, 0, run, 0);
    micros += r.solve_us;
    for (const f of r.feet) {
      clamped += f.clamped ? 1 : 0;
      plants += f.plant ? 1 : 0;
    }
    const feet = r.feet.map((f) => f.sole);
    if (frame >= moving && lastFeet) {
      const moved = [0, 1].some((l) =>
        [0, 1, 2].some((a) => Math.abs(Math.fround(lastFeet[l][a] - feet[l][a])) > 0.05),
      );
      if (moved) lastMoved = frame;
    }
    lastFeet = feet;
  }
  const m = r.feet;
  return {
    slide: Math.max(m[0].slide_max, m[1].slide_max),
    buried: Math.max(m[0].buried_max, m[1].buried_max),
    hanging: Math.max(m[0].hanging_max, m[1].hanging_max),
    clamped,
    plants,
    settle: (lastMoved - moving) * DT,
    microsPerFrame: micros / total,
  };
}

const pad = (s, n) => String(s).padEnd(n);
const num = (v, w, d) => v.toFixed(d).padStart(w);
console.log('chassis   case          slide  buried hanging clamped settle plants  us/step');
const run = (name) => {
  const info = lab.select(name);
  const walk = info.walk_speed;
  const cases = [
    ['walk flat', walk, 0, 0],
    ['run flat', walk * 1.6, 1, 0],
    ['reverse flat', -walk * 0.5, 0, 0],
    ['walk ramp', walk, 0, 1],
    ['walk hill', walk, 0, 3],
    ['run hill', walk * 1.6, 1, 3],
  ];
  for (const [label, speed, share, ground] of cases) {
    const m = drive(Math.fround(speed), share, ground);
    console.log(
      `${pad(name, 9)} ${pad(label, 13)} ${num(m.slide, 5, 1)} ${num(m.buried, 7, 1)} ${num(m.hanging, 7, 1)} ${String(m.clamped).padStart(7)} ${num(m.settle, 6, 2)} ${String(m.plants).padStart(6)} ${num(m.microsPerFrame, 9, 1)}`,
    );
  }
  return info;
};

started = performance.now();
for (const name of loaded.chassis) run(name);
console.log(`driven in ${((performance.now() - started) / 1000).toFixed(1)} s`);

if (remadeToo) {
  for (const name of ['catapult', 'commando', 'timbrwlf', 'isjenner', 'panther', 'crab', 'centurio']) {
    const walk = lab.select(name).walk_speed;
    const dir = path.join(root, 'assets', 'remake', name);
    const { info } = lab.remade(
      await readFile(path.join(dir, 'remake.json')),
      await readFile(path.join(dir, 'model.glb')),
    );
    lab.useRemade(true);
    // Its package's own walk over the defaults (the game's), the rest at them.
    const fields = Object.fromEntries(lab.tuningFields().map((f) => [f.name, f.default]));
    lab.setTuning({ ...fields, ...(tuningAt > 0 ? JSON.parse(process.argv[tuningAt + 1]) : {}), ...(info.gait ?? {}) });
    console.log(
      `remade ${name}: ${info.parts} parts, ${info.moved} hinges moved, soles ${info.sole_points.join('/')}`
        + (Object.keys(info.gait ?? {}).length ? `, its own walk ${JSON.stringify(info.gait)}` : ''),
    );
    for (const [label, speed, share, ground] of [
      ['walk flat', walk, 0, 0],
      ['walk hill', walk, 0, 3],
    ]) {
      const m = drive(Math.fround(speed), share, ground);
      console.log(
        `${pad(name + '*', 9)} ${pad(label, 13)} ${num(m.slide, 5, 1)} ${num(m.buried, 7, 1)} ${num(m.hanging, 7, 1)} ${String(m.clamped).padStart(7)} ${num(m.settle, 6, 2)} ${String(m.plants).padStart(6)}`,
      );
    }
  }
}

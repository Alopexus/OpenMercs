// **The planted walk on ramps**: each chassis walked up and down a plane at
// a set angle under the simulation's drive (`wasm/src/drive.rs`), against
// flat ground at the same throttle, on the page's own calls. Per case it
// prints what the walk did over its steady stretch (after a warm-up): the
// horizontal speed the simulation gave it, the cadence (plants a second,
// both feet), the stride (the distance between one foot's plants, across the
// ground and along it), each against flat's, the pelvis over the ground under
// the centre (units and a share of the leg), how far each planted leg
// reached (hip to its end, a share of the leg: the mean and most over the
// stance), the frames a leg was clamped (past its reach or inside its fold),
// and the most a planted sole slid, was buried or hung.
//
//   node tools/ik-lab/ramps.mjs [chassis,...] [--slopes 10,20,30] [--throttles 0.5,1] [--remade] [--pull] [--tuning '{...}']
//   node tools/ik-lab/ramps.mjs commando --come-and-go [--ground hill]   # the bench's ramp, every plant
//
// --come-and-go walks the bench's ramp (up at 1 in 3, 18 degrees, level,
// down; --ground hill: the swell, 29 degrees at its steepest; steps) and
// prints every plant: the time, the ground's slope under the body,
// the stride, the time since that foot's last plant and the pelvis. A
// positive angle in the table is a ramp's steepness: "up" rises along the
// Mech's way, "down" falls. MERCS_PRJ names the archive.

import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const arg = (k, d) => {
  const i = process.argv.indexOf(k);
  return i > 0 ? process.argv[i + 1] : d;
};
const names = (process.argv[2] && !process.argv[2].startsWith('--') ? process.argv[2] : 'commando,timbrwlf').split(',');
const slopes = arg('--slopes', '10,20,30').split(',').map(Number);
const throttles = arg('--throttles', '0.5,1').split(',').map(Number);
const remade = process.argv.includes('--remade');
// --pull: the slope pull (RULE 99, ADR 0174) on the simulation's drive, as
// the game drives since round eleven.
const pull = process.argv.includes('--pull');
const comeAndGo = process.argv.includes('--come-and-go');
const along = arg('--ground', 'ramp');
const extra = JSON.parse(arg('--tuning', '{}'));
const warm = Number(arg('--warm', '3'));
const seconds = Number(arg('--seconds', '6'));
const here = path.join(repo, 'tools', 'ik-lab');
const { instantiate, GROUNDS } = await import(pathToFileURL(path.join(here, 'lab-api.js')).href);
const lab = await instantiate(await readFile(process.env.IK_LAB_WASM ?? path.join(here, 'pkg', 'ik_lab.wasm')));
const prj = process.env.MERCS_PRJ ?? path.join(repo, 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ');
lab.loadArchive(await readFile(prj), names, false);
const fields = Object.fromEntries(lab.tuningFields().map((f) => [f.name, f.default]));
const DT = Math.fround(1 / 60);
const SLOPE = GROUNDS.indexOf('slope');
const ALONG = GROUNDS.indexOf(along);

async function setUp(name, ground) {
  const info = lab.select(name);
  if (remade) {
    const dir = path.join(repo, 'assets', 'remake', name);
    lab.remade(await readFile(path.join(dir, 'remake.json')), await readFile(path.join(dir, 'model.glb')));
    lab.useRemade(true);
  }
  lab.setTuning({ ...fields, ...extra });
  lab.setGround(...ground);
  lab.slopePull(pull);
  lab.setDrive({ simulated: true });
  lab.setOptions({ liftOrigin: true, ghostOffset: 0 });
  lab.reset();
  return info;
}

const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const flatDist = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]);
const mean = (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : NaN);

// One case: `warm` seconds to come up to speed, then `seconds` measured.
function walk(chain, throttle) {
  const frames = Math.round((warm + seconds) / DT);
  const from = Math.round(warm / DT);
  const last = [null, null];
  const strides = [];
  const ground = [];
  let plants = 0;
  let clamped = 0;
  let start = null;
  let end = null;
  const pelvis = [];
  const reach = [];
  let reachMost = 0;
  let r = null;
  for (let k = 0; k < frames; k++) {
    lab.controls(throttle, 0, 'off');
    r = lab.step(DT, 0, 0, 0, 0, 0);
    if (k === from) {
      lab.measureReset();
      start = r.position;
    }
    if (k < from) {
      r.feet.forEach((f, i) => {
        if (f.plant) last[i] = f.sole;
      });
      continue;
    }
    end = r.position;
    pelvis.push(r.pelvis_above);
    r.feet.forEach((f, i) => {
      if (f.clamped) clamped++;
      if (f.down) {
        const c = f.chain;
        const share = dist(c[0], c[c.length - 1]) / chain;
        reach.push(share);
        reachMost = Math.max(reachMost, share);
      }
      if (f.plant) {
        plants++;
        if (last[i]) {
          strides.push(flatDist(f.sole, last[i]));
          ground.push(dist(f.sole, last[i]));
        }
        last[i] = f.sole;
      }
    });
  }
  const m = r.feet;
  return {
    speed: flatDist(end, start) / seconds,
    cadence: plants / seconds,
    stride: mean(strides),
    along: mean(ground),
    pelvis: mean(pelvis),
    reach: mean(reach),
    reachMost,
    clamped: clamped / (2 * (frames - from)),
    slide: Math.max(m[0].slide_max, m[1].slide_max),
    buried: Math.max(m[0].buried_max, m[1].buried_max),
    hanging: Math.max(m[0].hanging_max, m[1].hanging_max),
  };
}

const num = (v, w, d) => (Number.isFinite(v) ? v.toFixed(d) : '-').padStart(w);
const pad = (s, n) => String(s).padEnd(n);

if (comeAndGo) {
  for (const name of names) {
    const info = await setUp(name, [ALONG, 0, 1000]);
    const chain = info.legs[0].chain;
    for (const throttle of throttles) {
      lab.reset();
      console.log(`${name}${remade ? '*' : ''} on the bench's ${along} at throttle ${throttle} (leg ${chain.toFixed(0)})`);
      console.log('    t      z  slope  leg  stride  interval  pelvis  share');
      const last = [null, null];
      // From the second second: the pelvis's least and most over the ground
      // under the centre (a share of the leg), its sharpest jolt (the second
      // difference of its height in the world, a frame), the intervals.
      const shares = [];
      const heights = [];
      const intervals = [];
      let clamped = 0;
      let frames = 0;
      for (let k = 0; k < Math.round(14 / DT); k++) {
        lab.controls(throttle, 0, 'off');
        const r = lab.step(DT, 0, 0, 0, 0, 0);
        const t = k * DT;
        const z = r.position[2];
        if (t >= 2) {
          shares.push(r.pelvis_above / chain);
          heights.push(r.pelvis[1]);
          frames++;
          clamped += r.feet.filter((f) => f.clamped).length;
        }
        const slope = (Math.atan((lab.groundHeight(0, z + 50) - lab.groundHeight(0, z - 50)) / 100) * 180) / Math.PI;
        r.feet.forEach((f, i) => {
          if (!f.plant) return;
          const was = last[i];
          last[i] = { sole: f.sole, t };
          if (!was || t < 1) return;
          if (t >= 2) intervals.push(t - was.t);
          console.log(
            `${num(t, 5, 2)} ${num(z, 6, 0)} ${num(slope, 6, 1)} ${String(i).padStart(4)} ${num(flatDist(f.sole, was.sole), 7, 0)} ${num(t - was.t, 9, 2)} ${num(r.pelvis_above, 7, 0)} ${num(r.pelvis_above / chain, 6, 2)}`,
          );
        });
      }
      let jolt = 0;
      for (let k = 2; k < heights.length; k++) {
        jolt = Math.max(jolt, Math.abs(heights[k] - 2 * heights[k - 1] + heights[k - 2]));
      }
      console.log(
        `  pelvis ${num(Math.min(...shares), 4, 2)} to ${num(Math.max(...shares), 4, 2)} of the leg, sharpest jolt ${num(jolt, 4, 1)}; intervals ${num(Math.min(...intervals), 4, 2)} to ${num(Math.max(...intervals), 4, 2)} s; clamped ${num((100 * clamped) / (2 * frames), 4, 1)}%`,
      );
    }
  }
} else {
  console.log(
    'chassis    throttle ground    speed cadence  x flat  stride  along  x flat  pelvis share  reach  most clamped  slide buried hanging',
  );
  for (const name of names) {
    for (const throttle of throttles) {
      let flat = null;
      for (const angle of [0, ...slopes.flatMap((s) => [-s, s])]) {
        const info = await setUp(name, [SLOPE, angle, 1000]);
        const chain = info.legs[0].chain;
        const m = walk(chain, throttle);
        if (angle === 0) flat = m;
        const label = angle === 0 ? 'flat' : angle < 0 ? `up ${-angle}` : `down ${angle}`;
        console.log(
          `${pad(name + (remade ? '*' : ''), 10)} ${num(throttle, 8, 2)} ${pad(label, 8)} ${num(m.speed, 6, 0)} ${num(m.cadence, 7, 2)} ${num(m.cadence / flat.cadence, 7, 2)} ${num(m.stride, 7, 0)} ${num(m.along, 6, 0)} ${num(m.stride / flat.stride, 7, 2)} ${num(m.pelvis, 7, 0)} ${num(m.pelvis / chain, 5, 2)} ${num(m.reach, 6, 2)} ${num(m.reachMost, 5, 2)} ${num(m.clamped * 100, 6, 1)}% ${num(m.slide, 6, 1)} ${num(m.buried, 6, 1)} ${num(m.hanging, 7, 1)}`,
        );
      }
    }
  }
}

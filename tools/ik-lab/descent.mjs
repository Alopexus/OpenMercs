// **A walk down a slope, measured leg by leg** (lane catapult-descent,
// round twelve): each case walked under the simulation's drive on the lab's
// plane (`ground=slope`), with or without the slope pull (RULE 99, ADR 0174),
// warmed up and then measured over a steady stretch. Per case: the speed,
// the cadence and stride, the duty (the share of frames each foot is down),
// the swing's time, how fast a swinging foot goes against the body, each
// leg's reach (hip to foot, a share of the leg) and its angle from the
// vertical (forward positive) as it comes down and lifts off, the knee's
// least and most angle, the sole's pitch against the ground (toe up
// positive) down and as it lifts, the pelvis over the ground and its
// sharpest jolt, the body's pitch, the frames clamped, and the bench's slide,
// buried and hanging.
//
//   node tools/ik-lab/descent.mjs [chassis,...] [--angles 0,-20,20] [--throttles 1] [--pull] [--level] [--remade]
//        [--tuning '{...}'] [--speed 1360] [--trace 20] [--seconds 8] [--warm 4]
//
// A positive angle falls along the way (down), negative rises. --pull and
// --level each add their drive (both: both); --speed drives the lab's own
// drive at that speed and the run share's full (no slope pull; a flat walk
// at the pulled descent's speed). --trace <angle> prints every frame of
// that angle's cases. MERCS_PRJ names the archive; IK_LAB_WASM the module.

import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const arg = (k, d) => {
  const i = process.argv.indexOf(k);
  return i > 0 ? process.argv[i + 1] : d;
};
const names = (process.argv[2] && !process.argv[2].startsWith('--') ? process.argv[2] : 'catapult').split(',');
const angles = arg('--angles', '0,-20,20').split(',').map(Number);
const throttles = arg('--throttles', '1').split(',').map(Number);
const remade = process.argv.includes('--remade');
const drives = [];
if (process.argv.includes('--level') || !process.argv.includes('--pull')) drives.push('level');
if (process.argv.includes('--pull')) drives.push('pulled');
const extra = JSON.parse(arg('--tuning', '{}'));
const warm = Number(arg('--warm', '4'));
const seconds = Number(arg('--seconds', '8'));
const fixedSpeed = arg('--speed', null);
const trace = arg('--trace', null);
const here = path.join(repo, 'tools', 'ik-lab');
const { instantiate, GROUNDS } = await import(pathToFileURL(path.join(here, 'lab-api.js')).href);
const lab = await instantiate(await readFile(process.env.IK_LAB_WASM ?? path.join(here, 'pkg', 'ik_lab.wasm')));
const prj = process.env.MERCS_PRJ ?? path.join(repo, 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ');
lab.loadArchive(await readFile(prj), names, false);
const fields = Object.fromEntries(lab.tuningFields().map((f) => [f.name, f.default]));
const DT = Math.fround(1 / Number(arg('--fps', '60')));
const SLOPE = GROUNDS.indexOf('slope');

async function setUp(name, angle, pulled) {
  const info = lab.select(name);
  if (remade) {
    const dir = path.join(repo, 'assets', 'remake', name);
    lab.remade(await readFile(path.join(dir, 'remake.json')), await readFile(path.join(dir, 'model.glb')));
    lab.useRemade(true);
  }
  lab.setTuning({ ...fields, ...extra });
  lab.setGround(SLOPE, angle, 1000);
  lab.slopePull(pulled);
  lab.setDrive({ simulated: fixedSpeed === null });
  lab.setOptions({ liftOrigin: true, ghostOffset: 0 });
  lab.reset();
  return info;
}

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const len = (v) => Math.hypot(v[0], v[1], v[2]);
const dist = (a, b) => len(sub(a, b));
const flatDist = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]);
const mean = (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : NaN);
const most = (xs) => (xs.length ? Math.max(...xs) : NaN);
const least = (xs) => (xs.length ? Math.min(...xs) : NaN);
const deg = (r) => (r * 180) / Math.PI;

function walk(name, chain, throttle, angle, label) {
  const frames = Math.round((warm + seconds) / DT);
  const from = Math.round(warm / DT);
  // The way the Mech goes: the slope falls along world z; it walks +z.
  const tanA = Math.tan((angle * Math.PI) / 180);
  const out = {
    plants: 0, strides: [], downFrames: 0, frames: 0, none: 0, both: 0, clamped: 0,
    swings: [], swingRatio: [], tdReach: [], loReach: [], stanceReach: [], swingReach: [],
    tdAngle: [], loAngle: [], knee: [], solePitchDown: [], solePitchLift: [], solePitchSwing: [],
    pelvis: [], jolt: 0, tip: [], speed: [], start: null, end: null, swingGap: [], skims: [],
  };
  const last = [null, null];
  const wasDown = [null, null];
  const swingStart = [null, null];
  const prevSole = [null, null];
  // Per swing, the longest run of frames its sole was within 3 of the
  // ground (a swinging foot skimming it), and the run now; only a swing
  // lifted inside the measured stretch (one lifted in the warm-up was
  // counted from the stretch's start, a part of it).
  const skim = [0, 0];
  const skimRun = [0, 0];
  const skimWhole = [false, false];
  const heights = [];
  let r = null;
  if (trace !== null && Number(trace) === angle) {
    console.log(`  trace ${label}: t speed phase | per leg: down clamped reach angle knee solePitch gap | pelvis tip`);
  }
  for (let k = 0; k < frames; k++) {
    if (fixedSpeed === null) {
      lab.controls(throttle, 0, 'off');
      r = lab.step(DT, 0, 0, 0, 0, 0);
    } else {
      r = lab.step(DT, Number(fixedSpeed), 0, 1, 1, 0);
    }
    const t = k * DT;
    const measured = k >= from;
    if (k === from) {
      lab.measureReset();
      out.start = r.position;
    }
    out.end = r.position;
    const legs = r.feet.map((f, i) => {
      const c = f.chain;
      const hip = c[0];
      const foot = c[c.length - 1];
      const v = sub(foot, hip);
      const reach = len(v) / chain;
      // Forward is +z: the leg's angle from the vertical, forward positive.
      const angleFwd = deg(Math.atan2(v[2], -v[1]));
      // The knee: the angle between thigh and shin (180 straight).
      const a = sub(c[0], c[1]);
      const b = sub(c[2], c[1]);
      const knee = deg(Math.acos(Math.max(-1, Math.min(1, (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (len(a) * len(b))))));
      // The sole's pitch against the ground along the way: toe up positive.
      const [heel, toe] = f.ends ?? [[NaN, NaN, NaN], [NaN, NaN, NaN]];
      const run = toe[2] - heel[2];
      const solePitch = deg(Math.atan2(toe[1] - heel[1], Math.abs(run))) * Math.sign(run || 1) - deg(Math.atan(-tanA));
      return { reach, angleFwd, knee, solePitch, f };
    });
    if (trace !== null && Number(trace) === angle && measured) {
      const legText = legs
        .map((l) => `${l.f.down ? 'D' : 's'}${l.f.clamped ? 'C' : ' '} ${l.reach.toFixed(2)} ${l.angleFwd.toFixed(0).padStart(4)} ${l.knee.toFixed(0).padStart(4)} ${l.solePitch.toFixed(0).padStart(4)} ${l.f.gap.toFixed(0).padStart(4)}`)
        .join(' | ');
      console.log(`  ${t.toFixed(3)} ${(r.drive?.speed ?? r.along).toFixed(0).padStart(5)} ${r.phase.toFixed(3)} | ${legText} | ${r.pelvis_above.toFixed(0)} ${r.tip[0].toFixed(1)}`);
    }
    legs.forEach((l, i) => {
      const f = l.f;
      if (f.plant) {
        if (measured) {
          out.plants++;
          if (last[i]) out.strides.push(flatDist(f.sole, last[i]));
          out.tdReach.push(l.reach);
          out.tdAngle.push(l.angleFwd);
          if (swingStart[i] !== null) out.swings.push(t - swingStart[i]);
          if (skimWhole[i]) out.skims.push(skim[i] * DT);
        }
        last[i] = f.sole;
      }
      if (wasDown[i] === true && !f.down) {
        swingStart[i] = t;
        skim[i] = 0;
        skimRun[i] = 0;
        skimWhole[i] = measured;
        if (measured) {
          out.loReach.push(l.reach);
          out.loAngle.push(l.angleFwd);
          out.solePitchLift.push(l.solePitch);
        }
      }
      if (measured) {
        if (f.clamped) out.clamped++;
        out.knee.push(l.knee);
        if (f.down) {
          out.downFrames++;
          out.stanceReach.push(l.reach);
          out.solePitchDown.push(l.solePitch);
        } else {
          out.swingReach.push(l.reach);
          out.swingGap.push(f.gap);
          skimRun[i] = f.gap < 3 ? skimRun[i] + 1 : 0;
          skim[i] = Math.max(skim[i], skimRun[i]);
          out.solePitchSwing.push(l.solePitch);
          if (prevSole[i]) {
            const body = r.drive?.speed ?? r.along;
            out.swingRatio.push(flatDist(f.sole, prevSole[i]) / DT / Math.max(1, body));
          }
        }
      }
      wasDown[i] = f.down;
      prevSole[i] = f.sole;
    });
    if (measured) {
      out.frames++;
      const down = r.feet.filter((f) => f.down).length;
      if (down === 0) out.none++;
      if (down === 2) out.both++;
      out.pelvis.push(r.pelvis_above);
      heights.push(r.pelvis[1] - r.ground);
      out.tip.push(r.tip[0]);
      out.speed.push(r.drive?.speed ?? r.along);
    }
  }
  for (let k = 2; k < heights.length; k++) {
    out.jolt = Math.max(out.jolt, Math.abs(heights[k] - 2 * heights[k - 1] + heights[k - 2]));
  }
  const m = r.feet;
  out.slide = Math.max(m[0].slide_max, m[1].slide_max);
  out.buried = Math.max(m[0].buried_max, m[1].buried_max);
  out.hanging = Math.max(m[0].hanging_max, m[1].hanging_max);
  return out;
}

const num = (v, w, d) => (Number.isFinite(v) ? v.toFixed(d) : '-').padStart(w);
const pad = (s, n) => String(s).padEnd(n);
const range = (xs, d = 0) => `${num(least(xs), 4, d)}..${num(most(xs), 4, d)}`;

console.log(
  'case                       speed  cad stride  duty swing s  swing/v  td reach angle  lo reach angle  stance most  swing most  knee      sole down  sole lift  pelvis (lo..hi)  jolt   tip (lo..hi)       none both clamp  slide buried hang  swing gap  skim s (most)',
);
for (const name of names) {
  for (const throttle of throttles) {
    for (const drive of drives) {
      for (const angle of angles) {
        const info = await setUp(name, angle, drive === 'pulled');
        const chain = info.legs[0].chain;
        const label = `${name}${remade ? '*' : ''} ${fixedSpeed ?? throttle} ${angle === 0 ? 'flat' : angle < 0 ? `up ${-angle}` : `down ${angle}`} ${fixedSpeed === null ? drive : 'lab'}`;
        const o = walk(name, chain, throttle, angle, label);
        const secs = o.frames * DT;
        console.log(
          `${pad(label, 26)} ${num(mean(o.speed), 5, 0)} ${num(o.plants / secs, 4, 2)} ${num(mean(o.strides), 6, 0)} ${num(o.downFrames / (2 * o.frames), 5, 2)} ${num(mean(o.swings), 7, 2)} ${num(most(o.swingRatio), 8, 2)}  ${num(mean(o.tdReach), 8, 2)} ${num(mean(o.tdAngle), 5, 0)} ${num(mean(o.loReach), 8, 2)} ${num(mean(o.loAngle), 5, 0)}  ${num(most(o.stanceReach), 11, 2)} ${num(most(o.swingReach), 11, 2)}  ${range(o.knee)}  ${num(mean(o.solePitchDown), 4, 0)} ${num(most(o.solePitchDown.map(Math.abs)), 4, 0)}  ${range(o.solePitchLift)}  ${num(mean(o.pelvis), 5, 0)} (${range(o.pelvis)}) ${num(o.jolt, 5, 1)} ${num(mean(o.tip), 5, 1)} (${range(o.tip, 1)}) ${num((100 * o.none) / o.frames, 6, 1)}% ${num((100 * o.both) / o.frames, 3, 0)}% ${num((100 * o.clamped) / (2 * o.frames), 4, 1)}% ${num(o.slide, 6, 1)} ${num(o.buried, 6, 1)} ${num(o.hanging, 5, 1)} ${num(least(o.swingGap), 5, 0)}  ${num(mean(o.skims), 5, 2)} (${num(most(o.skims), 4, 2)})`,
        );
      }
    }
  }
}

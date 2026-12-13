// **The planted walk under the simulation's drive**: the lab's `MechState`
// (`wasm/src/drive.rs`) through a walk, a skate on the jets (forward from a
// run, from standing, in a turn, sideways), a jump (walking, from a run, a
// hop, a jump that glides on the jets) and a walk and a run off the ledge,
// per chassis and ground, on the page's own calls. Per segment of each
// scenario it prints what the walk did: the plants, the frames a leg was out
// of reach, the most a planted sole was buried or hung, the pelvis over the
// ground, how far a planted foot slid in the world and against the body,
// the sole's sharpest kick (its second difference) and the walk's state
// (walking, skating, airborne, let go); and, for a segment off the ground,
// the frames in the air, the pelvis's sharpest jolt (its second difference)
// in the world and its sharpest move against the origin in a frame, the
// sole's sharpest kick through the let-go too, the lowest a foot in the
// air came over the ground, and the body's least and most pitch (nose down
// positive) and most roll as drawn from the air on (the topple).
//
//   node tools/ik-lab/jets.mjs [chassis,...] [--grounds flat,hill] [--remade] [--tuning '{...}'] [--frames] [--trace jump,hop]
//
// A chassis with no jump rating gets the lab's (its movement: the archive's
// median thrust, 4 g). --remade walks the remade packages (assets/remake)
// on their hinges; --frames prints every frame of the skate scenarios,
// --trace every frame of the scenarios named. MERCS_PRJ names the archive.

import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const arg = (k, d) => {
  const i = process.argv.indexOf(k);
  return i > 0 ? process.argv[i + 1] : d;
};
const names = (process.argv[2] && !process.argv[2].startsWith('--') ? process.argv[2] : 'catapult,timbrwlf,commando').split(',');
const grounds = arg('--grounds', 'flat,hill').split(',');
const remade = process.argv.includes('--remade');
const everyFrame = process.argv.includes('--frames');
const extra = JSON.parse(arg('--tuning', '{}'));
const here = path.join(repo, 'tools', 'ik-lab');
const { instantiate, GROUNDS } = await import(pathToFileURL(path.join(here, 'lab-api.js')).href);
const lab = await instantiate(await readFile(process.env.IK_LAB_WASM ?? path.join(here, 'pkg', 'ik_lab.wasm')));
const prj = process.env.MERCS_PRJ ?? path.join(repo, 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ');
lab.loadArchive(await readFile(prj), names, false);
const fields = Object.fromEntries(lab.tuningFields().map((f) => [f.name, f.default]));
const DT = Math.fround(1 / 60);

// The grounds: the page's codes and settings.
const GROUND = {
  flat: [0, 0, 1000],
  hill: [GROUNDS.indexOf('hill'), 0, 1000],
  bumps: [GROUNDS.indexOf('bumps'), 60, 1200],
  ramp: [GROUNDS.indexOf('ramp'), 0, 1000],
  steps: [GROUNDS.indexOf('steps'), 0, 1000],
};

// Each scenario: its segments, [label, seconds, throttle, turn, jets].
const SCENARIOS = {
  walk: [['walk', 6, 0.5, 0, 'off']],
  'skate from a run': [
    ['run', 2, 1, 0, 'off'],
    ['skate', 3, 1, 0, 'forward'],
    ['release', 3, 1, 0, 'off'],
  ],
  'skate from standing': [
    ['stand', 0.5, 0, 0, 'off'],
    ['skate', 3, 0, 0, 'forward'],
    ['release', 3, 0, 0, 'off'],
  ],
  'skate in a turn': [
    ['run', 2, 1, 0, 'off'],
    ['skate', 3, 1, 1, 'forward'],
    ['release', 3, 1, 1, 'off'],
  ],
  'skate sideways': [
    ['walk', 1.5, 0.5, 0, 'off'],
    ['skate', 2, 0.5, 0, 'left'],
    ['release', 3, 0.5, 0, 'off'],
  ],
  jump: [
    ['walk', 2, 0.5, 0, 'off'],
    ['jets up', 1, 0.5, 0, 'up'],
    ['air and on', 6, 0.5, 0, 'off'],
  ],
  'off the ledge': [
    ['turn', 1, 0, 1, 'off'],
    ['walk', 4, 0.5, 0, 'off'],
    ['on', 3, 0.5, 0, 'off'],
  ],
  'jump from a run': [
    ['run', 2, 1, 0, 'off'],
    ['jets up', 0.5, 1, 0, 'up'],
    ['air and on', 5, 1, 0, 'off'],
  ],
  hop: [
    ['stand', 0.5, 0, 0, 'off'],
    ['jets up', 0.25, 0, 0, 'up'],
    ['air and on', 3, 0, 0, 'off'],
  ],
  'jump and glide': [
    ['walk', 1, 0.5, 0, 'off'],
    ['jets up', 0.4, 0.5, 0, 'up'],
    ['glide', 1.5, 0.5, 0, 'forward'],
    ['air and on', 4, 0.5, 0, 'off'],
  ],
  'off the ledge at a run': [
    ['turn', 1, 0, 1, 'off'],
    ['run', 2.5, 1, 0, 'off'],
    ['on', 3, 1, 0, 'off'],
  ],
};
// The scenarios that walk off the ledge.
const LEDGE = (scenario) => scenario.startsWith('off the ledge');
// Every frame of these scenarios printed (--trace jump,hop).
const traced = arg('--trace', '').split(',').filter(Boolean);

async function setUp(name, ground) {
  const info = lab.select(name);
  if (remade) {
    const dir = path.join(repo, 'assets', 'remake', name);
    lab.remade(await readFile(path.join(dir, 'remake.json')), await readFile(path.join(dir, 'model.glb')));
    lab.useRemade(true);
  }
  lab.setTuning({ ...fields, ...extra });
  lab.setGround(...ground);
  let drive = lab.setDrive({ simulated: true });
  if (drive.simulated && drive.jump <= 0) drive = lab.setDrive({ simulated: true, jumpRating: drive.movement });
  lab.setOptions({ liftOrigin: true, ghostOffset: 0 });
  return { info, drive };
}

function runScenario(segments) {
  lab.reset();
  const frames = [];
  for (const [label, seconds, throttle, turn, jets] of segments) {
    const n = Math.round(seconds / DT);
    for (let k = 0; k < n; k++) {
      lab.controls(throttle, turn, jets);
      const r = lab.step(DT, 0, 0, 0, 0, 0);
      frames.push({ label, k, r });
    }
  }
  return frames;
}

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const len2 = (v) => Math.hypot(v[0], v[2]);

function measure(frames, label) {
  const m = {
    frames: 0, plants: 0, plantsLate: 0, clamped: 0, buried: 0, hanging: 0,
    pelvisLo: Infinity, pelvisHi: -Infinity, slide: 0, against: 0, kick: 0, kickAt: '',
    states: new Set(), unsupported: 0, heightHi: 0, speedHi: 0,
    // In the air (the walk let go or leaping): the pelvis's sharpest
    // change of pace in the world and against the origin (its second
    // difference, a frame's), the sole's sharpest kick counted through the
    // let-go too, the lowest a foot in the air came over the ground under
    // it, and the frames in the air.
    air: 0, jolt: 0, joltAt: '', lurch: 0, lurchAt: '', kickAll: 0, kickAllAt: '', clear: Infinity,
    // In the air and after it, the body's most pitch and roll as drawn,
    // degrees, and where (the topple): nose down positive.
    pitchHi: -Infinity, pitchLo: Infinity, pitchAt: '', rollMost: 0,
  };
  const inAir = (r) => r.drive && (r.drive.gait === 'let go' || r.drive.gait === 'airborne');
  for (let f = 2; f < frames.length; f++) {
    const { label: l, k, r } = frames[f];
    if (l !== label) continue;
    const [a, b] = [frames[f - 2].r, frames[f - 1].r];
    m.frames++;
    m.states.add(r.drive?.gait ?? '-');
    if (r.drive && !r.drive.supported) m.unsupported++;
    m.heightHi = Math.max(m.heightHi, r.drive?.height ?? 0);
    m.speedHi = Math.max(m.speedHi, r.drive?.speed ?? 0);
    if (!inAir(r)) {
      m.pelvisLo = Math.min(m.pelvisLo, r.pelvis_above);
      m.pelvisHi = Math.max(m.pelvisHi, r.pelvis_above);
    }
    const body = sub(r.position, b.position);
    for (let leg = 0; leg < 2; leg++) {
      const [x0, x1, x2] = [a.feet[leg], b.feet[leg], r.feet[leg]];
      if (x2.plant) {
        m.plants++;
        if (k * DT >= 0.5) m.plantsLate++;
      }
      if (x2.clamped) m.clamped++;
      if (x2.down) {
        m.buried = Math.max(m.buried, -x2.gap);
        m.hanging = Math.max(m.hanging, x2.gap);
      }
      if (x1.down && x2.down) {
        const moved = sub(x2.sole, x1.sole);
        m.slide = Math.max(m.slide, len2(moved) / DT);
        m.against = Math.max(m.against, len2(sub(moved, body)) / DT);
      }
      const acc = Math.hypot(
        x2.sole[0] - 2 * x1.sole[0] + x0.sole[0],
        x2.sole[1] - 2 * x1.sole[1] + x0.sole[1],
        x2.sole[2] - 2 * x1.sole[2] + x0.sole[2],
      );
      if (r.drive?.gait !== 'let go' && b.drive?.gait !== 'let go' && acc > m.kick) {
        m.kick = acc;
        m.kickAt = `${(k * DT).toFixed(2)} s ${leg ? 'right' : 'left'}`;
      }
      const near = [a, b, r].some((x) => inAir(x) || (x.drive && !x.drive.supported));
      if (near && acc > m.kickAll) {
        m.kickAll = acc;
        m.kickAllAt = `${(k * DT).toFixed(2)} s ${leg ? 'right' : 'left'}`;
      }
      if (!x2.down && (inAir(r) || (r.drive && !r.drive.supported))) m.clear = Math.min(m.clear, x2.gap);
    }
    if (inAir(r)) m.air++;
    if (r.tip && (inAir(r) || m.air > 0)) {
      if (r.tip[0] > m.pitchHi) {
        m.pitchHi = r.tip[0];
        m.pitchAt = (k * DT).toFixed(2);
      }
      m.pitchLo = Math.min(m.pitchLo, r.tip[0]);
      m.rollMost = Math.max(m.rollMost, Math.abs(r.tip[1]));
    }
    if ([a, b, r].some((x) => inAir(x) || (x.drive && !x.drive.supported))) {
      const jolt = Math.hypot(...[0, 1, 2].map((c) => r.pelvis[c] - 2 * b.pelvis[c] + a.pelvis[c]));
      if (jolt > m.jolt) {
        m.jolt = jolt;
        m.joltAt = (k * DT).toFixed(2);
      }
      const lurch = Math.abs(r.pelvis[1] - r.position[1] - (b.pelvis[1] - b.position[1]));
      if (lurch > m.lurch) {
        m.lurch = lurch;
        m.lurchAt = (k * DT).toFixed(2);
      }
    }
  }
  return m;
}

const fmt = (v, d = 0) => (Number.isFinite(v) ? v.toFixed(d) : '-');
for (const name of names) {
  for (const g of grounds) {
    const { info, drive } = await setUp(name, GROUND[g] ?? GROUND.flat);
    if (!drive.simulated) {
      console.log(`\n${name}: no configuration, no simulation drive`);
      continue;
    }
    const leg = info.legs[0].chain;
    console.log(
      `\n== ${name}${remade ? ' (remade)' : ''} on ${g}: movement ${drive.movement}, jump ${drive.jump}, top ${fmt(drive.top)} u/s, jets ${fmt(drive.jump_acceleration / drive.gravity, 2)} g, leg ${fmt(leg)}`,
    );
    for (const [scenario, segments] of Object.entries(SCENARIOS)) {
      if (LEDGE(scenario) && g !== 'flat') continue;
      if (LEDGE(scenario)) lab.setGround(GROUNDS.indexOf('ledge'), 1000, 400);
      const frames = runScenario(segments);
      if (LEDGE(scenario)) lab.setGround(...(GROUND[g] ?? GROUND.flat));
      console.log(`  ${scenario}`);
      for (const [label] of segments) {
        const m = measure(frames, label);
        console.log(
          `    ${label.padEnd(10)} ${[...m.states].join('/').padEnd(16)} plants ${String(m.plants).padStart(2)} (${m.plantsLate} after 0.5 s)  out of reach ${String(m.clamped).padStart(3)}  buried ${fmt(m.buried).padStart(3)} hangs ${fmt(m.hanging).padStart(3)}  pelvis ${fmt(m.pelvisLo)}-${fmt(m.pelvisHi)}  planted slide ${fmt(m.slide).padStart(5)} u/s, against the body ${fmt(m.against).padStart(5)}  kick ${fmt(m.kick, 1).padStart(5)} (${m.kickAt})  speed to ${fmt(m.speedHi)}  unsupported ${m.unsupported}, to ${fmt(m.heightHi)} up`,
        );
        if (m.air > 0 || m.unsupported > 0) {
          console.log(
            `      in the air ${String(m.air).padStart(3)} frames: pelvis jolt ${fmt(m.jolt, 1).padStart(5)} (${m.joltAt} s), against the origin ${fmt(m.lurch, 1).padStart(5)} a frame (${m.lurchAt} s)  kick through the air ${fmt(m.kickAll, 1).padStart(5)} (${m.kickAllAt})  lowest foot in the air ${fmt(m.clear)}  pitch ${fmt(m.pitchLo, 1)} to ${fmt(m.pitchHi, 1)} (${m.pitchAt} s), roll to ${fmt(m.rollMost, 1)}`,
          );
        }
      }
      if (traced.some((t) => scenario === t)) {
        for (const { label, k, r } of frames) {
          const f = r.feet.map((x) => `${x.down ? 'D' : 's'}${x.plant ? '*' : ' '}${x.clamped ? '!' : ' '}${fmt(x.gap).padStart(5)} y ${fmt(x.sole[1]).padStart(5)}`).join(' | ');
          const d = r.drive;
          console.log(`      ${label.padEnd(10)} ${fmt(k * DT, 3).padStart(6)} ${(d?.gait ?? '').padEnd(8)} ${d?.supported ? 'S' : 'u'} climb ${fmt(d?.climb).padStart(5)} up ${fmt(d?.height).padStart(5)} pelvis ${fmt(r.pelvis[1]).padStart(5)} over ${fmt(r.pelvis_above).padStart(5)} on origin ${fmt(r.pelvis[1] - r.position[1]).padStart(4)} tip ${fmt(r.tip?.[0], 1).padStart(5)} ${fmt(r.tip?.[1], 1).padStart(5)} | ${f} | phase ${fmt(r.phase, 3)}`);
        }
      }
      if (everyFrame && scenario.startsWith('skate')) {
        for (const { label, k, r } of frames) {
          const f = r.feet.map((x) => `${x.down ? 'D' : 's'}${x.clamped ? '!' : ' '}${fmt(x.gap).padStart(4)}`).join(' ');
          console.log(`      ${label.padEnd(8)} ${fmt(k * DT, 2).padStart(5)} ${(r.drive?.gait ?? '').padEnd(8)} along ${fmt(r.along).padStart(5)} drift ${fmt(r.drift).padStart(5)} pelvis ${fmt(r.pelvis_above)} ${f} phase ${fmt(r.phase, 3)}`);
        }
      }
    }
  }
}

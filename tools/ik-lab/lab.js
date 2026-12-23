// The Mech IK lab's page. The walk is the game's own (the module, built
// from mercs-assets); this file only drives it and draws what it returns.

import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import GUI from 'lil-gui';
import { instantiate, GROUNDS, JETS } from './lab-api.js';

const DT = Math.fround(1 / 60);
const REMADE = ['catapult', 'commando', 'timbrwlf', 'isjenner', 'panther', 'crab', 'centurio', 'warhawk', 'stalker', 'nova', 'flashman', 'javelin', 'hnchback', 'awesome', 'assassin', 'summoner'];
const STORE = 'ik-lab.settings.v1';
// The recovered cycle's gait codes (`ActorAnimation::current_gait`).
const GAITS = { '-1': 'idle', 0: 'walk', 1: 'run', 2: 'reverse' };
const LEFT = 0x4f8cff;
const RIGHT = 0xff9a3c;
const GHOST = 0x6fe3d6;
const BAD = 0xff3030;

// The bench's program (`gait_review.rs`'s PROGRAM): seconds, throttle
// (negative is reverse), turn.
const PROGRAM = [
  ['stand', 1, 0, 0],
  ['slow walk', 5, 0.15, 0],
  ['walk', 5, 0.5, 0],
  ['run', 6, 1.0, 0],
  ['stop', 6, 0, 0],
  ['reverse', 6, -0.5, 0],
  ['stop after reverse', 5, 0, 0],
  ['turn in place', 5, 0, 1],
  ['settle', 4, 0, 0],
];

const statusBox = document.getElementById('status');
function status(text, error = false) {
  statusBox.hidden = !text;
  statusBox.textContent = text ?? '';
  statusBox.classList.toggle('error', error);
}

function load() {
  try {
    return JSON.parse(localStorage.getItem(STORE) ?? 'null') ?? {};
  } catch {
    return {};
  }
}
let saveTimer = 0;
function save() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    try {
      localStorage.setItem(STORE, JSON.stringify({ ui: persisted(), tuning }));
    } catch {
      // A private window or blocked storage: the lab works without it.
    }
  }, 300);
}

// ------------------------------------------------------------------ state

const ui = {
  chassis: 'catapult',
  remade: false,
  colours: 'archive',
  throttle: 0,
  topSpeed: 1000,
  reverseShare: 0.5,
  rampRate: 0.6,
  turn: 0,
  // The simulation's for a held A or D: every Mech, at any speed.
  turnRate: 90,
  // The simulation's speed ramp, seconds: the velocity trails a turning
  // heading (0: along the heading at once, the corpus's drive).
  lag: 0.5,
  // 'lab': the lab's own drive (the throttle ramp, top speed and lag
  // above); 'simulation': the game's `MechState` (its throttle ramp, turn,
  // jets, gravity, the walk-off and the fall), and the client's let-go
  // above 60 units.
  drive: 'lab',
  // The jets held under the simulation's drive: off, up (a jump), or
  // pushing the Mech forward, back, left or right (on the ground, a skate).
  jets: 'off',
  // The jump action: jets up for this long.
  jumpSeconds: 1,
  // The map's gravity multiplier (0.3 to 1.2 across the archive), and a
  // jump rating replacing the chassis's own (0: its own; most have none).
  gravity: 1,
  jumpRating: 0,
  program: 'off',
  paused: false,
  slowmo: 1,
  ground: 'flat',
  bumpAmplitude: 60,
  bumpWavelength: 1200,
  slopeAngle: 30,
  // The ledge: the street's drop below the roof, and the edge's place
  // across the path (world x; the roof on the lower side).
  ledgeDrop: 1000,
  ledgeEdge: 60,
  // Something to run into, placed ahead when chosen (and at a restart):
  // 'none', 'wall' or 'mech', met as the simulation meets them.
  obstacle: 'none',
  obstacleDistance: 1500,
  ghost: true,
  ghostMode: 'beside',
  ghostOpacity: 0.28,
  footholds: true,
  trails: true,
  path: true,
  chart: true,
  readouts: true,
  follow: true,
  view: 'three-quarter',
};
const PERSIST = [
  'chassis', 'remade', 'colours', 'stockShare', 'reverseShare', 'rampRate', 'turnRate', 'lag', 'slowmo',
  'drive', 'jumpSeconds', 'gravity', 'jumpRating',
  'ground', 'bumpAmplitude', 'bumpWavelength', 'slopeAngle', 'ledgeDrop', 'ledgeEdge', 'ghost', 'ghostMode', 'ghostOpacity', 'footholds',
  'trails', 'path', 'chart', 'readouts', 'follow', 'view',
];
// The top speed as a share of the chassis's stock top speed (its movement
// times 300, the game's full throttle; the corpus's run, 1.6 times the walk
// tempo's speed, where the archive names no configuration).
ui.stockShare = 1;
const stockTop = () => info.stock_speed ?? info.walk_speed * 1.6;
function persisted() {
  return Object.fromEntries(PERSIST.map((k) => [k, ui[k]]));
}

let lab;
let info;
let tuning = {};
let fields = [];
let last = null;
let ramp = 0;
// The simulation's drive as `setDrive` reported it, and the time (simTime)
// the jump action's jets run to.
let driveInfo = { simulated: false };
let jumpUntil = -1;
let simTime = 0;
let programAt = -1;
const history = [];
const solveMicros = [];

// ------------------------------------------------------------------ scene

const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
renderer.setSize(innerWidth, innerHeight);
document.getElementById('view').appendChild(renderer.domElement);
const scene = new THREE.Scene();
scene.background = new THREE.Color(0xc9cfd6);
const camera = new THREE.PerspectiveCamera(40, innerWidth / innerHeight, 5, 400000);
camera.position.set(2600, 1500, -2200);
const controls = new OrbitControls(camera, renderer.domElement);
controls.target.set(0, 600, 0);
controls.enableDamping = true;
scene.add(new THREE.HemisphereLight(0xeef2ff, 0x5a5040, 1.6));
const sun = new THREE.DirectionalLight(0xffffff, 2.2);
sun.position.set(0.5, 1, 0.35).multiplyScalar(10000);
scene.add(sun);
addEventListener('resize', () => {
  renderer.setSize(innerWidth, innerHeight);
  camera.aspect = innerWidth / innerHeight;
  camera.updateProjectionMatrix();
});

// The ground: a grid round the Mech, from the module's height function.
const GRID = { step: 20, n: 301 };
let groundMesh = null;
let groundCentre = null;
function buildGround(force = false) {
  const at = last ? last.position : [0, 0, 0];
  const snap = (v) => Math.round(v / 400) * 400;
  const centre = [snap(at[0]), snap(at[2])];
  if (!force && groundCentre && Math.hypot(centre[0] - groundCentre[0], centre[1] - groundCentre[1]) < 1200)
    return;
  groundCentre = centre;
  const { step, n } = GRID;
  const x0 = centre[0] - ((n - 1) / 2) * step;
  const z0 = centre[1] - ((n - 1) / 2) * step;
  const h = lab.groundGrid(x0, z0, step, n, n);
  const positions = new Float32Array(n * n * 3);
  const colours = new Float32Array(n * n * 3);
  for (let j = 0; j < n; j++) {
    for (let i = 0; i < n; i++) {
      const k = j * n + i;
      const x = x0 + i * step;
      const z = z0 + j * step;
      positions.set([x, h[k], z], k * 3);
      // A 400-unit checker, so a foot that slides is seen against it.
      const check = (Math.floor(x / 400) + Math.floor(z / 400)) & 1;
      const c = check ? 0.62 : 0.55;
      colours.set([c * 1.02, c * 0.95, c * 0.82], k * 3);
    }
  }
  const index = [];
  for (let j = 0; j < n - 1; j++) {
    for (let i = 0; i < n - 1; i++) {
      const a = j * n + i;
      index.push(a, a + n, a + 1, a + 1, a + n, a + n + 1);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  g.setAttribute('color', new THREE.BufferAttribute(colours, 3));
  g.setIndex(index);
  g.computeVertexNormals();
  if (groundMesh) {
    groundMesh.geometry.dispose();
    groundMesh.geometry = g;
  } else {
    groundMesh = new THREE.Mesh(
      g,
      new THREE.MeshLambertMaterial({ vertexColors: true, side: THREE.DoubleSide }),
    );
    scene.add(groundMesh);
  }
}

// The Mech: one mesh a part, each placed by the matrix the module returns.
const planted = new THREE.Group();
const ghost = new THREE.Group();
scene.add(planted, ghost);
let archiveParts = [];
let remadeParts = [];
const archiveMaterial = new THREE.MeshLambertMaterial({
  vertexColors: true,
  flatShading: true,
  side: THREE.DoubleSide,
});
const ghostMaterial = new THREE.MeshLambertMaterial({
  color: GHOST,
  transparent: true,
  opacity: 0.28,
  depthWrite: false,
  side: THREE.DoubleSide,
});
let remadeMaterial = null;

function clearGroup(group) {
  for (const child of [...group.children]) group.remove(child);
}

function buildArchive(floats) {
  for (const p of archiveParts) p.geometry.dispose();
  archiveParts = [];
  let i = 1;
  const n = floats[0];
  const legColours = [
    [150, 170, 215],
    [220, 175, 140],
    [175, 175, 175],
  ];
  for (let part = 0; part < n; part++) {
    const leg = floats[i++];
    const count = floats[i++];
    const positions = new Float32Array(count * 9);
    const colours = new Float32Array(count * 9);
    const legs = new Float32Array(count * 9);
    for (let t = 0; t < count; t++) {
      positions.set(floats.subarray(i, i + 9), t * 9);
      const c = floats.subarray(i + 9, i + 12);
      const lc = legColours[Math.min(leg, 2)].map((v) => v / 255);
      for (let v = 0; v < 3; v++) {
        colours.set(c, t * 9 + v * 3);
        legs.set(lc, t * 9 + v * 3);
      }
      i += 12;
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    g.setAttribute('color', new THREE.BufferAttribute(colours, 3));
    g.userData = { archive: colours, legs };
    g.computeVertexNormals();
    archiveParts.push({ index: part, geometry: g });
  }
  applyColours();
}

function applyColours() {
  for (const p of archiveParts) {
    const want = ui.colours === 'legs' ? p.geometry.userData.legs : p.geometry.userData.archive;
    p.geometry.setAttribute('color', new THREE.BufferAttribute(want, 3));
  }
}

function buildRemade(floats, name) {
  for (const p of remadeParts) p.geometry.dispose();
  remadeParts = [];
  let i = 1;
  for (let k = 0; k < floats[0]; k++) {
    const index = floats[i++];
    const nv = floats[i++];
    const ni = floats[i++];
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(floats.slice(i, i + nv * 3), 3));
    i += nv * 3;
    g.setAttribute('normal', new THREE.BufferAttribute(floats.slice(i, i + nv * 3), 3));
    i += nv * 3;
    g.setAttribute('uv', new THREE.BufferAttribute(floats.slice(i, i + nv * 2), 2));
    i += nv * 2;
    g.setIndex(new THREE.BufferAttribute(Uint32Array.from(floats.subarray(i, i + ni)), 1));
    i += ni;
    remadeParts.push({ index, geometry: g });
  }
  const albedo = new THREE.TextureLoader().load(`/remake/${name}/albedo.png`);
  albedo.flipY = false;
  albedo.colorSpace = THREE.SRGBColorSpace;
  remadeMaterial?.map?.dispose();
  remadeMaterial = new THREE.MeshLambertMaterial({ map: albedo, side: THREE.DoubleSide });
}

function populate() {
  clearGroup(planted);
  clearGroup(ghost);
  const parts = ui.remade && remadeParts.length ? remadeParts : archiveParts;
  const material = ui.remade && remadeParts.length ? remadeMaterial : archiveMaterial;
  for (const p of parts) {
    for (const [group, mat] of [
      [planted, material],
      [ghost, ghostMaterial],
    ]) {
      const mesh = new THREE.Mesh(p.geometry, mat);
      mesh.matrixAutoUpdate = false;
      mesh.userData.index = p.index;
      group.add(mesh);
    }
  }
}

function placeParts(mats) {
  const n = info.parts.length;
  const set = (mesh, base) => {
    const o = (base + mesh.userData.index) * 12;
    mesh.matrix.set(
      mats[o], mats[o + 1], mats[o + 2], mats[o + 3],
      mats[o + 4], mats[o + 5], mats[o + 6], mats[o + 7],
      mats[o + 8], mats[o + 9], mats[o + 10], mats[o + 11],
      0, 0, 0, 1,
    );
    mesh.matrixWorldNeedsUpdate = true;
  };
  for (const m of planted.children) set(m, 0);
  for (const m of ghost.children) set(m, n);
}

// Overlays.
const overlays = new THREE.Group();
scene.add(overlays);
function marker(colour) {
  const m = new THREE.Mesh(
    new THREE.SphereGeometry(1, 16, 10),
    new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: 0.9, depthTest: false }),
  );
  m.renderOrder = 10;
  overlays.add(m);
  return m;
}
function ring(colour) {
  const m = new THREE.Mesh(
    new THREE.RingGeometry(0.75, 1, 32),
    new THREE.MeshBasicMaterial({ color: colour, side: THREE.DoubleSide, depthTest: false, transparent: true }),
  );
  m.rotation.x = -Math.PI / 2;
  m.renderOrder = 9;
  overlays.add(m);
  return m;
}
function line(colour, count) {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(count * 3), 3));
  g.setDrawRange(0, 0);
  const l = new THREE.Line(g, new THREE.LineBasicMaterial({ color: colour, depthTest: false, transparent: true }));
  l.renderOrder = 8;
  l.frustumCulled = false;
  overlays.add(l);
  return l;
}
const footMarkers = [marker(LEFT), marker(RIGHT)];
const lockRings = [ring(LEFT), ring(RIGHT)];
const trails = [line(LEFT, 180), line(RIGHT, 180)];
const ghostTrails = [line(GHOST, 180), line(GHOST, 180)];
const bodyPath = line(0x222222, 4000);
const trailPoints = [[], []];
const ghostPoints = [[], []];
const pathPoints = [];

function fillLine(l, points) {
  const a = l.geometry.attributes.position;
  const n = Math.min(points.length, a.count);
  for (let k = 0; k < n; k++) a.setXYZ(k, ...points[points.length - n + k]);
  a.needsUpdate = true;
  l.geometry.setDrawRange(0, n);
  l.geometry.computeBoundingSphere();
}

function drawOverlays(r) {
  const size = (info.legs[0].chain ?? 800) * 0.035;
  for (let leg = 0; leg < 2; leg++) {
    const f = r.feet[leg];
    const m = footMarkers[leg];
    m.visible = ui.footholds;
    m.position.set(...f.foothold);
    const s = f.down ? size : size * 0.6;
    m.scale.setScalar(s);
    m.material.color.setHex(f.clamped ? BAD : leg ? RIGHT : LEFT);
    m.material.opacity = f.down ? 0.95 : 0.5;
    const rg = lockRings[leg];
    rg.visible = ui.footholds && f.down;
    rg.position.set(f.foothold[0], lab.groundHeight(f.foothold[0], f.foothold[2]) + 1, f.foothold[2]);
    rg.scale.setScalar(size * 2.4);
    trails[leg].visible = ui.trails;
    ghostTrails[leg].visible = ui.trails && ui.ghost;
  }
  bodyPath.visible = ui.path;
  ghost.visible = ui.ghost;
  for (let leg = 0; leg < 2; leg++) {
    fillLine(trails[leg], trailPoints[leg]);
    fillLine(ghostTrails[leg], ghostPoints[leg]);
  }
  fillLine(bodyPath, pathPoints);
}

// ------------------------------------------------------------------ chart

const chart = document.getElementById('chart');
const legend = document.getElementById('legend');
const chartContext = chart.getContext('2d');
function drawChart() {
  chart.hidden = legend.hidden = !ui.chart;
  if (!ui.chart) return;
  const c = chartContext;
  const w = chart.width;
  const h = chart.height;
  c.clearRect(0, 0, w, h);
  const span = 600; // ten seconds
  const rows = history.slice(-span);
  if (rows.length < 2) return;
  const series = [
    ['#dddddd', (r) => r.pelvis],
    ['#4f8cff', (r) => r.feet[0]],
    ['#ff9a3c', (r) => r.feet[1]],
    ['#6fe3d6', (r) => r.ghostPelvis],
    ['#e05bd0', (r) => r.height],
  ];
  let lo = Infinity;
  let hi = -Infinity;
  for (const r of rows)
    for (const [, f] of series) {
      const v = f(r);
      if (Number.isFinite(v)) {
        lo = Math.min(lo, v);
        hi = Math.max(hi, v);
      }
    }
  lo = Math.min(lo, 0);
  const pad = (hi - lo) * 0.08 + 1;
  lo -= pad;
  hi += pad;
  const y = (v) => h - 4 - ((v - lo) / (hi - lo)) * (h - 8);
  c.strokeStyle = 'rgba(255,255,255,0.15)';
  c.beginPath();
  c.moveTo(0, y(0));
  c.lineTo(w, y(0));
  c.stroke();
  for (const [colour, f] of series) {
    c.strokeStyle = colour;
    c.beginPath();
    rows.forEach((r, k) => {
      const x = (k / (span - 1)) * w;
      const v = f(r);
      if (k === 0) c.moveTo(x, y(v));
      else c.lineTo(x, y(v));
    });
    c.stroke();
  }
  c.fillStyle = '#9aa3ae';
  c.fillText(`${hi.toFixed(0)}`, 4, 12);
  c.fillText(`${lo.toFixed(0)}`, 4, h - 6);
}

// ------------------------------------------------------------------ readouts

const readouts = document.getElementById('readouts');
const fmt = (v, d = 1) => (Number.isFinite(v) ? v.toFixed(d) : '-');
function windowed(seconds) {
  return history.slice(-Math.round(seconds / DT));
}
// Each foot's stride: the distance between its last two plants.
const plantsAt = [[], []];
// The readouts' numbers, for the panel and the remote's state.
function measure(r) {
  const recent = windowed(3);
  const plants = recent.reduce((n, h) => n + h.plants, 0);
  const seconds = recent.length * DT;
  const cadence = seconds > 0 ? plants / seconds : 0;
  const speed = history.at(-1)?.speed ?? 0;
  const cycles = cadence / 2;
  return {
    chassis: info.name,
    remade: r.remade,
    phase: r.phase,
    settled: r.settled,
    feet: [0, 1].map((l) => {
      const f = r.feet[l];
      const p = plantsAt[l];
      return {
        down: f.down,
        clamped: f.clamped,
        slide: f.slide,
        gap: f.gap,
        slide_max: f.slide_max,
        buried_max: f.buried_max,
        hanging_max: f.hanging_max,
        stance_share: recent.filter((h) => h.down[l]).length / Math.max(1, recent.length),
        stride: p.length >= 2 ? Math.hypot(p.at(-1)[0] - p.at(-2)[0], p.at(-1)[2] - p.at(-2)[2]) : NaN,
        ghost_gap: r.ghost.feet[l].gap,
      };
    }),
    speed,
    along: r.along,
    drift: r.drift,
    ramp,
    run_share: history.at(-1)?.share ?? 0,
    cadence,
    speed_over_cycles: cycles > 0 ? Math.abs(speed) / cycles : NaN,
    pelvis_above: r.pelvis_above,
    ghost_pelvis_above: r.ghost.pelvis[1] - r.ground,
    ghost_gait: GAITS[r.ghost.gait] ?? r.ghost.gait,
    solve_us: solveMicros.reduce((a, b) => a + b, 0) / Math.max(1, solveMicros.length),
    program: programAt >= 0 ? `${programPhase()?.[0] ?? 'done'} (${fmt(simTime - programAt, 1)} s)` : 'off',
  };
}

function drawReadouts(r) {
  readouts.hidden = !ui.readouts;
  if (!ui.readouts) return;
  const m = measure(r);
  const row = (label, a, b, cls = ['l', 'r']) =>
    `<tr><td>${label}</td><td class="${cls[0]}">${a}</td><td class="${cls[1]}">${b}</td></tr>`;
  const gap = (g) => (g < -0.5 ? `<span class="bad">buried ${fmt(-g)}</span>` : g > 0.5 ? `<span class="warn">hangs ${fmt(g)}</span>` : fmt(g));
  const f = m.feet;
  readouts.innerHTML = `
<h1>${m.chassis}${m.remade ? ' (remade)' : ''} <span style="color:var(--dim)">phase ${fmt(m.phase, 3)}${m.settled ? ', settled' : ''}</span></h1>
<table>
<tr><th></th><th class="l">left</th><th class="r">right</th></tr>
${row('state', f[0].down ? 'stance' : 'swing', f[1].down ? 'stance' : 'swing')}
${row('clamped', f[0].clamped ? '<span class="bad">clamped</span>' : '-', f[1].clamped ? '<span class="bad">clamped</span>' : '-')}
${row('slide this stance', fmt(f[0].slide), fmt(f[1].slide))}
${row('under the sole', gap(f[0].gap), gap(f[1].gap))}
${row('slide, most', fmt(f[0].slide_max), fmt(f[1].slide_max))}
${row('buried, most', fmt(f[0].buried_max), fmt(f[1].buried_max))}
${row('hanging, most', fmt(f[0].hanging_max), fmt(f[1].hanging_max))}
${row('stance share (3 s)', fmt(f[0].stance_share, 2), fmt(f[1].stance_share, 2))}
${row('stride (last two plants)', fmt(f[0].stride, 0), fmt(f[1].stride, 0))}
${row('ghost: under the sole', gap(f[0].ghost_gap), gap(f[1].ghost_gap), ['ghost', 'ghost'])}
<tr class="sep"><td>speed / throttle ramp</td><td colspan="2">${fmt(m.speed, 0)} u/s, ramp ${fmt(m.ramp, 2)}, run share ${fmt(m.run_share, 2)}</td></tr>
${r.drive ? `<tr><td>simulation's drive</td><td colspan="2">${r.drive.gait}; ${r.drive.supported ? 'supported' : '<span class="warn">unsupported</span>'}, ${fmt(r.drive.height, 0)} over the ground, climb ${fmt(r.drive.climb, 0)} u/s; ${fmt(r.drive.speed, 0)} u/s against ${fmt(r.drive.commanded, 0)} commanded</td></tr>
<tr><td>jets</td><td colspan="2">${r.drive.jets}${r.drive.firing ? ' (firing)' : ''}, fuel ${fmt(r.drive.fuel * 100, 0)}% (${driveInfo.jump ?? 0} rating, ${fmt((driveInfo.jump_acceleration ?? 0) / Math.max(1e-6, driveInfo.gravity ?? 1), 2)} g)</td></tr>` : ''}
<tr><td>going</td><td colspan="2">${fmt(m.along, 0)} along the heading, ${fmt(m.drift, 0)} across: ${fmt((Math.atan2(m.drift, Math.abs(m.along) || 1e-6) * 180) / Math.PI, 1)} deg off</td></tr>
<tr><td>cadence</td><td colspan="2">${fmt(m.cadence, 2)} steps/s; speed / cycles = ${fmt(m.speed_over_cycles, 0)}</td></tr>
<tr><td>pelvis above ground</td><td colspan="2">${fmt(m.pelvis_above, 0)} (ghost ${fmt(m.ghost_pelvis_above, 0)}, its cycle ${m.ghost_gait})</td></tr>
<tr><td>solve</td><td colspan="2">${fmt(m.solve_us, 1)} us a step (Gait::step in wasm, 2 s mean)</td></tr>
<tr><td>program</td><td colspan="2">${m.program}</td></tr>
</table>`;
}

// ------------------------------------------------------------------ driving

function programPhase() {
  if (programAt < 0) return null;
  let t = simTime - programAt;
  for (const p of PROGRAM) {
    if (t < p[1]) return p;
    t -= p[1];
  }
  return undefined;
}

function simStep() {
  const phase = programPhase();
  if (phase) {
    ui.throttle = phase[2];
    ui.turn = phase[3];
  } else if (phase === undefined) {
    programAt = -1;
    ui.program = 'done';
    ui.throttle = 0;
    ui.turn = 0;
    refreshGui();
  }
  let r;
  let speed;
  let share;
  if (driveInfo.simulated) {
    // The simulation's drive: its own ramp and turn, the jets held or the
    // jump's.
    const jets = simTime < jumpUntil ? 'up' : ui.jets;
    lab.controls(ui.throttle, ui.turn, jets);
    r = lab.step(DT, 0, 0, 0, 0, 0);
    if (r) {
      ramp = r.drive?.throttle ?? 0;
      speed = r.along;
      share = lab.runShare(Math.max(0, ramp));
    }
  } else {
    // The throttle ramp: toward the demand at its rate.
    const d = ui.throttle - ramp;
    const most = ui.rampRate * DT;
    ramp += Math.max(-most, Math.min(most, d));
    const top = ui.topSpeed;
    speed = Math.fround(ramp >= 0 ? ramp * top : ramp * top * ui.reverseShare);
    share = lab.runShare(Math.max(0, ramp));
    const turnRate = ui.turn * ui.turnRate;
    r = lab.step(DT, speed, turnRate, share, ramp, ui.lag);
  }
  simTime += DT;
  if (!r) return null;
  solveMicros.push(r.solve_us);
  if (solveMicros.length > 120) solveMicros.shift();
  last = r;
  history.push({
    pelvis: r.pelvis_above,
    ghostPelvis: r.ghost.pelvis[1] - r.ground,
    feet: r.feet.map((f) => f.gap),
    down: r.feet.map((f) => f.down),
    plants: r.feet.reduce((n, f) => n + (f.plant ? 1 : 0), 0),
    speed,
    share,
    // The feet over the ground under them (the simulation's drive).
    height: r.drive?.height ?? 0,
  });
  if (history.length > 1200) history.shift();
  for (let leg = 0; leg < 2; leg++) {
    const f = r.feet[leg];
    if (f.plant) {
      plantsAt[leg].push(f.sole);
      if (plantsAt[leg].length > 4) plantsAt[leg].shift();
    }
    trailPoints[leg].push(f.sole);
    if (trailPoints[leg].length > 180) trailPoints[leg].shift();
    ghostPoints[leg].push(r.ghost.feet[leg].sole);
    if (ghostPoints[leg].length > 180) ghostPoints[leg].shift();
  }
  const p = r.position;
  const lastPath = pathPoints.at(-1);
  if (!lastPath || Math.hypot(lastPath[0] - p[0], lastPath[2] - p[2]) > 10) {
    pathPoints.push([p[0], p[1] + 3, p[2]]);
    if (pathPoints.length > 4000) pathPoints.shift();
  }
  return r;
}

function clearTraces() {
  history.length = 0;
  for (const a of [...trailPoints, ...ghostPoints, ...plantsAt, pathPoints]) a.length = 0;
}

function resetWalk() {
  lab.reset();
  placeObstacle();
  applyOptions();
  ramp = 0;
  clearTraces();
  const r = simStep();
  if (r) present(r);
  buildGround(true);
}

// The drive: the lab's own or the simulation's (started again where it
// stands, as `setDrive` does).
function applyDrive() {
  driveInfo = lab.setDrive({
    simulated: ui.drive === 'simulation',
    gravity: ui.gravity,
    jumpRating: ui.jumpRating,
  });
  if (ui.drive === 'simulation' && !driveInfo.simulated) {
    status(`${ui.chassis}: the simulation's drive needs a configuration; the lab's drive`, true);
  }
  jumpUntil = -1;
}

function jump() {
  jumpUntil = simTime + ui.jumpSeconds;
}

function applyOptions() {
  const across = ui.ghostMode === 'beside' ? ghostAcross() : 0;
  lab.setOptions({ liftOrigin: true, ghostOffset: across });
  ghostMaterial.opacity = ui.ghostOpacity;
}

function ghostAcross() {
  // Beside: a body's width and a half across from the planted Mech, on its
  // right.
  const legs = info?.legs ?? [];
  const width = (info?.max_y ?? 1000) * 1.4;
  return -Math.max(width, (legs[0]?.chain ?? 800) * 1.6);
}

// The slope ground takes its angle where the bumps take their amplitude,
// the ledge its drop; the ledge its edge where the bumps take their
// wavelength.
function groundAmplitude() {
  return ui.ground === 'slope' ? ui.slopeAngle : ui.ground === 'ledge' ? ui.ledgeDrop : ui.bumpAmplitude;
}
function groundWavelength() {
  return ui.ground === 'ledge' ? ui.ledgeEdge : ui.bumpWavelength;
}

function applyGround() {
  lab.setGround(GROUNDS.indexOf(ui.ground), groundAmplitude(), groundWavelength());
  // The most slide, burying and hanging are the new ground's from here.
  lab.measureReset();
  if (last) buildGround(true);
}

// The obstacle, ahead of the Mech where it stands now.
function placeObstacle() {
  lab.obstacle(ui.obstacle, ui.obstacleDistance);
}

// The obstacle drawn where the module holds it: a wall a slab across the
// way, a Mech a column behind its face.
let obstacleMesh = null;
let drawnObstacle = 'null';
function drawObstacle(o) {
  if (obstacleMesh) {
    scene.remove(obstacleMesh);
    obstacleMesh.geometry.dispose();
    obstacleMesh = null;
  }
  if (!o) return;
  // Another Mech: a column the chassis's own collision radius (a twin),
  // which the drive stops short of by the sum of the two.
  const radius = info?.collision_radius || 350;
  const geometry = o.wall
    ? new THREE.BoxGeometry(3000, 1600, 120)
    : new THREE.CylinderGeometry(radius, radius, 1100, 24);
  const mesh = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color: o.wall ? 0x9a8f80 : 0x6f7f95, roughness: 0.8 }));
  const back = o.wall ? 60 : radius;
  const x = o.at[0] - o.normal[0] * back;
  const z = o.at[1] - o.normal[1] * back;
  mesh.position.set(x, lab.groundHeight(x, z) + (o.wall ? 800 : 550), z);
  mesh.rotation.y = Math.atan2(o.normal[0], o.normal[1]);
  scene.add(mesh);
  obstacleMesh = mesh;
}

function present(r) {
  placeParts(lab.matrices());
  if (JSON.stringify(r.obstacle ?? null) !== drawnObstacle) {
    drawnObstacle = JSON.stringify(r.obstacle ?? null);
    drawObstacle(r.obstacle);
  }
  drawOverlays(r);
  drawReadouts(r);
  drawChart();
  buildGround();
  follow(r);
}

const followed = new THREE.Vector3();
let followReady = false;
function follow(r) {
  const at = new THREE.Vector3(r.pelvis[0], r.pelvis[1] * 0.6 + r.ground * 0.4, r.pelvis[2]);
  if (!followReady) {
    followed.copy(at);
    followReady = true;
    setView(ui.view);
    return;
  }
  if (!ui.follow) return;
  const delta = at.clone().sub(followed);
  followed.copy(at);
  camera.position.add(delta);
  controls.target.add(delta);
}

function setView(view) {
  if (!last || !info) return;
  const r = last;
  const h = (r.heading * Math.PI) / 180;
  const fwd = new THREE.Vector3(Math.sin(h), 0, Math.cos(h));
  const left = new THREE.Vector3(Math.cos(h), 0, -Math.sin(h));
  const size = Math.max(info.max_y, 600);
  const target = new THREE.Vector3(r.pelvis[0], r.ground + size * 0.45, r.pelvis[2]);
  if (ui.ghost && ui.ghostMode === 'beside') target.addScaledVector(left, ghostAcross() * 0.5);
  const d = size * 3.4;
  const at = {
    'three-quarter': fwd.clone().multiplyScalar(0.55).addScaledVector(left, 0.8).setY(0.35),
    side: left.clone().setY(0.08),
    'side (right)': left.clone().negate().setY(0.08),
    front: fwd.clone().setY(0.12),
    back: fwd.clone().negate().setY(0.15),
    top: new THREE.Vector3(0.001, 1, 0),
  }[view];
  controls.target.copy(target);
  camera.position.copy(target).addScaledVector(at.normalize(), d);
  followed.set(r.pelvis[0], r.pelvis[1] * 0.6 + r.ground * 0.4, r.pelvis[2]);
}

// ------------------------------------------------------------------ chassis

async function fetchBytes(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: ${res.status}`);
  return new Uint8Array(await res.arrayBuffer());
}

let remadeFor = null;
async function selectChassis(name) {
  info = lab.select(name);
  const g = lab.geometry();
  buildArchive(g.floats);
  remadeParts = [];
  remadeFor = null;
  ui.topSpeed = Math.round(stockTop() * (ui.stockShare ?? 1));
  if (remadeCtrl) remadeCtrl.enable(REMADE.includes(name));
  if (ui.remade && REMADE.includes(name)) await loadRemade(name);
  else ui.remade = false;
  populate();
  lab.setTuning(tuning);
  followReady = false;
  if (driveInfo.simulated || ui.drive === 'simulation') applyDrive();
  resetWalk();
  refreshGui();
}

async function loadRemade(name) {
  if (remadeFor !== name) {
    status(`reading the remade ${name}...`);
    const [manifest, glb] = await Promise.all([
      fetchBytes(`/remake/${name}/remake.json`),
      fetchBytes(`/remake/${name}/model.glb`),
    ]);
    const { info: r, floats } = lab.remade(manifest, glb);
    buildRemade(floats, name);
    remadeFor = name;
    console.log(`remade ${name}:`, r);
    status(null);
    // Its package's own walk (`remake.json`'s `gait`, the Crab's) on the
    // sliders, as the game walks it; *defaults* returns every field.
    const own = Object.entries(r.gait ?? {}).filter(([k]) => k in tuning);
    if (own.length) {
      for (const [k, v] of own) tuning[k] = v;
      lab.setTuning(tuning);
      refreshGui();
      save();
      status(`${name}'s own walk: ${own.map(([k, v]) => `${k} ${v}`).join(', ')}`);
      setTimeout(() => status(null), 4000);
    }
  }
  lab.useRemade(true);
}

async function setRemade(on) {
  try {
    if (on && REMADE.includes(ui.chassis)) await loadRemade(ui.chassis);
    else {
      ui.remade = false;
      lab.useRemade(false);
    }
  } catch (e) {
    ui.remade = false;
    lab.useRemade(false);
    status(`the remade package: ${e.message}`, true);
    setTimeout(() => status(null), 4000);
  }
  populate();
  resetWalk();
  refreshGui();
}

// ------------------------------------------------------------------ export

function rustFloat(v) {
  const s = String(Math.round(v * 1e6) / 1e6);
  return /[.eE]/.test(s) ? s : `${s}.0`;
}
function exportText() {
  const value = (f) => tuning[f.name] ?? f.default;
  const changed = fields.filter((f) => Math.fround(value(f)) !== Math.fround(f.default));
  const NL = '\n';
  const line = (f) => `    ${f.name}: ${rustFloat(value(f))},`;
  const body = fields.map(line).join(NL);
  const short = changed.length
    ? `Tuning {${NL}${changed.map(line).join(NL)}${NL}    ..Tuning::default()${NL}}`
    : 'Tuning::default()';
  const levers = changed.map((f) => `${f.lever}=${rustFloat(value(f))}`).join(NL);
  const fly = changed.map((f) => `${f.lever}='${rustFloat(value(f))}'`).join('; ');
  const names = (list) => list.map((f) => f.name).join(', ');
  return [
    `// changed from the game's defaults: ${changed.length ? names(changed) : 'none'}`,
    short,
    '',
    '// every field',
    `Tuning {${NL}${body}${NL}}`,
    '',
    '# the changed fields as the levers the client reads (mech_gait::TUNING_LEVERS)',
    levers,
    changed.length ? `# Fly-City.ps1 -Levers @{ ${fly} }` : '',
  ].join(NL);
}
async function copy(text) {
  const box = document.getElementById('export');
  box.value = text;
  box.style.display = 'block';
  try {
    await navigator.clipboard.writeText(text);
    status('copied to the clipboard');
  } catch {
    status('select the text and copy it');
  }
  setTimeout(() => status(null), 1500);
}

// ------------------------------------------------------------------ gui

let gui;
let remadeCtrl;
const controllers = [];
function refreshGui() {
  for (const c of controllers) c.updateDisplay();
}

function buildGui(names) {
  gui = new GUI({ title: 'Mech IK lab' });
  const add = (folder, ...args) => {
    const c = folder.add(...args);
    controllers.push(c);
    return c;
  };
  const mech = gui.addFolder('Mech');
  add(mech, ui, 'chassis', names).name('chassis').onChange((v) => {
    save();
    selectChassis(v).catch((e) => status(e.message, true));
  });
  remadeCtrl = add(mech, ui, 'remade').name('remade package').onChange((v) => {
    save();
    setRemade(v);
  });
  add(mech, ui, 'colours', ['archive', 'legs']).name('archive colours').onChange(() => {
    applyColours();
    save();
  });
  mech.add({ reset: () => resetWalk() }, 'reset').name('start the walk again');

  const drive = gui.addFolder('Drive');
  add(drive, ui, 'throttle', -1, 1, 0.01).name('throttle (- reverse)');
  add(drive, ui, 'turn', -1, 1, 0.01).name('turn in place');
  add(drive, ui, 'turnRate', 0, 120, 1).name('turn rate at full, deg/s').onChange(save);
  add(drive, ui, 'lag', 0, 1, 0.01).name('speed ramp, s (0: along the heading)').onChange(save);
  add(drive, ui, 'topSpeed', 50, 4000, 1).name('top speed, u/s').onChange(() => {
    ui.stockShare = ui.topSpeed / Math.max(1, stockTop());
    save();
  });
  add(drive, ui, 'reverseShare', 0.1, 1, 0.01).name('reverse top, share').onChange(save);
  add(drive, ui, 'rampRate', 0.05, 5, 0.01).name('throttle ramp, /s').onChange(save);
  add(drive, ui, 'drive', ['lab', 'simulation']).name('drive').onChange(() => {
    applyDrive();
    save();
  });
  add(drive, ui, 'jets', JETS).name('jets held (simulation)');
  drive.add({ jump }, 'jump').name('jump (jets up for the time below)');
  add(drive, ui, 'jumpSeconds', 0.1, 10, 0.1).name('jump: seconds').onChange(save);
  add(drive, ui, 'gravity', 0.3, 1.2, 0.05).name('gravity (map multiplier)').onChange(() => {
    applyDrive();
    save();
  });
  add(drive, ui, 'jumpRating', 0, 12, 1).name('jump rating (0: stock)').onChange(() => {
    applyDrive();
    save();
  });
  add(drive, ui, 'obstacle', ['none', 'wall', 'mech']).name('obstacle ahead').onChange(placeObstacle);
  add(drive, ui, 'obstacleDistance', 200, 6000, 10).name('obstacle: distance').onChange(placeObstacle);
  drive
    .add(
      {
        stop: () => {
          programAt = -1;
          ui.program = 'off';
          ui.throttle = 0;
          ui.turn = 0;
          refreshGui();
        },
      },
      'stop',
    )
    .name('stop');
  drive
    .add(
      {
        bench: () => {
          resetWalk();
          programAt = simTime;
          ui.program = 'running';
          refreshGui();
        },
      },
      'bench',
    )
    .name("run the bench's program");
  add(drive, ui, 'program').name('program').listen().disable();

  const time = gui.addFolder('Time');
  add(time, ui, 'paused').name('paused');
  time
    .add(
      {
        step: () => {
          ui.paused = true;
          refreshGui();
          const r = simStep();
          if (r) present(r);
        },
      },
      'step',
    )
    .name('single step (1/60 s)');
  add(time, ui, 'slowmo', 0.05, 1, 0.01).name('slow motion').onChange(save);

  const ground = gui.addFolder('Ground');
  add(ground, ui, 'ground', GROUNDS).name('ground').onChange(() => {
    applyGround();
    save();
  });
  add(ground, ui, 'bumpAmplitude', 0, 300, 1).name('bumps: amplitude').onChange(() => {
    applyGround();
    save();
  });
  add(ground, ui, 'bumpWavelength', 200, 6000, 10).name('bumps: wavelength').onChange(() => {
    applyGround();
    save();
  });
  add(ground, ui, 'slopeAngle', -45, 45, 1).name('slope: degrees down').onChange(() => {
    applyGround();
    save();
  });
  add(ground, ui, 'ledgeDrop', 0, 3000, 10).name('ledge: drop').onChange(() => {
    applyGround();
    save();
  });
  add(ground, ui, 'ledgeEdge', -400, 400, 1).name('ledge: edge across').onChange(() => {
    applyGround();
    save();
  });

  // The tuning, a folder a behaviour.
  const folders = new Map();
  for (const f of fields) {
    if (!folders.has(f.folder)) folders.set(f.folder, gui.addFolder(f.folder));
    if (!(f.name in tuning)) tuning[f.name] = f.default;
    add(folders.get(f.folder), tuning, f.name, f.min, f.max, f.step)
      .name(f.name)
      .onChange(() => {
        lab.setTuning(tuning);
        save();
      })
      .domElement.title = `${f.help} (game default ${f.default}${f.lever ? `, ${f.lever}` : ''})`;
  }
  for (const name of [
    'cadence and stride',
    'body: bob, lean, height',
    'feet: stance, swing, plant',
    'turning, slopes, stops',
  ])
    if (!folders.has(name)) gui.addFolder(name).add({ none: 'nothing tunable yet' }, 'none').disable();
  const ex = gui.addFolder('Export');
  ex.add({ copy: () => copy(exportText()) }, 'copy').name('copy Tuning and levers');
  ex.add(
    {
      reset: () => {
        for (const f of fields) tuning[f.name] = f.default;
        lab.setTuning(tuning);
        refreshGui();
        save();
      },
    },
    'reset',
  ).name("reset to the game's defaults");
  ex.add({ hide: () => (document.getElementById('export').style.display = 'none') }, 'hide').name('hide the export text');

  // Below the tuning, closed: what is set once.
  const ghostF = gui.addFolder('Recovered ghost').close();
  add(ghostF, ui, 'ghost').name('show').onChange(save);
  add(ghostF, ui, 'ghostMode', ['beside', 'overlaid']).name('place').onChange(() => {
    applyOptions();
    save();
  });
  add(ghostF, ui, 'ghostOpacity', 0.05, 1, 0.01).name('opacity').onChange(() => {
    applyOptions();
    save();
  });

  const over = gui.addFolder('Overlays').close();
  for (const [k, n] of [
    ['footholds', 'footholds, locks, clamps'],
    ['trails', 'foot trails'],
    ['path', "the body's path"],
    ['chart', 'height chart'],
    ['readouts', 'readouts'],
  ])
    add(over, ui, k).name(n).onChange(save);

  const cam = gui.addFolder('Camera').close();
  add(cam, ui, 'follow').name('follow the Mech').onChange(save);
  add(cam, ui, 'view', ['three-quarter', 'side', 'side (right)', 'front', 'back', 'top']).name('view').onChange((v) => {
    setView(v);
    save();
  });
}

// ------------------------------------------------------------------ remote

// The agent's remote (serve.mjs's /control, remote.mjs): it sets the tuning
// and the settings as the owner watches, and reads the readouts and a still
// back. Each change shows a moment in the status line.
const NO_REMOTE = new URLSearchParams(location.search).has('noremote');

function coerce(current, v) {
  if (typeof current === 'number') return Number(v);
  if (typeof current === 'boolean') return v === true || v === 'true' || v === '1' || v === 1;
  return String(v);
}

async function remote(cmd) {
  const said = [];
  for (const [k, v] of Object.entries(cmd.tuning ?? {})) {
    if (!(k in tuning)) throw new Error(`no tuning field ${k}`);
    const n = Number(v);
    if (!Number.isFinite(n)) throw new Error(`${k}: ${v} is not a number`);
    said.push(`${k} ${fmt(tuning[k], 3)} -> ${fmt(n, 3)}`);
    tuning[k] = n;
  }
  if (cmd.tuning) lab.setTuning(tuning);
  for (const [k, raw] of Object.entries(cmd.ui ?? {})) {
    if (!(k in ui)) throw new Error(`no setting ${k}`);
    const v = coerce(ui[k], raw);
    said.push(`${k} ${v}`);
    ui[k] = v;
    if (k === 'chassis') await selectChassis(v);
    else if (k === 'remade') await setRemade(v);
    else if (['ground', 'bumpAmplitude', 'bumpWavelength', 'slopeAngle', 'ledgeDrop', 'ledgeEdge'].includes(k)) applyGround();
    else if (['ghostMode', 'ghostOpacity'].includes(k)) applyOptions();
    else if (k === 'colours') applyColours();
    else if (k === 'view') setView(v);
    else if (k === 'topSpeed') ui.stockShare = ui.topSpeed / Math.max(1, stockTop());
    else if (k === 'obstacle' || k === 'obstacleDistance') placeObstacle();
    else if (['drive', 'gravity', 'jumpRating'].includes(k)) applyDrive();
    else if (k === 'throttle' || k === 'turn') {
      programAt = -1;
      ui.program = 'off';
    }
  }
  switch (cmd.action) {
    case undefined:
      break;
    case 'reset':
      resetWalk();
      break;
    case 'jump':
      jump();
      break;
    case 'bench':
      resetWalk();
      programAt = simTime;
      ui.program = 'running';
      break;
    case 'stop':
      programAt = -1;
      ui.program = 'off';
      ui.throttle = 0;
      ui.turn = 0;
      break;
    case 'defaults':
      for (const f of fields) tuning[f.name] = f.default;
      lab.setTuning(tuning);
      break;
    case 'step': {
      ui.paused = true;
      let r = null;
      for (let k = 0; k < (cmd.frames ?? 1); k++) r = simStep() ?? r;
      if (r) present(r);
      break;
    }
    case 'reload':
      // A rebuilt module: the settings and tuning are saved, so the page
      // comes back as it was.
      try {
        localStorage.setItem(STORE, JSON.stringify({ ui: persisted(), tuning }));
      } catch {
        // Without storage it comes back on its defaults.
      }
      location.reload();
      return;
    case 'snapshot':
      renderer.render(scene, camera);
      renderer.domElement.toBlob((blob) =>
        fetch('/control/snapshot', { method: 'POST', headers: { 'content-type': 'image/png' }, body: blob }),
      );
      return;
    default:
      throw new Error(`no action ${cmd.action}`);
  }
  if (cmd.action) said.push(cmd.action);
  refreshGui();
  save();
  if (said.length) {
    status(`remote: ${said.join(', ')}`);
    clearTimeout(remote.timer);
    remote.timer = setTimeout(() => status(null), 3000);
  }
  postState();
}

function postState() {
  if (!last || !info) return;
  const body = JSON.stringify({
    ui: { ...ui },
    tuning: { ...tuning },
    defaults: Object.fromEntries(fields.map((f) => [f.name, f.default])),
    time: simTime,
    readouts: measure(last),
  });
  fetch('/control/state', { method: 'POST', headers: { 'content-type': 'application/json' }, body }).catch(() => {});
}

function connectRemote() {
  if (NO_REMOTE) return;
  const events = new EventSource('/control/events');
  events.onmessage = (e) => {
    let cmd;
    try {
      cmd = JSON.parse(e.data);
    } catch {
      return;
    }
    remote(cmd).catch((err) => {
      status(`remote: ${err.message}`, true);
      setTimeout(() => status(null), 4000);
    });
  };
  setInterval(postState, 250);
}

// ------------------------------------------------------------------ loop

let then = performance.now();
let carry = 0;
function frame(now) {
  requestAnimationFrame(frame);
  const real = Math.min((now - then) / 1000, 0.1);
  then = now;
  if (lab && info && !ui.paused) {
    carry += real * ui.slowmo;
    let r = null;
    let n = 0;
    while (carry >= DT && n < 6) {
      r = simStep() ?? r;
      carry -= DT;
      n++;
    }
    if (carry > DT) carry = 0;
    if (r) present(r);
  }
  controls.update();
  renderer.render(scene, camera);
}

// For a headless check: advance the walk by `seconds` at once and draw.
async function advance(seconds) {
  let r = null;
  for (let k = 0; k < Math.round(seconds / DT); k++) r = simStep() ?? r;
  if (r) present(r);
  controls.update();
  renderer.render(scene, camera);
  return r;
}

async function main() {
  const stored = load();
  Object.assign(ui, stored.ui ?? {});
  ui.program = 'off';
  ui.throttle = 0;
  ui.turn = 0;
  const params = new URLSearchParams(location.search);
  for (const [k, v] of params) {
    if (!(k in ui)) continue;
    ui[k] = typeof ui[k] === 'number' ? Number(v) : typeof ui[k] === 'boolean' ? v === '1' || v === 'true' : v;
  }
  status('loading the lab module...');
  lab = await instantiate(await fetchBytes('pkg/ik_lab.wasm'));
  status('reading the archive (52 MB)...');
  const archive = await fetchBytes('/archive/MW2.PRJ');
  status('finding the walking chassis...');
  await new Promise((r) => setTimeout(r, 0));
  const loaded = lab.loadArchive(archive, [], true);
  // The module's numbers are f32: shown to six digits, which round back
  // to the same f32.
  const six = (v) => Number(Math.fround(v).toPrecision(6));
  fields = lab.tuningFields().map((f) => ({
    ...f,
    min: six(f.min),
    max: six(f.max),
    step: six(f.step),
    default: six(f.default),
    value: six(f.value),
  }));
  tuning = Object.fromEntries(fields.map((f) => [f.name, f.default]));
  for (const [k, v] of Object.entries(stored.tuning ?? {})) if (k in tuning && Number.isFinite(v)) tuning[k] = v;
  if (!loaded.chassis.includes(ui.chassis)) ui.chassis = loaded.chassis.includes('catapult') ? 'catapult' : loaded.chassis[0];
  buildGui(loaded.chassis);
  lab.setGround(GROUNDS.indexOf(ui.ground), groundAmplitude(), groundWavelength());
  await selectChassis(ui.chassis);
  applyDrive();
  status(null);
  console.log(`ik lab: ${loaded.chassis.length} walking chassis, ${loaded.images} images bound`);
  connectRemote();
  window.ikLab.ready = true;
}

window.ikLab = {
  ready: false,
  ui,
  get last() {
    return last;
  },
  advance,
  setView,
  selectChassis: async (n) => {
    ui.chassis = n;
    await selectChassis(n);
    refreshGui();
  },
  setRemade: (on) => {
    ui.remade = on;
    return setRemade(on);
  },
  setGround: (g) => {
    ui.ground = g;
    applyGround();
    refreshGui();
  },
  runBench: () => {
    resetWalk();
    programAt = simTime;
    ui.program = 'running';
  },
  exportText: () => exportText(),
  setTuning: (values) => {
    Object.assign(tuning, values);
    lab.setTuning(tuning);
    refreshGui();
  },
};

requestAnimationFrame(frame);
main().catch((e) => {
  console.error(e);
  status(`the lab did not start: ${e.message}`, true);
});

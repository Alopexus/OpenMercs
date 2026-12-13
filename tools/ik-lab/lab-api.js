// The lab module's C ABI, wrapped for the page (lab.js) and the check
// (check.mjs). No bindings generator: strings and bytes go in through
// lab_alloc, results come back as a JSON text and an f32 array.

const encoder = new TextEncoder();
const decoder = new TextDecoder();

// The one import: the page's clock, for the gait's own solve time.
const imports = { env: { lab_now: () => performance.now() } };

export async function instantiate(source) {
  const { instance } =
    source instanceof WebAssembly.Module
      ? { instance: await WebAssembly.instantiate(source, imports) }
      : await WebAssembly.instantiate(source, imports);
  return new LabModule(instance.exports);
}

export class LabModule {
  constructor(exports) {
    this.x = exports;
  }

  get memory() {
    return this.x.memory;
  }

  // Copy bytes into the module; returns [ptr, len]. The caller frees it
  // (unless a call takes it).
  put(bytes) {
    const len = bytes.length;
    const ptr = this.x.lab_alloc(len);
    new Uint8Array(this.memory.buffer, ptr, len).set(bytes);
    return [ptr, len];
  }

  free([ptr, len]) {
    this.x.lab_free(ptr, len);
  }

  withText(s, f) {
    const block = this.put(encoder.encode(s));
    try {
      return f(block[0], block[1]);
    } finally {
      this.free(block);
    }
  }

  text() {
    const ptr = this.x.lab_text_ptr();
    const len = this.x.lab_text_len();
    return decoder.decode(new Uint8Array(this.memory.buffer, ptr, len).slice());
  }

  json() {
    const t = this.text();
    return t ? JSON.parse(t) : null;
  }

  // A view of the float buffer: valid until the next call.
  floats() {
    const ptr = this.x.lab_floats_ptr();
    const len = this.x.lab_floats_len();
    return new Float32Array(this.memory.buffer, ptr, len);
  }

  // The archive is handed over: the module keeps its copy.
  loadArchive(bytes, names = [], colours = true) {
    const [ptr, len] = this.put(bytes);
    const n = this.withText(JSON.stringify(names), (p, l) =>
      this.x.lab_load_archive(ptr, len, p, l, colours ? 1 : 0),
    );
    const out = this.json();
    if (!n) throw new Error(out?.error ?? 'the archive did not load');
    return out;
  }

  select(name) {
    const ok = this.withText(name, (p, l) => this.x.lab_select(p, l));
    const out = this.json();
    if (!ok) throw new Error(out?.error ?? `${name} did not load`);
    return out;
  }

  geometry() {
    this.x.lab_geometry();
    return { info: this.json(), floats: this.floats().slice() };
  }

  remade(manifestBytes, glbBytes) {
    const a = this.put(manifestBytes);
    const b = this.put(glbBytes);
    try {
      const ok = this.x.lab_remade(a[0], a[1], b[0], b[1]);
      const out = this.json();
      if (!ok) throw new Error(out?.error ?? 'the package did not load');
      return { info: out, floats: this.floats().slice() };
    } finally {
      this.free(a);
      this.free(b);
    }
  }

  useRemade(on) {
    return this.x.lab_use_remade(on ? 1 : 0) !== 0;
  }

  reset() {
    this.x.lab_reset();
  }

  // Something to run into, `distance` ahead across the heading: 'wall',
  // 'mech' or 'none' (`lab_obstacle`).
  obstacle(kind, distance = 1500) {
    this.x.lab_obstacle(kind === 'wall' ? 1 : kind === 'mech' ? 2 : 0, distance);
  }

  measureReset() {
    this.x.lab_measure_reset();
  }

  setOptions({ liftOrigin = true, ghostOffset = 0 } = {}) {
    this.x.lab_set_options(liftOrigin ? 1 : 0, ghostOffset);
  }

  // kind: 0 flat, 1 ramp, 2 steps, 3 hill, 4 bumps.
  setGround(kind, amplitude = 0, wavelength = 1000) {
    this.x.lab_set_ground(kind, amplitude, wavelength);
  }

  groundGrid(x0, z0, step, nx, nz) {
    this.x.lab_ground_grid(x0, z0, step, nx, nz);
    return this.floats().slice();
  }

  groundHeight(x, z) {
    return this.x.lab_ground_height(x, z);
  }

  runShare(ramp) {
    return this.x.lab_run_share(ramp);
  }

  tuningFields() {
    this.x.lab_tuning_fields();
    return this.json();
  }

  setTuning(values) {
    this.withText(JSON.stringify(values), (p, l) => this.x.lab_set_tuning(p, l));
    return this.json();
  }

  // One frame. Returns the readout; matrices() then gives the poses. `lag`,
  // seconds: zero drives along the heading at once (the corpus's); 0.5 is the
  // simulation's speed ramp, the velocity trailing a turning heading.
  step(dt, speed, turnRate, runShare, throttleRamp, lag = 0) {
    if (!this.x.lab_step(dt, speed, turnRate, runShare, throttleRamp, lag)) return null;
    return this.json();
  }

  matrices() {
    return this.floats();
  }

  // The drive: the simulation's own `MechState` (its throttle ramp, turn,
  // jets, gravity, walk-off and fall, read from `controls`) or, the default,
  // the lab's (`step`'s speed and turn). `gravity` the map's multiplier,
  // `climbDivisor` 0 for 50,000, `jumpRating` 0 for the chassis's own. The
  // Mech starts again where it stands. Returns its drive's numbers.
  setDrive({ simulated = false, gravity = 1, climbDivisor = 0, jumpRating = 0 } = {}) {
    this.x.lab_set_drive(simulated ? 1 : 0, gravity, climbDivisor, jumpRating);
    return this.json();
  }

  // The slope pull (RULE 99, ADR 0174) under the simulation's drive, as the
  // game drives since round eleven; off by default. Kept across setDrive.
  slopePull(on) {
    if (!this.x.lab_slope_pull) {
      if (on) throw new Error('this module has no slope pull (built before round twelve)');
      return false;
    }
    return this.x.lab_slope_pull(on ? 1 : 0) !== 0;
  }

  // The simulation drive's controls: throttle -1..1 (negative reverse), the
  // turn stick -1..1 (+1 turns +90 deg/s), the jets (a name of JETS).
  controls(throttle, turn, jets = 'off') {
    this.x.lab_controls(throttle, turn, Math.max(0, JETS.indexOf(jets)));
  }
}

export const JETS = ['off', 'up', 'forward', 'back', 'left', 'right'];

export const GROUNDS = ['flat', 'ramp', 'steps', 'hill', 'bumps', 'slope', 'ledge'];

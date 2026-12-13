// **The Enhanced plumes of smoke and fire** (item 9, `plumes.rs`): each
// plume a card the Enhanced world leaves out stood for, drawn as PUFFS
// lit soft particles. Stateless, as the Mechs' own flames are
// (`remade.wgsl`, `vs_effect`): each puff is placed by the clock, its
// index and the plume's seed alone, and a new generation of a puff draws
// new numbers, so nothing is stepped and nothing reaches the simulation.
// A smoke puff is shaded as a ball of smoke in the scene's sun and ambient;
// a flame adds its light and covers nothing, and lights the smoke over it
// from below. Premultiplied over the world, tested against its depth and
// not written to it. Archive units (centimetres), about the eye.

struct Frame {
    // The projection times the view's rotation, with the depth mapped into
    // the viewport's range: positions reach it about the eye.
    view_projection: mat4x4<f32>,
    // xyz: the view's forward, world axes; w: the mission's clock, seconds.
    forward: vec4<f32>,
    // xyz: the view's up; w: unused.
    up: vec4<f32>,
    // xyz: the way the sun's light travels; w: 1 with a sun.
    sun: vec4<f32>,
    sun_colour: vec4<f32>,
    // The second authored light, the fill (the ground's bounce), as the sun.
    fill: vec4<f32>,
    fill_colour: vec4<f32>,
    ambient: vec4<f32>,
    // x: the fog's complete distance (<= 0: none), y: its scale, z: 1 when
    // the pass is fogged at all; w: its ramp (N11, `fog_ramped`).
    fog: vec4<f32>,
    fog_colour: vec4<f32>,
    // xz: which way the smoke drifts along the ground.
    wind: vec4<f32>,
    // The mist's layer of fog (ADR 0207): `fog_layer.wgsl`'s five rows.
    fog_layer: FogLayerTerms,
}

@group(0) @binding(0) var<uniform> frame: Frame;

const PUFFS: u32 = 48u;
// A fire's first FLAMES puffs are its flames, the rest its smoke.
const FLAMES: u32 = 28u;
const KIND_SMOKE: u32 = 0u;
const KIND_FIRE: u32 = 1u;
const KIND_SPRAY: u32 = 2u;
const KIND_SPLASH: u32 = 3u;
const KIND_DUST: u32 = 4u;
const KIND_MARK: u32 = 5u;
const KIND_EXPLOSION: u32 = 6u;
const KIND_STREAK: u32 = 7u;
// **A burning brand's flame** (item 13): STREAK_PUFFS soft fire puffs from
// the base back along the brand's way for W, H thick at the head and
// thinning to a third, white-yellow at the head cooling to orange-red at
// the tail, flickering.
const STREAK_PUFFS: u32 = 16u;
// **One ball of smoke** (item 13): its colour in the kind word's upper
// three bytes, W across, covering H thousandths; a trail's, the client
// placing each.
const KIND_PUFF: u32 = 8u;
// A puff nearer the eye than NEAR_FADE.x is not drawn, one beyond .y whole.
const NEAR_FADE: vec2<f32> = vec2<f32>(150.0, 600.0);
// **A shockwave** (item 13): every puff on a ring racing out along the
// ground to W across in SHOCK_LIFE seconds, fast then slowing, low and
// thickening as it goes, then thinning away; the ground's colour in the
// kind word's upper bytes, a little lighter, as dust is.
const KIND_SHOCK: u32 = 9u;
// **A PPC's sear** (item 13): one flat patch, its rim a ragged ring of
// blue-white light fading over SEAR_LIFE seconds.
const KIND_SEAR: u32 = 10u;
const SEAR_LIFE: f32 = 3.0;
const SEAR_SPREAD: f32 = 0.8;
// **A PPC's strike** (the owner, after its arcs: "a large number of white
// sparks out from the impact point ... a very bright almost white flash at
// the impact point of a PPC that decays over half a second"): its flash
// nearly white, fading over PPC_FLASH_LIFE; then SPARK_PUFFS white sparks,
// each a streak along its own flight, falling, burning out in SPARK_LIFE
// seconds; the rest its blue glow, no smoke. Bit 9 of the kind word makes
// a plume all sparks, a PPC's second and third.
const PPC_FLASH_LIFE: f32 = 0.5;
const SPARK_PUFFS: u32 = 34u;
const SPARK_LIFE: vec2<f32> = vec2<f32>(0.25, 0.75);
const SPARK_FALL: f32 = 980.0;
const ELECTRIC_BLUE: vec3<f32> = vec3<f32>(0.5, 0.72, 1.0);
// An autocannon shell's sparks (item 13), bit 9 on an explosion not
// electric: hot orange.
const SHELL_SPARK: vec3<f32> = vec3<f32>(1.0, 0.62, 0.22);
// **A Gauss slug's strike** (item 13; the owner: "Heavy kinetic hit", then
// "a lot of sparks at the impact point"): no fire. Its first GAUSS_FLASH
// puffs a hard white-blue flash W across, gone in GAUSS_FLASH_LIFE; the rest
// hot sparks and fragments, each a streak along its flight, thrown from the
// strike in a cone about the kind word's way (a streak's bearing and climb)
// as wide as H (0 a line, 1 all round), fast, falling, white-yellow cooling
// to orange, one in four a dull fragment, out within GAUSS_SPARK_LIFE. A
// negative H is a muzzle's sparks (an autocannon's, now and then): no flash,
// MUZZLE_SPARKS of them in a cone as wide as -H.
const MUZZLE_SPARKS: u32 = 16u;
// **A flamer's blob of fire** (the projectiles' rework): W across, H its
// life's share. JET_FLAMES puffs of churning flame (the explosions' jagged
// shading), each flaring and dying in turn every 0.15 to 0.3 s at a new
// place in the blob, rising a little, cooling white-yellow to orange to deep
// red over its life and fading at its end; then JET_SMOKE puffs of smoke
// trailing back along its way, thickening as it ages, lit by the fire.
const JET_FLAMES: u32 = 12u;
const JET_SMOKE: u32 = 6u;
const KIND_GAUSS: u32 = 11u;
const GAUSS_FLASH: u32 = 3u;
const GAUSS_FLASH_LIFE: f32 = 0.15;
const GAUSS_SPARK_LIFE: vec2<f32> = vec2<f32>(0.3, 0.9);
// **A laser's or a machine gun's hit** (item 13; the owner: "Lasers,
// Machine guns and AMS"): its tick in the seed, its colour in the kind
// word's upper three bytes, W across; H the laser's size and one, 0 a round
// on the ground, -1 a round in the air. A laser's first puff a glowing burn
// in its beam's colour, fading over HIT_BURN_LIFE; then HIT_MOLTEN molten
// sparks, slow and falling; then HIT_WISP puffs of a grey wisp rising for
// HIT_WISP_LIFE. A round's HIT_TICKS sparks (the owner: "The machine gun
// could throw some sparks on impact"), gone within 0.3 s, on the ground
// HIT_KICK puffs of dust in its colour, and a flash.
const KIND_HIT: u32 = 12u;
// **A laser's bolt as a beam** (the projectiles' rework; the owner: "need
// to be emissive"): its colour in the kind word's upper three bytes, its way
// in the seed's low 24 bits (a streak's bearing and climb, 12 bits each), a
// flicker's phase in the top 8; W long back from the base, H its core's
// half-thickness. Three puffs, each stretched along it: the white-hot core,
// a halo of its colour BEAM_HALO times as wide, a faint glow BEAM_GLOW times.
const KIND_BEAM: u32 = 13u;
const BEAM_HALO: f32 = 3.5;
const BEAM_GLOW: f32 = 9.0;
// **A PPC's bolt or a Gauss slug** (the projectiles' rework): bit 8 of the
// kind word a PPC's; the way in the seed as a beam's; W its trail behind
// the base, H its core's thickness. A Gauss slug (the owner: "quite small
// ... accelerated by the rifle at immense speed"): a white-hot slug, a glow
// round it, a bright streak no longer than SLUG_STREAK and a faint
// ionisation trail the whole W, both fading to their tails. A PPC (his
// MechWarrior 5 screenshot): a bright blue-white head and its glow, a beam
// trailing the whole W, its core and halo fading to their tail, and
// PPC_ARCS jagged arcs of PPC_SEGMENTS segments each twisting round it,
// struck anew every PPC_CRACKLE seconds.
const SLUG_STREAK: f32 = 5000.0;
const PPC_ARCS: u32 = 3u;
const PPC_SEGMENTS: u32 = 12u;
const PPC_CRACKLE: f32 = 0.04;
const PPC_BLUE: vec3<f32> = vec3<f32>(0.55, 0.72, 1.0);
// **A PPC's plasma ball** (the owner: "a light blue pulsating ball of
// concentrated energy with small arcing electrical tendrils similar in
// appearance to a plasma globe"): its core H x 2.4 across, pulsing at
// GLOBE_PULSE a second, a soft glow round it, and GLOBE_TENDRILS tendrils of
// GLOBE_SEGMENTS segments each, from the core out to H x 6 to 9, each
// crawling to a new way every GLOBE_CRAWL seconds and struck anew every
// PPC_CRACKLE, brightest at their tips.
const GLOBE_PULSE: f32 = 9.0;
const GLOBE_TENDRILS: u32 = 7u;
const GLOBE_SEGMENTS: u32 = 6u;
const GLOBE_CRAWL: f32 = 0.12;
const GLOBE_BLUE: vec3<f32> = vec3<f32>(0.62, 0.85, 1.0);
// **A bright arc from a PPC's ball to what it passes** (the owner: "it
// should arc bright tendrils out towards the object as it's passing by"):
// ARC_STRANDS strands of ARC_SEGMENTS jagged segments from the ball to the
// point W away, meeting at both ends, struck anew every PPC_CRACKLE, and a
// spark of light where it lands.
const ARC_STRANDS: u32 = 2u;
const ARC_SEGMENTS: u32 = 10u;
const HIT_BURN_LIFE: f32 = 0.6;
const HIT_MOLTEN: u32 = 16u;
const HIT_WISP: u32 = 4u;
const HIT_WISP_LIFE: f32 = 2.0;
const HIT_TICKS: u32 = 10u;
const HIT_KICK: u32 = 4u;
const SHOCK_LIFE: f32 = 0.9;
// **An explosion** (item 13), thrown once from the tick in the seed, its
// fireball W across and its smoke rising H; bit 8 of the kind word makes it
// electric (a PPC's, blue-white, little smoke). The first EXPLOSION_FLASH
// puffs are the white-hot flash, gone in EXPLOSION_FLASH_LIFE; the next
// EXPLOSION_FIRE the fireball, each a jet of flame bursting out along its
// own way, drawn stretched along it up to EXPLOSION_JET times as long as
// it is wide and rounding as it slows (the owner, explosions v1, against
// MechCommander's star of flame: "real, substantial and exciting"), for
// EXPLOSION_FIRE_LIFE seconds, cooling from white-yellow through orange to
// deep red; the rest its smoke, born as the fireball cools and rising for
// EXPLOSION_SMOKE_LIFE, grey and thinning as it spreads, lit from below by
// the fire while low. The flash is no wider than EXPLOSION_FLASH_MOST. A
// wider one lasts longer, by the root of its width over 3.5 m, to three
// times.
const EXPLOSION_FLASH: u32 = 4u;
const EXPLOSION_FIRE: u32 = 24u;
const EXPLOSION_FLASH_LIFE: f32 = 0.12;
const EXPLOSION_FIRE_LIFE: vec2<f32> = vec2<f32>(0.45, 0.9);
const EXPLOSION_SMOKE_LIFE: vec2<f32> = vec2<f32>(3.5, 6.5);
const EXPLOSION_HEAT: f32 = 0.85;
const EXPLOSION_JET: f32 = 4.0;
const EXPLOSION_FLASH_MOST: f32 = 600.0;
const EXPLOSION_SMOKE_GREY: vec3<f32> = vec3<f32>(0.45, 0.44, 0.42);
const EXPLOSION_SMOKE_COVER: f32 = 0.42;
// **A nuke** (item 13, the scripted cNUKE; the owner: "a large fireball and
// mushroom cloud", at the kill sweep's scale, lingering about a minute):
// bit 10 of the explosion's kind word, its part in the four bits over it and
// the ground's colour in five bits a channel over those; W its fireball
// across, H its cloud's top. One flash, NUKE_FLASH puffs of part 0, gone in
// NUKE_FLASH_LIFE; the fireball (the rest of parts below NUKE_CAP) swelling
// over NUKE_BLOOM, rising to H x 0.8 with NUKE_RISE seconds' ease and
// spreading NUKE_SPREAD times wider as it goes, churning and cooling white
// to deep red over NUKE_COOL seconds; the cap (to NUKE_STEM), smoke rolling
// round a ring about the fireball, up its inside and down its outside, lit
// from within while it burns; the stem (to NUKE_SURGE), dust drawn up from
// the ground into it; and the base surge, dust rolling out along the ground
// to NUKE_SURGE_REACH x W. Drifting downwind after six seconds; thinning
// away from NUKE_FADE to NUKE_LIFE. The first blast, flash and fireball, is
// NUKE_BURST times as wide (the owner, the nuke's video: "The initial blast
// needs to be much larger"), held until the cap's spreading passes it.
const NUKE_BURST: f32 = 2.0;
const NUKE_FLASH: u32 = 6u;
const NUKE_CAP: u32 = 4u;
const NUKE_STEM: u32 = 10u;
const NUKE_SURGE: u32 = 14u;
const NUKE_FLASH_LIFE: f32 = 0.8;
const NUKE_BLOOM: f32 = 1.2;
const NUKE_RISE: f32 = 9.0;
const NUKE_SPREAD: f32 = 1.6;
const NUKE_COOL: f32 = 10.0;
const NUKE_ROLL: f32 = 0.35;
const NUKE_DRIFT: f32 = 0.025;
const NUKE_SURGE_REACH: f32 = 2.4;
const NUKE_FADE: f32 = 30.0;
const NUKE_LIFE: f32 = 60.0;
const NUKE_SMOKE: vec3<f32> = vec3<f32>(0.3, 0.26, 0.23);
const NUKE_SMOKE_LATE: vec3<f32> = vec3<f32>(0.55, 0.52, 0.5);
const NUKE_SMOKE_COVER: f32 = 0.7;
// **Soil and dust thrown up once** (item 13): its tick rides in the seed as
// a splash's does, its colour in the kind word's upper three bytes. Each
// puff lives DUST_LIFE x 0.5 to 1 seconds: the first DUST_COLUMN are thrown
// up the column, quick then hanging and sinking back, the rest a skirt
// rolling out over the ground; DUST_COVER at their thickest, a little
// lighter than the soil, as dust is. A cloud wider than DUST_WIDE lasts
// longer by as much, to three times as long: a building's.
const DUST_LIFE: f32 = 2.6;
const DUST_COLUMN: u32 = 30u;
const DUST_COVER: f32 = 0.7;
const DUST_LIGHTER: f32 = 1.15;
const DUST_WIDE: f32 = 300.0;
// **A blast mark** (item 13): one patch of soot lying on the ground, its
// tick in the seed; dark to MARK_DARK at its scorched middle, its burn
// reaching MARK_REACH of the patch's half width, wandering by its bearing,
// and MARK_SCRAPES scrapes cast out from the centre (the owner, v2: "a few
// lines cast from the centre indicating scrapes from the exploded
// munition"); lying MARK_LIE seconds and fading over MARK_FADE, lifted
// MARK_LIFT x W clear of the ground it lies on.
const MARK_DARK: f32 = 0.82;
const MARK_SOOT: vec3<f32> = vec3<f32>(0.035, 0.03, 0.028);
const MARK_LIE: f32 = 60.0;
const MARK_FADE: f32 = 5.0;
const MARK_LIFT: f32 = 0.03;
const MARK_REACH: vec2<f32> = vec2<f32>(0.42, 0.72);
const MARK_SCRAPES: u32 = 8u;
// **A splash thrown once** (item 11): its tick rides in the seed, so its
// age is the clock less that tick's time; each droplet of its column lives
// SPLASH_LIFE x 0.55 to 1 seconds, riding its share of a column thrown
// up its height that falls back and out; its last SPLASH_FROTH puffs are froth spreading
// across the water from its foot.
const SPLASH_LIFE: f32 = 1.6;
// A heavy body's entry (ADR 0218): its water flies at this share of the
// time gravity would give it, and its mist hangs this many flights.
const PLUNGE_PACE: f32 = 1.0;
const PLUNGE_MIST: f32 = 1.6;
// Its surge along the water hangs this many flights.
const PLUNGE_SURGE: f32 = 1.9;
const SPLASH_FROTH: u32 = 14u;
const TICKS_PER_SECOND: f32 = 181.0;
// **A Mech wading** (item 11): each droplet lives SPRAY_LIFE seconds, is
// thrown out from round the feet to SPRAY_REACH x W and up H in an arc that
// falls back, shrinking from SPRAY_SIZE.x to .y x W, white water lit as the
// smoke is with SPRAY_SHEEN of its own, covering SPRAY_COVER at its
// thickest.
const SPRAY_LIFE: vec2<f32> = vec2<f32>(0.45, 0.85);
const SPRAY_REACH: f32 = 0.55;
const SPRAY_SIZE: vec2<f32> = vec2<f32>(0.14, 0.06);
const SPRAY_COVER: f32 = 0.85;
// White water catches the light: its own brightness over the shading.
const SPRAY_SHEEN: f32 = 0.25;
const SPRAY_WHITE: vec3<f32> = vec3<f32>(0.86, 0.9, 0.94);

// **The tower's smoke**, in the card's height H and width W: a puff lives
// SMOKE_LIFE seconds (either end, by its seed), rises SMOKE_RISE x H,
// buoyant (fast first), leans SMOKE_LEAN x H downwind by its top, and
// swells from SMOKE_SIZE.x to .y x W; at its thickest it covers
// SMOKE_COVER. Its albedo is a grey in the frame's own values, the
// recovered card's, a little cool against the desert maps' yellow light;
// the light on it is taken DESATURATE towards its own grey.
const SMOKE_LIFE: vec2<f32> = vec2<f32>(7.0, 10.0);
const SMOKE_RISE: f32 = 1.7;
const SMOKE_LEAN: f32 = 0.8;
const SMOKE_SIZE: vec2<f32> = vec2<f32>(0.16, 0.62);
const SMOKE_COVER: f32 = 0.5;
const SMOKE_GREY: vec3<f32> = vec3<f32>(0.58, 0.6, 0.64);
const DESATURATE: f32 = 0.3;
// **A fire's flames and its smoke**: the card (40 m by 96 m on lut4 and
// mcc1) holds the flames low and the smoke over them, so a flame lives
// FLAME_LIFE seconds, licks up FLAME_RISE x H and shrinks from FLAME_SIZE.x
// to .y x W, a tongue FLAME_TALL times as tall as it is wide, at FLAME_HEAT;
// its smoke, darker and slower, rises from FIRE_SMOKE_FROM x H to
// FIRE_SMOKE_RISE x H above it, lit from below by FIRE_GLOW.
const FLAME_LIFE: vec2<f32> = vec2<f32>(0.7, 1.3);
const FLAME_RISE: f32 = 0.3;
const FLAME_SIZE: vec2<f32> = vec2<f32>(0.2, 0.06);
const FLAME_TALL: f32 = 1.8;
const FLAME_HEAT: f32 = 0.7;
const FIRE_SMOKE_LIFE: vec2<f32> = vec2<f32>(4.0, 6.0);
const FIRE_SMOKE_FROM: f32 = 0.25;
const FIRE_SMOKE_RISE: f32 = 1.2;
const FIRE_SMOKE_SIZE: vec2<f32> = vec2<f32>(0.2, 0.8);
const FIRE_SMOKE_COVER: f32 = 0.65;
const FIRE_SMOKE_GREY: vec3<f32> = vec3<f32>(0.28, 0.27, 0.26);
const FIRE_GLOW: vec3<f32> = vec3<f32>(1.0, 0.45, 0.12);
// **A fire going out** (ADR 0118; its out tick in the kind word's top 24
// bits, 0 burning on): no flame is born after it and fewer over the
// FIRE_GUTTER seconds before it, so the tongues thin out rather than
// shrink; its smoke is born on, thinning, for FIRE_SMOULDER seconds after;
// each puff born lives out its life. The flames' glow on the smoke fades
// with them. `debris.rs` keeps the plume until its last smoke is done.
const FIRE_GUTTER: f32 = 1.0;
const FIRE_SMOULDER: f32 = 2.5;

struct Plume {
    @location(0) base: vec3<f32>,
    // x: the card's width, y: its height.
    @location(1) size: vec2<f32>,
    // x: the kind, y: the seed.
    @location(2) kind_seed: vec2<u32>,
}

struct Puff {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    // rgb: a smoke puff's albedo already lit, or a flame's light; a: its cover.
    @location(1) colour: vec4<f32>,
    // x: how much of it the fog leaves; y: its own number, for its texture;
    // z: 1 for a flame, 0 for smoke; w: its generation's turn, 0 to 1.
    @location(2) look: vec4<f32>,
    // The fire's light on a smoke puff, added after its shading.
    @location(3) glow: vec3<f32>,
    // **Its texture's offset and turn** (ADR 0145), `spin_of(look)`: xy the
    // noise's offset by its number, zw the cosine and sine of its turn; the
    // same at every corner, so worked out there once and not at each of
    // its pixels.
    @location(4) @interpolate(flat) spin: vec4<f32>,
    // **The view's right across the screen** (`across()`'s first, xyz) and
    // **how much of the sun shines through a ball's rim** (w: the eye
    // looking towards the sun, to the fourth), and **its up** (`across()`'s
    // second): the same for every puff of a frame, worked out at their
    // corners and not at each smoke pixel (ADR 0145).
    @location(5) @interpolate(flat) right: vec4<f32>,
    @location(6) @interpolate(flat) up: vec3<f32>,
    // **The colour the fog takes it toward** (`fog_colour_at`): the depth
    // fog's, or with the mist's layer (ADR 0207) the two together; flat, so
    // the depth fog's alone comes through to the bit.
    @location(7) @interpolate(flat) fog: vec3<f32>,
}

// **An integer hash** (the memory note shader-hash-integer: a `sin` hash
// differs between GPUs at large arguments): PCG's output step.
fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// A number in [0, 1) from three words.
fn random(a: u32, b: u32, c: u32) -> f32 {
    return f32(pcg(a ^ pcg(b ^ pcg(c))) >> 8u) / 16777216.0;
}

// **The ramp on the fog's visibility** (N11), as `remade.wgsl`'s.
fn fog_ramped(t: f32) -> f32 {
    if frame.fog.w < 0.5 {
        return t;
    }
    let x = 1.0 - t;
    if frame.fog.w < 1.5 {
        return 1.0 - x * x * (3.0 - 2.0 * x);
    }
    return 1.0 - x * (2.0 - x);
}

// How much of the fog's colour a point at `depth`, `about` the eye, takes:
// the depth fog and the mist's layer of fog (ADR 0207).
fn fog_share_at(depth: f32, about: vec3<f32>) -> f32 {
    return fog_layer_combined(fog_share(depth), fog_layer_share(frame.fog_layer, about));
}

// The colour the fog takes such a point toward: the depth fog's, or with the
// mist's layer (ADR 0207) the two, each weighted by what it adds, the
// layer's nearer the eye. The depth fog's to the bit where the layer takes
// none.
fn fog_colour_at(depth: f32, about: vec3<f32>) -> vec3<f32> {
    let s = fog_layer_share(frame.fog_layer, about);
    if s <= 0.0 {
        return frame.fog_colour.rgb;
    }
    let f = fog_share(depth);
    let w = max(1.0 - (1.0 - f) * (1.0 - s), 1.0e-6);
    return (frame.fog_colour.rgb * f * (1.0 - s) + fog_layer_mist(frame.fog_layer, about) * s) / w;
}

// How much of the fog's colour a point at `depth` takes, as the world's law.
fn fog_share(depth: f32) -> f32 {
    if frame.fog.z < 0.5 {
        return 0.0;
    }
    var t = 1.0;
    if frame.fog.x > 0.0 {
        t = fog_ramped(clamp(1.0 - min(depth / frame.fog.x, 1.0), 0.0, 1.0));
    }
    return clamp(1.0 - t * frame.fog.y, 0.0, 1.0);
}

// **A puff's texture's offset and turn** from its look: shifted by its
// number (`look.y`) and turned by its generation's own number (`look.w`),
// so no two repeat.
fn spin_of(look: vec4<f32>) -> vec4<f32> {
    let turn = look.w * 6.2831853;
    return vec4<f32>(fract(look.y * 0.137) * 40.0, fract(look.y * 0.311) * 40.0, cos(turn), sin(turn));
}

// **A puff's octagon** (ADR 0145, the octagons; the owner: "an excellent
// suggestion"): every kind's pixel lies inside the unit disc of its corner
// (`fs_main` discards the rest), so each puff is drawn as the octagon about
// that disc, the quad's square with its corners cut at tan(22.5 degrees):
// 17% fewer of its fragments, the same pixels drawn (but those cut were
// discarded on `fs_main`'s first lines, so on the GTX 960 it saved no
// time; `plumes.rs`, `OCTAGON_FROM`, off by default). CORNERS corners a
// puff, counter-clockwise from the right, which `plumes.rs`'s index buffer
// joins in six triangles: the four cut corners (0 1 2, 2 3 4, 4 5 6, 6 7 0)
// and the square left inside them (0 2 4, 0 4 6), the triangulation with
// the shortest inner edges, whose 2x2 blocks of pixels are shaded twice. A
// puff whose radius on the screen is under the block's `up.w` (in the
// viewport's half heights, `MERCS_PLUMES_OCTAGON_FROM` pixels) is drawn as
// its quad, the cut corners laid flat on the square's corners (the
// quad's own triangles, so its pixels to the bit): a small puff's inner
// edges' doubled blocks would cost more than its corners.
const CORNERS: u32 = 8u;
const CUT: f32 = 0.41421356;
fn octagon(k: u32, whole: bool) -> vec2<f32> {
    var cut = array<vec2<f32>, 8>(
        vec2<f32>(1.0, -CUT), vec2<f32>(1.0, CUT), vec2<f32>(CUT, 1.0), vec2<f32>(-CUT, 1.0),
        vec2<f32>(-1.0, CUT), vec2<f32>(-1.0, -CUT), vec2<f32>(-CUT, -1.0), vec2<f32>(CUT, -1.0),
    );
    // The square: 0, 2, 4 and 6 its corners (its diagonal 0 4 the quad's
    // own), each odd corner on the one before it.
    var square = array<vec2<f32>, 8>(
        vec2<f32>(1.0, 1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, -1.0),
    );
    if whole {
        return square[k];
    }
    return cut[k];
}

// Whether a puff of `radius` at `place` (about the eye) is drawn as its
// quad: its radius on the screen under the block's `up.w`.
fn as_quad(place: vec3<f32>, radius: f32) -> bool {
    let vp = frame.view_projection;
    let depth = dot(vec4<f32>(vp[0].w, vp[1].w, vp[2].w, vp[3].w), vec4<f32>(place, 1.0));
    let focal = length(vec3<f32>(vp[0].y, vp[1].y, vp[2].y));
    return depth > 0.0 && radius * focal < frame.up.w * depth;
}

// The view's right and up across the screen, world axes.
fn across() -> mat2x3<f32> {
    let forward = frame.forward.xyz;
    let right = normalize(cross(frame.up.xyz, forward));
    return mat2x3<f32>(right, cross(forward, right));
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, plume: Plume) -> Puff {
    var out: Puff;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let which = index / CORNERS;
    let kind = plume.kind_seed.x & 0xFFu;
    let seed = plume.kind_seed.y;
    let w = plume.size.x;
    let h = plume.size.y;
    let clock = frame.forward.w;
    let flame = kind == KIND_FIRE && which < FLAMES;
    var life = SMOKE_LIFE;
    if flame {
        life = FLAME_LIFE;
    } else if kind == KIND_FIRE {
        life = FIRE_SMOKE_LIFE;
    } else if kind == KIND_SPRAY {
        life = SPRAY_LIFE;
    }
    let period = mix(life.x, life.y, random(seed, which, 1u));
    let phase = random(seed, which, 2u);
    let running = clock / period + phase;
    let t = fract(running);
    // A new generation of the puff draws new numbers.
    let generation = u32(i32(floor(running)) + 65536);
    let r1 = random(seed ^ generation, which, 3u);
    let r2 = random(seed ^ generation, which, 4u);
    let r3 = random(seed ^ generation, which, 5u);
    // **A fire going out** (FIRE_GUTTER): this generation born when its
    // `running` last passed a whole number, kept by its birth against the
    // out time; the flames' glow fading with them.
    var glowing = 1.0;
    let out_tick = plume.kind_seed.x >> 8u;
    if kind == KIND_FIRE && out_tick != 0u {
        let out_at = f32(out_tick) / TICKS_PER_SECOND;
        let born = (floor(running) - phase) * period;
        var left = (out_at - born) / FIRE_GUTTER;
        if !flame {
            left = (out_at + FIRE_SMOULDER - born) / FIRE_SMOULDER;
        }
        if random(seed ^ generation, which, 6u) >= left {
            return out;
        }
        glowing = 1.0 - smoothstep(out_at - FIRE_GUTTER, out_at + FLAME_LIFE.y, clock);
    }
    let wind = vec3<f32>(frame.wind.x, 0.0, frame.wind.z);
    let side = normalize(vec3<f32>(r1 - 0.5, 0.0, r2 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
    var place = plume.base;
    var radius = 0.0;
    var colour = vec4<f32>(0.0);
    var glow = vec3<f32>(0.0);
    var lit = 0.0;
    var tall = 1.0;
    // A puff stretched along a way of its own rather than up the screen:
    // that way, and how many times as long as wide.
    var along = vec3<f32>(0.0);
    var stretch = 1.0;
    if kind == KIND_MARK || kind == KIND_SEAR {
        // One patch, flat on the ground, turned by its seed.
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        let lasts = select(MARK_LIE + MARK_FADE, SEAR_LIFE, kind == KIND_SEAR);
        if which != 0u || age < 0.0 || age >= lasts {
            return out;
        }
        let turn = random(seed, 0u, 31u) * 6.2831853;
        let x = vec3<f32>(cos(turn), 0.0, sin(turn));
        let z = vec3<f32>(-sin(turn), 0.0, cos(turn));
        // On the ground's slope: its rise along x and z, twelve signed bits
        // each in thousandths, over the kind's byte.
        let packed = plume.kind_seed.x;
        let rise = vec2<f32>(
            f32((i32(packed << 12u) >> 20u)),
            f32((i32(packed) >> 20u)),
        ) / 1000.0;
        // A sear spreads out to its size over SEAR_SPREAD seconds (the
        // owner: "the blue ring on the terrain could probably expand").
        var spread = 1.0;
        if kind == KIND_SEAR {
            let k = min(age / SEAR_SPREAD, 1.0);
            spread = mix(0.5, 1.0, 1.0 - (1.0 - k) * (1.0 - k));
        }
        // Its octagon (`octagon`), lying on the ground.
        let c = octagon(index % CORNERS, as_quad(plume.base, w * 0.5 * spread));
        var at = plume.base + (x * c.x + z * c.y) * w * 0.5 * spread;
        at.y += dot(rise, vec2<f32>(at.x - plume.base.x, at.z - plume.base.z)) + w * MARK_LIFT;
        out.clip = frame.view_projection * vec4<f32>(at, 1.0);
        out.corner = c;
        if kind == KIND_SEAR {
            let fade = 1.0 - smoothstep(0.0, SEAR_LIFE, age);
            out.colour = vec4<f32>(vec3<f32>(0.45, 0.65, 1.0) * 1.4 * fade * fade, 0.0);
            out.glow = vec3<f32>(0.0);
            out.fog = fog_colour_at(out.clip.w, at);
            out.look = vec4<f32>(1.0 - fog_share_at(out.clip.w, at), f32(seed % 65521u), 5.0, random(seed, 0u, 33u));
            out.spin = spin_of(out.look);
            return out;
        }
        let fade = smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(MARK_LIE, MARK_LIE + MARK_FADE, age));
        out.colour = vec4<f32>(MARK_SOOT, MARK_DARK * fade);
        out.glow = vec3<f32>(0.0);
        out.fog = fog_colour_at(out.clip.w, at);
        out.look = vec4<f32>(1.0 - fog_share_at(out.clip.w, at), f32(seed % 65521u), 2.0, random(seed, 0u, 32u));
        out.spin = spin_of(out.look);
        return out;
    }
    if flame {
        // A tongue of flame: born across the base, licking up, thinning.
        let spread = side * w * 0.35 * sqrt(r3);
        let sway = vec3<f32>(sin(clock * 5.3 + f32(which)), 0.0, cos(clock * 4.1 + f32(which))) * w * 0.05;
        place = plume.base + spread * (1.0 - 0.5 * t) + vec3<f32>(0.0, h * (0.05 + FLAME_RISE * t), 0.0) + sway * t;
        radius = w * mix(FLAME_SIZE.x, FLAME_SIZE.y, t) * (0.75 + 0.5 * r3);
        let heat = mix(vec3<f32>(1.0, 0.78, 0.36), vec3<f32>(0.85, 0.2, 0.04), smoothstep(0.05, 0.85, t));
        let flicker = 0.8 + 0.2 * sin(clock * 23.0 + f32(which) * 1.7);
        colour = vec4<f32>(heat * FLAME_HEAT * flicker * pow(sin(3.14159265 * t), 0.7), 0.0);
        lit = 1.0;
        tall = FLAME_TALL;
    } else if kind == KIND_SHOCK {
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        let s = age / SHOCK_LIFE;
        if age < 0.0 || s >= 1.0 {
            return out;
        }
        let q1 = random(seed, which, 81u);
        let q2 = random(seed, which, 82u);
        let around = (f32(which) + q1 * 0.8) / f32(PUFFS) * 6.2831853;
        let out_to = w * 0.5 * (1.0 - pow(1.0 - s, 2.5)) * (0.85 + 0.3 * q2);
        place = plume.base + vec3<f32>(cos(around), 0.0, sin(around)) * out_to + vec3<f32>(0.0, w * 0.025 * (1.0 + s), 0.0);
        radius = w * mix(0.03, 0.1, s) * (0.7 + 0.6 * q2);
        let packed = plume.kind_seed.x;
        let soil = vec3<f32>(f32((packed >> 8u) & 0xFFu), f32((packed >> 16u) & 0xFFu), f32(packed >> 24u)) / 255.0;
        colour = vec4<f32>(min(soil * DUST_LIGHTER, vec3<f32>(1.0)), 0.65 * smoothstep(0.0, 0.08, s) * (1.0 - smoothstep(0.35, 1.0, s)));
    } else if kind == KIND_PUFF {
        if which != 0u {
            return out;
        }
        let packed = plume.kind_seed.x;
        let grey = vec3<f32>(f32((packed >> 8u) & 0xFFu), f32((packed >> 16u) & 0xFFu), f32(packed >> 24u)) / 255.0;
        place = plume.base;
        radius = w * 0.5;
        colour = vec4<f32>(grey, h / 1000.0);
    } else if kind == KIND_STREAK {
        if which >= STREAK_PUFFS {
            return out;
        }
        let packed = plume.kind_seed.x;
        let bearing = f32((packed >> 8u) & 0xFFFu) / 4096.0 * 6.2831853;
        let climb = f32(i32(packed) >> 20u) / 1024.0 * 1.5707963;
        let way = vec3<f32>(cos(climb) * cos(bearing), sin(climb), cos(climb) * sin(bearing));
        let u = f32(which) / f32(STREAK_PUFFS - 1u);
        let q1 = random(seed, which, 51u);
        let q2 = random(seed, which, 52u);
        let flicker = 0.75 + 0.25 * sin(clock * 31.0 + f32(which) * 2.1 + q1 * 6.0);
        place = plume.base - way * w * u + vec3<f32>(q1 - 0.5, q2 - 0.5, q1 * q2 - 0.25) * h * 0.3;
        radius = h * mix(1.0, 0.35, u) * (0.8 + 0.4 * q2);
        var heat = mix(vec3<f32>(1.0, 0.9, 0.55), vec3<f32>(1.0, 0.5, 0.1), smoothstep(0.0, 0.5, u));
        heat = mix(heat, vec3<f32>(0.6, 0.12, 0.03), smoothstep(0.5, 1.0, u));
        colour = vec4<f32>(heat * EXPLOSION_HEAT * flicker * pow(1.0 - u, 0.6), 0.25 * (1.0 - u));
        lit = 3.0;
    } else if kind == 16u {
        // A PPC's plasma ball.
        let pulse = 0.82 + 0.18 * sin(clock * GLOBE_PULSE * 6.2831853 + f32(seed >> 24u));
        place = plume.base;
        if which == 0u {
            radius = h * 2.4 * pulse;
            colour = vec4<f32>(mix(GLOBE_BLUE, vec3<f32>(1.0), 0.3) * 2.6 * pulse, 0.0);
            lit = 9.0;
        } else if which == 1u {
            radius = h * 7.0 * (0.9 + 0.1 * pulse);
            colour = vec4<f32>(GLOBE_BLUE * 1.0 * pulse, 0.0);
            lit = 9.0;
        } else if which < 2u + GLOBE_TENDRILS * GLOBE_SEGMENTS {
            let n = which - 2u;
            let t = n / GLOBE_SEGMENTS;
            let k = n % GLOBE_SEGMENTS;
            let epoch = u32(floor(clock / GLOBE_CRAWL));
            let strike = u32(floor(clock / PPC_CRACKLE));
            // The tendril's way, eased from one epoch's to the next.
            let ease = fract(clock / GLOBE_CRAWL);
            var ways: array<vec3<f32>, 2>;
            for (var e = 0u; e < 2u; e++) {
                let s = seed ^ ((epoch + e) * 2654435761u);
                ways[e] = normalize(vec3<f32>(random(s, t, 101u) - 0.5, random(s, t, 102u) - 0.5, random(s, t, 103u) - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            }
            let dir = normalize(mix(ways[0], ways[1], ease * ease * (3.0 - 2.0 * ease)));
            var side = cross(dir, vec3<f32>(0.0, 1.0, 0.0));
            if dot(side, side) < 1e-4 {
                side = vec3<f32>(1.0, 0.0, 0.0);
            }
            side = normalize(side);
            let up = cross(dir, side);
            let reach = h * (6.0 + 3.0 * random(seed ^ epoch, t, 104u));
            var ends: array<vec3<f32>, 2>;
            for (var j = 0u; j < 2u; j++) {
                let kk = k + j;
                let u = f32(kk) / f32(GLOBE_SEGMENTS);
                let a = random(seed ^ strike, t * 17u + kk, 105u) * 6.2831853;
                let wander = h * 0.6 * sin(3.14159265 * u) * random(seed ^ strike, t * 17u + kk, 106u);
                ends[j] = plume.base + dir * reach * u + (side * cos(a) + up * sin(a)) * wander;
            }
            place = ends[1];
            let span = ends[1] - ends[0];
            along = normalize(span + vec3<f32>(0.0, 1e-4, 0.0));
            radius = h * 0.18;
            stretch = max(length(span) / radius, 1.0);
            let tip = 0.55 + 0.45 * f32(k + 1u) / f32(GLOBE_SEGMENTS);
            colour = vec4<f32>(mix(GLOBE_BLUE, vec3<f32>(1.0), 0.7) * 2.2 * tip * pulse, 0.0);
            lit = 7.0;
        } else {
            return out;
        }
    } else if kind == 15u {
        // A bright arc from the ball to what it passes.
        let bearing = f32(seed & 0xFFFu) / 4096.0 * 6.2831853;
        let climb = f32(i32(seed << 8u) >> 20u) / 1024.0 * 1.5707963;
        let way = vec3<f32>(cos(climb) * cos(bearing), sin(climb), cos(climb) * sin(bearing));
        let strike = u32(floor(clock / PPC_CRACKLE));
        let flicker = 0.7 + 0.3 * random(seed ^ strike, 0u, 110u);
        if which < ARC_STRANDS * ARC_SEGMENTS {
            let strand = which / ARC_SEGMENTS;
            let k = which % ARC_SEGMENTS;
            var e1 = cross(way, vec3<f32>(0.0, 1.0, 0.0));
            if dot(e1, e1) < 1e-4 {
                e1 = vec3<f32>(1.0, 0.0, 0.0);
            }
            e1 = normalize(e1);
            let e2 = cross(way, e1);
            var ends: array<vec3<f32>, 2>;
            for (var j = 0u; j < 2u; j++) {
                let kk = k + j;
                let u = f32(kk) / f32(ARC_SEGMENTS);
                let a = random(seed ^ strike, strand * 23u + kk, 111u) * 6.2831853;
                let out_by = w * 0.12 * sin(3.14159265 * u) * random(seed ^ strike, strand * 23u + kk, 112u);
                ends[j] = plume.base + way * w * u + (e1 * cos(a) + e2 * sin(a)) * out_by;
            }
            place = ends[1];
            let span = ends[1] - ends[0];
            along = normalize(span + vec3<f32>(0.0, 1e-4, 0.0));
            radius = h * select(0.6, 1.0, strand == 0u);
            stretch = max(length(span) / radius, 1.0);
            colour = vec4<f32>(mix(GLOBE_BLUE, vec3<f32>(1.0), 0.8) * select(1.4, 3.0, strand == 0u) * flicker, 0.0);
            lit = 7.0;
        } else if which == ARC_STRANDS * ARC_SEGMENTS {
            // Where it lands.
            place = plume.base + way * w;
            radius = h * 6.0 * flicker;
            colour = vec4<f32>(mix(GLOBE_BLUE, vec3<f32>(1.0), 0.6) * 1.6 * flicker, 0.0);
            lit = 9.0;
        } else {
            return out;
        }
    } else if kind == 14u {
        let ppc = ((plume.kind_seed.x >> 8u) & 1u) != 0u;
        let bearing = f32(seed & 0xFFFu) / 4096.0 * 6.2831853;
        let climb = f32(i32(seed << 8u) >> 20u) / 1024.0 * 1.5707963;
        let way = vec3<f32>(cos(climb) * cos(bearing), sin(climb), cos(climb) * sin(bearing));
        let flicker = 0.85 + 0.15 * sin(clock * 47.0 + f32(seed >> 24u));
        place = plume.base;
        along = way;
        lit = 7.0;
        if !ppc {
            if which == 0u {
                radius = h;
                colour = vec4<f32>(vec3<f32>(1.0, 0.98, 0.95) * 3.0, 0.0);
                lit = 9.0;
            } else if which == 1u {
                radius = h * 5.0;
                colour = vec4<f32>(vec3<f32>(0.75, 0.88, 1.0) * 0.7 * flicker, 0.0);
                lit = 9.0;
            } else if which == 2u {
                radius = h * 1.2;
                stretch = max(min(w, SLUG_STREAK) / radius, 1.0);
                colour = vec4<f32>(vec3<f32>(0.85, 0.93, 1.0) * 2.0, 0.0);
                lit = 8.0;
            } else if which == 3u {
                radius = h * 3.0;
                stretch = max(w / radius, 1.0);
                colour = vec4<f32>(vec3<f32>(0.6, 0.75, 1.0) * 0.25, 0.0);
                lit = 8.0;
            } else {
                return out;
            }
        } else if which < 2u {
            // (Its head is the plasma ball's, `KIND_GLOBE`.)
            return out;
        } else if which == 2u || which == 3u {
            radius = h * select(3.0, 0.8, which == 2u);
            stretch = max(w / radius, 1.0);
            colour = vec4<f32>(select(PPC_BLUE * 1.2, mix(PPC_BLUE, vec3<f32>(1.0), 0.7) * 3.0, which == 2u) * flicker, 0.0);
            lit = 8.0;
        } else if which < 4u + PPC_ARCS * PPC_SEGMENTS {
            // An arc's segment: between two points twisting round the beam,
            // thrown out anew every PPC_CRACKLE seconds.
            let n = which - 4u;
            let arc = n / PPC_SEGMENTS;
            let k = n % PPC_SEGMENTS;
            let strike = u32(floor(clock / PPC_CRACKLE));
            let reach = min(w, 6000.0);
            var e1 = cross(way, vec3<f32>(0.0, 1.0, 0.0));
            if dot(e1, e1) < 1e-4 {
                e1 = vec3<f32>(1.0, 0.0, 0.0);
            }
            e1 = normalize(e1);
            let e2 = cross(way, e1);
            var ends: array<vec3<f32>, 2>;
            for (var j = 0u; j < 2u; j++) {
                let kk = k + j;
                let u = f32(kk) / f32(PPC_SEGMENTS) * reach;
                let jitter = random(seed ^ strike, arc * 31u + kk, 97u);
                let turn = f32(arc) * 2.0943951 + u * 0.0015 + clock * 9.0 + jitter * 2.0;
                let out_by = h * (1.2 + 2.8 * random(seed ^ strike, arc * 31u + kk, 98u)) * select(1.0, 0.3, kk == 0u);
                ends[j] = plume.base - way * u + (e1 * cos(turn) + e2 * sin(turn)) * out_by;
            }
            place = ends[0];
            let span = ends[0] - ends[1];
            along = normalize(span + vec3<f32>(0.0, 1e-4, 0.0));
            radius = h * 0.22;
            stretch = max(length(span) / radius, 1.0);
            let fade = 1.0 - f32(k) / f32(PPC_SEGMENTS);
            colour = vec4<f32>(mix(PPC_BLUE, vec3<f32>(1.0), 0.75) * 2.2 * fade * flicker, 0.0);
        } else {
            return out;
        }
    } else if kind == KIND_BEAM {
        if which > 2u {
            return out;
        }
        let packed = plume.kind_seed.x;
        let tint = vec3<f32>(f32((packed >> 8u) & 0xFFu), f32((packed >> 16u) & 0xFFu), f32(packed >> 24u)) / 255.0;
        let bearing = f32(seed & 0xFFFu) / 4096.0 * 6.2831853;
        let climb = f32(i32(seed << 8u) >> 20u) / 1024.0 * 1.5707963;
        let flicker = 0.9 + 0.1 * sin(clock * 60.0 + f32(seed >> 24u));
        place = plume.base;
        along = vec3<f32>(cos(climb) * cos(bearing), sin(climb), cos(climb) * sin(bearing));
        radius = h * select(select(BEAM_GLOW, BEAM_HALO, which == 1u), 1.0, which == 0u);
        stretch = w / radius;
        var light = tint * 0.35;
        if which == 0u {
            light = mix(tint, vec3<f32>(1.0), 0.8) * 2.5;
        } else if which == 1u {
            light = tint * 1.4;
        }
        colour = vec4<f32>(light * flicker, 0.0);
        lit = 7.0;
    } else if kind == 18u {
        let share = clamp(h, 0.0, 1.0);
        let q1 = random(seed, which, 121u);
        let q2 = random(seed, which, 122u);
        let q3 = random(seed, which, 123u);
        var heat = mix(vec3<f32>(1.0, 0.84, 0.48), vec3<f32>(1.0, 0.53, 0.11), smoothstep(0.0, 0.35, share));
        heat = mix(heat, vec3<f32>(0.75, 0.18, 0.04), smoothstep(0.35, 1.0, share));
        let ending = 1.0 - smoothstep(0.75, 1.0, share);
        if which < JET_FLAMES {
            let period = mix(0.15, 0.3, q1);
            let running = clock / period + q2;
            let t = fract(running);
            let g = u32(i32(floor(running)) + 65536);
            let dir = normalize(vec3<f32>(random(seed ^ g, which, 124u) - 0.5, random(seed ^ g, which, 125u) - 0.5, random(seed ^ g, which, 126u) - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            place = plume.base + dir * w * 0.35 * sqrt(random(seed ^ g, which, 127u)) + vec3<f32>(0.0, w * 0.2 * t, 0.0);
            radius = w * mix(0.3, 0.5, t) * (0.7 + 0.6 * q3);
            let flare = pow(sin(3.14159265 * t), 0.6) * ending;
            colour = vec4<f32>(heat * EXPLOSION_HEAT * 1.15 * flare, 0.58 * flare);
            lit = 3.0;
        } else if which < JET_FLAMES + JET_SMOKE {
            let bearing = f32(seed & 0xFFFu) / 4096.0 * 6.2831853;
            let climb = f32(i32(seed << 8u) >> 20u) / 1024.0 * 1.5707963;
            let way = vec3<f32>(cos(climb) * cos(bearing), sin(climb), cos(climb) * sin(bearing));
            let u = (f32(which - JET_FLAMES) + q1) / f32(JET_SMOKE);
            place = plume.base - way * w * (0.6 + 1.5 * u) + vec3<f32>((q2 - 0.5) * w * 0.4, w * (0.2 + 0.6 * u), (q3 - 0.5) * w * 0.4);
            radius = w * (0.4 + 0.6 * u);
            colour = vec4<f32>(vec3<f32>(0.26, 0.25, 0.24), 0.35 * (1.0 - u) * smoothstep(0.05, 0.4, share) * ending);
            glow = FIRE_GLOW * 0.7 * (1.0 - u);
            lit = 0.25;
        } else {
            return out;
        }
    } else if kind == KIND_HIT {
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        if age < 0.0 {
            return out;
        }
        let packed = plume.kind_seed.x;
        let tint = vec3<f32>(f32((packed >> 8u) & 0xFFu), f32((packed >> 16u) & 0xFFu), f32(packed >> 24u)) / 255.0;
        let q1 = random(seed, which, 91u);
        let q2 = random(seed, which, 92u);
        let q3 = random(seed, which, 93u);
        let q4 = random(seed, which, 94u);
        let q5 = random(seed, which, 95u);
        let laser = h > 0.5;
        if laser && which == 0u {
            // The burn: the beam's colour run hot, swelling a little as it
            // fades.
            let s = age / HIT_BURN_LIFE;
            if s >= 1.0 {
                return out;
            }
            place = plume.base;
            radius = w * mix(0.6, 1.0, s);
            colour = vec4<f32>(mix(tint, vec3<f32>(1.0), 0.35) * EXPLOSION_HEAT * 2.5 * (1.0 - s) * (1.0 - s), 0.0);
            lit = 3.0;
        } else if laser && which <= HIT_MOLTEN {
            // Molten sparks: out slowly, up and falling, white-orange
            // cooling.
            let lasts = mix(0.3, 0.7, q1);
            if age >= lasts {
                return out;
            }
            let thrown = normalize(vec3<f32>(q2 - 0.5, q3 * 0.8 + 0.2, q4 - 0.5));
            let speed = w * (3.0 + 6.0 * q5);
            let moving = thrown * speed - vec3<f32>(0.0, SPARK_FALL * age, 0.0);
            place = plume.base + thrown * speed * age - vec3<f32>(0.0, 0.5 * SPARK_FALL * age * age, 0.0);
            along = normalize(moving);
            radius = max(w * 0.05, 2.5);
            stretch = clamp(length(moving) * 0.03 / radius, 1.0, 20.0);
            let s = age / lasts;
            colour = vec4<f32>(mix(vec3<f32>(1.0, 0.85, 0.5), vec3<f32>(1.0, 0.4, 0.1), s) * 2.0 * (1.0 - s), 0.0);
            lit = 6.0;
        } else if laser && which <= HIT_MOLTEN + HIT_WISP {
            // A wisp of smoke off the burn.
            let s = (age - 0.1 * q1) / HIT_WISP_LIFE;
            if s < 0.0 || s >= 1.0 {
                return out;
            }
            place = plume.base + vec3<f32>((q2 - 0.5) * w * s, w * (0.5 + 6.0 * s), (q3 - 0.5) * w * s) + wind * w * 3.0 * s * s;
            radius = w * mix(0.5, 1.8, sqrt(s));
            colour = vec4<f32>(vec3<f32>(0.5, 0.5, 0.5), 0.35 * smoothstep(0.0, 0.15, s) * (1.0 - s));
        } else if !laser && which < HIT_TICKS {
            // A round's sparks: fast, yellow-white, falling.
            let lasts = mix(0.1, 0.3, q1);
            if age >= lasts {
                return out;
            }
            let thrown = normalize(vec3<f32>(q2 - 0.5, q3 * 0.9, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            let speed = w * (15.0 + 15.0 * q5);
            let moving = thrown * speed - vec3<f32>(0.0, SPARK_FALL * age, 0.0);
            place = plume.base + thrown * speed * age - vec3<f32>(0.0, 0.5 * SPARK_FALL * age * age, 0.0);
            along = normalize(moving);
            radius = max(w * 0.08, 3.0);
            stretch = clamp(length(moving) * 0.03 / radius, 1.0, 30.0);
            colour = vec4<f32>(vec3<f32>(1.0, 0.7, 0.25) * 3.5 * (1.0 - age / lasts), 0.0);
            lit = 6.0;
        } else if !laser && which == HIT_TICKS + HIT_KICK {
            // A round's flash where it struck, gone in a sixteenth of a second.
            let s = age / 0.06;
            if s >= 1.0 {
                return out;
            }
            place = plume.base;
            radius = w * mix(0.5, 0.9, s);
            colour = vec4<f32>(vec3<f32>(1.0, 0.85, 0.5) * EXPLOSION_HEAT * 3.0 * (1.0 - s), 0.0);
            lit = 3.0;
        } else if !laser && h > -0.5 && which < HIT_TICKS + HIT_KICK {
            // A kick of dust off the ground.
            let s = age / mix(0.5, 0.9, q1);
            if s >= 1.0 {
                return out;
            }
            let way = normalize(vec3<f32>(q2 - 0.5, 0.0, q3 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            place = plume.base + way * w * 1.5 * s + vec3<f32>(0.0, w * (0.3 + 1.5 * q4) * sqrt(s), 0.0);
            radius = w * mix(0.4, 1.0, s) * (0.8 + 0.4 * q5);
            colour = vec4<f32>(min(tint * DUST_LIGHTER, vec3<f32>(1.0)), 0.5 * smoothstep(0.0, 0.1, s) * (1.0 - s));
        } else {
            return out;
        }
    } else if kind == KIND_GAUSS {
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        let packed = plume.kind_seed.x;
        let bearing = f32((packed >> 8u) & 0xFFFu) / 4096.0 * 6.2831853;
        let climb = f32(i32(packed) >> 20u) / 1024.0 * 1.5707963;
        let way = vec3<f32>(cos(climb) * cos(bearing), sin(climb), cos(climb) * sin(bearing));
        let q1 = random(seed, which, 71u);
        let q2 = random(seed, which, 72u);
        let q3 = random(seed, which, 73u);
        let q4 = random(seed, which, 74u);
        let q5 = random(seed, which, 75u);
        let muzzle = h < 0.0;
        if muzzle && which >= GAUSS_FLASH + MUZZLE_SPARKS {
            return out;
        }
        if which < GAUSS_FLASH {
            let s = age / GAUSS_FLASH_LIFE;
            if muzzle || h > 0.99 || age < 0.0 || s >= 1.0 {
                return out;
            }
            place = plume.base + way * w * 0.1 * q1;
            radius = w * mix(0.5, 1.0, s) * (0.8 + 0.4 * q2);
            colour = vec4<f32>(vec3<f32>(0.85, 0.92, 1.0) * EXPLOSION_HEAT * 4.0 * (1.0 - s), 0.0);
            lit = 3.0;
        } else {
            let lasts = mix(GAUSS_SPARK_LIFE.x, GAUSS_SPARK_LIFE.y, q1);
            if age < 0.0 || age >= lasts {
                return out;
            }
            // Its own way: the cone's about the way, as wide as H.
            let any = normalize(vec3<f32>(q2 - 0.5, q3 - 0.4, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            let cone = abs(h);
            let thrown = normalize(mix(way, any, cone) + any * 0.25);
            // (A muzzle's sparks half as fast, no finer than 8 cm so they
            // read at fighting range, hot orange.)
            let speed = w * (5.0 + 12.0 * q5) * mix(1.0, 0.7, cone) * select(1.0, 0.5, muzzle);
            let moving = thrown * speed - vec3<f32>(0.0, SPARK_FALL * age, 0.0);
            place = plume.base + thrown * speed * age - vec3<f32>(0.0, 0.5 * SPARK_FALL * age * age, 0.0);
            along = normalize(moving);
            let fragment = q3 < 0.25;
            radius = select(w * select(0.02, 0.035, fragment), max(w * 0.03, 8.0), muzzle);
            stretch = clamp(length(moving) * 0.03 / radius, 1.0, 60.0);
            let s = age / lasts;
            var hue = mix(vec3<f32>(1.0, 0.95, 0.75), vec3<f32>(1.0, 0.55, 0.15), smoothstep(0.2, 0.8, s));
            if muzzle {
                hue = mix(vec3<f32>(1.0, 0.72, 0.32), vec3<f32>(1.0, 0.38, 0.08), smoothstep(0.1, 0.7, s));
            } else if fragment {
                hue = vec3<f32>(0.6, 0.3, 0.12);
            }
            colour = vec4<f32>(hue * select(2.0, 2.6, muzzle) * (1.0 - s), 0.0);
            lit = 6.0;
        }
    } else if kind == KIND_EXPLOSION && ((plume.kind_seed.x >> 10u) & 1u) != 0u {
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        if age < 0.0 || age >= NUKE_LIFE {
            return out;
        }
        let packed = plume.kind_seed.x;
        let part = (packed >> 11u) & 0xFu;
        let soil = vec3<f32>(f32((packed >> 15u) & 0x1Fu), f32((packed >> 20u) & 0x1Fu), f32((packed >> 25u) & 0x1Fu)) / 31.0;
        let n = part * PUFFS + which;
        let q1 = random(seed, n, 61u);
        let q2 = random(seed, n, 62u);
        let q3 = random(seed, n, 63u);
        let q4 = random(seed, n, 64u);
        let q5 = random(seed, n, 65u);
        // The fireball: swelling fast, then rising, slowing as it goes, and
        // spreading into the cap; drifting downwind once it stands.
        let k = 1.0 - exp(-age / NUKE_RISE);
        let grown = 1.0 - pow(1.0 - min(age / NUKE_BLOOM, 1.0), 3.0);
        let ball = w * 0.5 * grown * max(NUKE_BURST, 1.0 + NUKE_SPREAD * k);
        let drift = wind * w * NUKE_DRIFT * max(age - 6.0, 0.0);
        let centre = plume.base + vec3<f32>(0.0, mix(w * 0.6, h * 0.8, k), 0.0) + drift;
        let cool = age / NUKE_COOL;
        var heat = mix(vec3<f32>(1.0, 0.95, 0.75), vec3<f32>(1.0, 0.62, 0.18), smoothstep(0.0, 0.12, cool));
        heat = mix(heat, vec3<f32>(0.85, 0.22, 0.05), smoothstep(0.12, 0.45, cool));
        heat = mix(heat, vec3<f32>(0.3, 0.05, 0.02), smoothstep(0.45, 1.0, cool));
        let burning = 1.0 - smoothstep(0.6, 1.6, cool);
        let thinning = 1.0 - smoothstep(NUKE_FADE, NUKE_LIFE, age);
        let late = smoothstep(15.0, NUKE_LIFE, age);
        if part == 0u && which < NUKE_FLASH {
            // The flash: blinding white, swelling as it fades.
            let s = age / NUKE_FLASH_LIFE;
            if s >= 1.0 {
                return out;
            }
            let way = normalize(vec3<f32>(q2 - 0.5, q3 - 0.5, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            place = plume.base + vec3<f32>(0.0, w * 0.6, 0.0) + way * w * 0.05;
            radius = w * NUKE_BURST * mix(0.3, 0.9, 1.0 - (1.0 - s) * (1.0 - s)) * (0.85 + 0.3 * q5);
            colour = vec4<f32>(vec3<f32>(1.0, 0.97, 0.9) * EXPLOSION_HEAT * 3.0 * (1.0 - s) * (1.0 - s), 0.0);
            lit = 3.0;
        } else if part < NUKE_CAP {
            // The fire inside: each puff flaring and dying in turn at a
            // new place in the ball, rising through it, flattening as the
            // ball becomes the cap.
            let period = mix(1.2, 2.4, q1);
            let running = age / period + q2;
            let t = fract(running);
            let g = u32(i32(floor(running)) + 65536);
            let way = normalize(vec3<f32>(random(seed ^ g, n, 66u) - 0.5, random(seed ^ g, n, 67u) - 0.5, random(seed ^ g, n, 68u) - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            let depth = pow(random(seed ^ g, n, 69u), 0.4);
            // (Settling into the cap's core as the ring forms.)
            let form = smoothstep(1.0, 6.0, age);
            let flat = vec3<f32>(1.0, mix(1.0, 0.45, k), 1.0);
            place = centre + way * flat * ball * depth * 0.8 + vec3<f32>(0.0, ball * 0.3 * t * (1.0 - form), 0.0);
            radius = ball * mix(0.25, 0.4, t) * (0.7 + 0.6 * q3) * (1.0 - 0.4 * form);
            let flare = pow(sin(3.14159265 * t), 0.7);
            colour = vec4<f32>(heat * EXPLOSION_HEAT * 1.4 * burning * flare, 0.6 * burning * flare);
            lit = 3.0;
        } else if part < NUKE_STEM {
            // The cap: a shell of smoke round the fireball first, opening
            // into a ring as it rises, rolling up its inside and down its
            // outside, slowing as it spreads.
            let s = age - (0.8 + 2.5 * q1);
            if s < 0.0 {
                return out;
            }
            let form = smoothstep(1.0, 6.0, age);
            let around = q2 * 6.2831853 + 0.02 * age;
            let roll = q3 * 6.2831853 - age * NUKE_ROLL * (1.0 - 0.6 * k);
            let ring = ball * 0.85 * form * (1.0 + 0.4 * late);
            let tube = ball * mix(0.5, 0.4, form) * (0.8 + 0.4 * q4);
            place = centre + vec3<f32>(cos(around), 0.0, sin(around)) * (ring + tube * cos(roll)) + vec3<f32>(0.0, tube * sin(roll) * mix(0.8, 0.5, form), 0.0);
            radius = ball * 0.24 * (0.75 + 0.5 * q5) * (1.0 + 0.4 * late) * mix(0.5, 1.0, smoothstep(0.0, 0.8, s));
            colour = vec4<f32>(mix(NUKE_SMOKE, NUKE_SMOKE_LATE, late), NUKE_SMOKE_COVER * smoothstep(0.0, 0.6, s) * thinning);
            // Lit from within, most on its inside, while the fire burns.
            let inner = 0.5 - 0.5 * cos(roll);
            glow = FIRE_GLOW * 2.2 * (1.0 - smoothstep(0.3, 1.4, cool)) * (0.4 + 0.6 * inner);
            lit = 0.25;
        } else if part < NUKE_SURGE {
            // The stem: dust drawn up from the ground into the cap, wide at
            // its foot, flaring out into the cap at its head.
            let top = max(centre.y - plume.base.y - ball * 0.5, 0.0) * smoothstep(0.8, 6.0, age);
            let u = fract(q1 + age * 0.05 * (0.7 + 0.6 * q2));
            let way = vec3<f32>(cos(q3 * 6.2831853), 0.0, sin(q3 * 6.2831853));
            let wide = w * (0.15 + 0.35 * pow(1.0 - u, 4.0)) + ball * 0.3 * pow(u, 6.0);
            place = plume.base + vec3<f32>(0.0, top * u, 0.0) + drift * u + way * wide * (0.3 + 0.7 * q4);
            radius = w * 0.15 * (0.75 + 0.5 * q5) * (1.0 + 1.5 * pow(1.0 - u, 4.0));
            let a = 0.7 * smoothstep(0.0, 0.08, u) * (1.0 - smoothstep(0.85, 1.0, u)) * smoothstep(1.0, 2.5, age) * (1.0 - smoothstep(25.0, 55.0, age));
            colour = vec4<f32>(mix(soil * DUST_LIGHTER, NUKE_SMOKE, 0.4 + 0.4 * u), a);
            glow = FIRE_GLOW * 1.5 * (1.0 - smoothstep(0.3, 1.2, cool)) * u * u;
            lit = 0.25;
        } else {
            // The base surge: dust rolling out along the ground, rising a
            // little, lingering and thinning.
            let s = age - (0.2 + 0.6 * q1);
            if s < 0.0 {
                return out;
            }
            let reach = w * NUKE_SURGE_REACH * (1.0 - exp(-s / 3.0)) * (0.55 + 0.45 * q2);
            let around = q3 * 6.2831853;
            place = plume.base + vec3<f32>(cos(around), 0.0, sin(around)) * reach + vec3<f32>(0.0, w * (0.05 + 0.12 * q4 * smoothstep(0.0, 4.0, s)), 0.0) + drift * 0.3;
            radius = w * (0.12 + 0.18 * smoothstep(0.0, 8.0, s)) * (0.7 + 0.6 * q5);
            colour = vec4<f32>(min(soil * DUST_LIGHTER, vec3<f32>(1.0)), 0.6 * smoothstep(0.0, 0.5, s) * (1.0 - smoothstep(12.0, 45.0, age)));
            glow = FIRE_GLOW * 0.8 * (1.0 - smoothstep(0.1, 0.6, cool));
            lit = 0.25;
        }
    } else if kind == KIND_EXPLOSION {
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        let electric = ((plume.kind_seed.x >> 8u) & 1u) != 0u;
        let scale = clamp(sqrt(w / 350.0), 1.0, 3.0);
        let q1 = random(seed, which, 41u);
        let q2 = random(seed, which, 42u);
        let q3 = random(seed, which, 43u);
        let q4 = random(seed, which, 44u);
        let q5 = random(seed, which, 45u);
        // Out every way, most of them up and out.
        let way = normalize(vec3<f32>(q2 - 0.5, q3 * 0.9 - 0.15, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
        let sparks_only = ((plume.kind_seed.x >> 9u) & 1u) != 0u;
        if sparks_only || (electric && which >= EXPLOSION_FLASH && which < EXPLOSION_FLASH + SPARK_PUFFS) {
            // A spark: thrown out fast every way, falling, a white streak
            // along its flight with a faint blue halo, burning out; a
            // shell's hot orange.
            let lasts = mix(SPARK_LIFE.x, SPARK_LIFE.y, q1);
            if age < 0.0 || age >= lasts {
                return out;
            }
            let thrown = normalize(vec3<f32>(q2 - 0.5, q3 * 1.1 - 0.15, q4 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            let speed = w * (4.0 + 8.0 * q5);
            let moving = thrown * speed - vec3<f32>(0.0, SPARK_FALL * age, 0.0);
            place = plume.base + thrown * speed * age - vec3<f32>(0.0, 0.5 * SPARK_FALL * age * age, 0.0);
            along = normalize(moving);
            // (A shell's no thinner than 5 cm, to be seen off a small one.)
            radius = select(max(w * 0.02, 5.0), w * 0.012, electric);
            stretch = clamp(length(moving) * 0.03 / radius, 1.0, 60.0);
            let hue = select(SHELL_SPARK, mix(ELECTRIC_BLUE, vec3<f32>(1.0), 0.6), electric);
            colour = vec4<f32>(hue * 2.0 * (1.0 - age / lasts), 0.0);
            lit = 6.0;
        } else if which < EXPLOSION_FLASH && electric {
            // The flash: very bright, nearly white, fading over half a second.
            let s = age / PPC_FLASH_LIFE;
            if age < 0.0 || s >= 1.0 {
                return out;
            }
            let wide = min(w, EXPLOSION_FLASH_MOST);
            place = plume.base + way * wide * 0.06;
            // Swelling as it fades (the owner: "should grow before it fades
            // out"), fast at first.
            radius = wide * mix(0.35, 1.1, 1.0 - (1.0 - s) * (1.0 - s)) * (0.85 + 0.3 * q5);
            colour = vec4<f32>(vec3<f32>(0.92, 0.96, 1.0) * EXPLOSION_HEAT * 3.0 * (1.0 - s) * (1.0 - s), 0.0);
            lit = 3.0;
        } else if which < EXPLOSION_FLASH {
            let s = age / (EXPLOSION_FLASH_LIFE * scale);
            if age < 0.0 || s >= 1.0 {
                return out;
            }
            let wide = min(w, EXPLOSION_FLASH_MOST);
            place = plume.base + way * wide * 0.08 * s;
            radius = wide * mix(0.3, 0.5, s) * (0.8 + 0.4 * q5);
            let hot = select(vec3<f32>(1.0, 0.9, 0.6), vec3<f32>(0.7, 0.85, 1.0), electric);
            colour = vec4<f32>(hot * EXPLOSION_HEAT * 2.0 * (1.0 - s), 0.0);
            lit = 3.0;
        } else if which < EXPLOSION_FLASH + EXPLOSION_FIRE || electric {
            // (A PPC's puffs past its sparks are its blue glow: no smoke.)
            let lasts = mix(EXPLOSION_FIRE_LIFE.x, EXPLOSION_FIRE_LIFE.y, q5) * scale;
            let s = (age - 0.02 * q1) / lasts;
            if s < 0.0 || s >= 1.0 {
                return out;
            }
            // A jet: out fast along its throw and slowing, but never
            // stopping (the owner, jagged fire: "the thrown puffs should
            // continue on their thrown trajectory"), rising gently as it
            // goes; long while fast, rounding as it slows; swelling all the
            // while it fades ("keep expanding in size as they fade out").
            let travelled = 0.8 * (1.0 - pow(1.0 - s, 2.0)) + 0.45 * s;
            let reach = w * (0.35 + 0.65 * q1);
            place = plume.base + way * reach * travelled + vec3<f32>(0.0, w * 0.18 * s, 0.0);
            radius = w * mix(0.08, 0.42, pow(s, 0.6)) * (0.75 + 0.5 * q2);
            along = way;
            stretch = mix(EXPLOSION_JET, 1.2, smoothstep(0.0, 0.7, s));
            var heat = mix(vec3<f32>(1.0, 0.95, 0.7), vec3<f32>(1.0, 0.7, 0.2), smoothstep(0.0, 0.3, s));
            heat = mix(heat, vec3<f32>(0.95, 0.35, 0.06), smoothstep(0.3, 0.65, s));
            heat = mix(heat, vec3<f32>(0.45, 0.08, 0.02), smoothstep(0.65, 0.95, s));
            if electric {
                heat = mix(vec3<f32>(0.85, 0.95, 1.0), vec3<f32>(0.3, 0.55, 1.0), smoothstep(0.0, 0.4, s));
                heat = mix(heat, vec3<f32>(0.1, 0.2, 0.8), smoothstep(0.5, 1.0, s));
            }
            let fading = 1.0 - smoothstep(0.45, 1.0, s);
            colour = vec4<f32>(heat * EXPLOSION_HEAT * fading, 0.6 * fading);
            lit = 3.0;
        } else {
            let start = (0.25 + 0.3 * q1) * EXPLOSION_FIRE_LIFE.y * scale;
            let lasts = mix(EXPLOSION_SMOKE_LIFE.x, EXPLOSION_SMOKE_LIFE.y, q5) * scale;
            let s = (age - start) / lasts;
            if s < 0.0 || s >= 1.0 {
                return out;
            }
            let up = h * pow(s, 0.6) * (0.4 + 0.6 * q4);
            place = plume.base + way * w * 0.4 * (0.5 + 0.5 * q1) * (1.0 + 1.5 * s) + vec3<f32>(0.0, w * 0.2 + up, 0.0) + wind * h * 0.5 * s * s;
            radius = w * mix(0.22, 0.75, sqrt(s)) * (0.75 + 0.5 * q2);
            // Thinning as it spreads.
            var a = EXPLOSION_SMOKE_COVER * smoothstep(0.0, 0.12, s) * (1.0 - smoothstep(0.3, 1.0, s)) * mix(1.0, 0.6, s);
            if electric {
                // A PPC's: a whisp of its blue glow's own, no more.
                a *= 0.12;
            }
            colour = vec4<f32>(EXPLOSION_SMOKE_GREY, a);
            // Lit from beneath by the fire while it burns (the shading
            // weighs it to the smoke's underside, `look.z` 0.25).
            let low = 1.0 - smoothstep(0.0, 0.45, s);
            glow = select(FIRE_GLOW * 1.3, ELECTRIC_BLUE * 0.4, electric) * low * low;
            lit = 0.25;
        }
    } else if kind == KIND_DUST {
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        let q1 = random(seed, which, 21u);
        let q2 = random(seed, which, 22u);
        let q3 = random(seed, which, 23u);
        let q4 = random(seed, which, 24u);
        let s = age / (DUST_LIFE * clamp(w / DUST_WIDE, 1.0, 3.0) * (0.5 + 0.5 * q1));
        if age < 0.0 || s >= 1.0 {
            return out;
        }
        let way = normalize(vec3<f32>(q2 - 0.5, 0.0, q3 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
        var a = 0.0;
        if which < DUST_COLUMN {
            // Up the column: shot up within its first fifth, then hanging,
            // spreading and sinking back.
            let fill = pow(q4, 0.7);
            let shot = 1.0 - pow(1.0 - min(s * 5.0, 1.0), 2.0);
            let up = h * fill * shot - h * 0.2 * fill * s * s;
            place = plume.base + way * w * (0.05 + 0.3 * fill) * (0.3 + 0.7 * sqrt(s)) + vec3<f32>(0.0, up, 0.0);
            radius = w * (0.1 + 0.22 * sqrt(s)) * (0.7 + 0.6 * q3) * mix(1.0, 0.6, fill);
            a = DUST_COVER * smoothstep(0.0, 0.03, s) * (1.0 - smoothstep(0.25, 1.0, s));
        } else {
            // The skirt, rolling out low over the ground.
            place = plume.base + way * w * (0.1 + 0.5 * sqrt(s)) + vec3<f32>(0.0, w * 0.06 * (1.0 + s), 0.0);
            radius = w * (0.14 + 0.2 * sqrt(s)) * (0.7 + 0.6 * q4);
            a = DUST_COVER * 0.8 * smoothstep(0.0, 0.05, s) * (1.0 - smoothstep(0.35, 1.0, s));
        }
        let packed = plume.kind_seed.x;
        let soil = vec3<f32>(f32((packed >> 8u) & 0xFFu), f32((packed >> 16u) & 0xFFu), f32(packed >> 24u)) / 255.0;
        colour = vec4<f32>(min(soil * DUST_LIGHTER, vec3<f32>(1.0)), a);
    } else if kind == KIND_SPLASH {
        let age = clock - f32(seed) / TICKS_PER_SECOND;
        let q1 = random(seed, which, 11u);
        let q2 = random(seed, which, 12u);
        let q3 = random(seed, which, 13u);
        let way = normalize(vec3<f32>(q2 - 0.5, 0.0, q3 - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
        var a = 0.0;
        // **A heavy body's entry** (ADR 0218): bit 8, its part in the two
        // bits over it. `h` is how high its crown is thrown and `w` how far
        // across it falls back; the water flies as a thrown thing does, at
        // PLUNGE_PACE of the time gravity would give it (all of it: a
        // 10 m crown is 2.9 s in the air, and that time is its weight).
        let heavy = ((plume.kind_seed.x >> 8u) & 1u) == 1u;
        let part = (plume.kind_seed.x >> 9u) & 3u;
        let flight = 2.0 * sqrt(2.0 * max(h, 1.0) / 981.0) * PLUNGE_PACE;
        let lasts = select(SPLASH_LIFE * (0.55 + 0.45 * q1), flight, heavy);
        let s = age / lasts;
        if age < 0.0 || (!heavy && s >= 1.0) {
            return out;
        }
        if heavy {
            // Its own numbers, by its copy (bits 11 and 12): three crowns
            // of one entry are three sets of drops.
            let rs = seed ^ (((plume.kind_seed.x >> 11u) & 3u) * 40503u);
            let k1 = random(rs, which, 21u);
            let k3 = random(rs, which, 23u);
            let out_way = normalize(vec3<f32>(random(rs, which, 24u) - 0.5, 0.0, random(rs, which, 25u) - 0.5) + vec3<f32>(0.0001, 0.0, 0.0));
            let f = 0.5 + 0.5 * random(rs, which, 14u);
            if part == 0u {
                // The crown: each drop thrown out and up at its own pace,
                // the fastest the highest and the farthest, fine, streaked
                // along its way, spreading to spray as it falls.
                let u = age / (flight * f);
                if u >= 1.0 {
                    return out;
                }
                let rise = 4.0 * h * f * f * (1.0 - 2.0 * u);
                let reach = 0.5 * w * f * (0.55 + 0.45 * k1);
                place = plume.base + out_way * (w * 0.1 + reach * u) + vec3<f32>(0.0, 4.0 * h * f * f * u * (1.0 - u), 0.0);
                radius = w * (0.02 + 0.028 * k3) * (1.0 + 1.5 * u);
                along = normalize(out_way * reach + vec3<f32>(0.0, rise, 0.0));
                stretch = 1.0 + 2.6 * (1.0 - u);
                a = 0.9 * smoothstep(0.0, 0.05, u) * (1.0 - smoothstep(0.6, 1.0, u));
            } else if part == 1u {
                // The column that rebounds where it went in, a moment
                // after: narrow, higher than the crown, falling on itself.
                let u = (age - 0.22 * flight) / (flight * 0.95 * f);
                if u <= 0.0 || u >= 1.0 {
                    return out;
                }
                place = plume.base + out_way * w * 0.06 * k1 * (1.0 + u) + vec3<f32>(0.0, 4.8 * h * f * f * u * (1.0 - u), 0.0);
                radius = w * (0.028 + 0.025 * k3) * (1.0 + 1.1 * u);
                along = vec3<f32>(0.0, 1.0, 0.0);
                stretch = 1.0 + 2.2 * (1.0 - u);
                a = 0.9 * smoothstep(0.0, 0.06, u) * (1.0 - smoothstep(0.55, 1.0, u));
            } else if part == 2u {
                // The mist: born as the crown flies, rising a little and
                // spreading, hanging PLUNGE_MIST flights before it is gone.
                let u = (age - 0.5 * flight * k1) / (flight * PLUNGE_MIST * (0.6 + 0.4 * f));
                if u <= 0.0 || u >= 1.0 {
                    return out;
                }
                place = plume.base + out_way * w * (0.1 + 0.42 * k1) * sqrt(u) + vec3<f32>(0.0, h * (0.12 + 0.4 * f) * sqrt(u), 0.0);
                radius = w * (0.11 + 0.18 * u);
                a = 0.26 * smoothstep(0.0, 0.12, u) * (1.0 - u) * (1.0 - u);
            } else {
                // The surge: mist rolling out along the water from the
                // crown's foot, slowing, low, hanging longest of all.
                let u = (age - 0.15 * flight * k1) / (flight * PLUNGE_SURGE);
                if u <= 0.0 || u >= 1.0 {
                    return out;
                }
                let gone = 1.0 - (1.0 - u) * (1.0 - u);
                place = plume.base + out_way * w * (0.12 + 0.8 * gone * (0.5 + 0.5 * k3)) + vec3<f32>(0.0, w * 0.03 * (1.0 + 2.0 * u), 0.0);
                radius = w * (0.06 + 0.1 * u);
                a = 0.4 * smoothstep(0.0, 0.08, u) * (1.0 - u);
            }
        } else if which >= PUFFS - SPLASH_FROTH {
            // Froth spreading from the foot.
            place = plume.base + way * w * (0.15 + 0.5 * sqrt(s)) + vec3<f32>(0.0, h * 0.02, 0.0);
            radius = w * 0.16 * (0.6 + 0.8 * s);
            a = 0.7 * (1.0 - smoothstep(0.3, 1.0, s));
        } else {
            // The column: water all the way up, each droplet riding its own
            // share of the way from the surface to the top as the top is
            // thrown up and falls back; spreading out as it falls, fuller
            // and wider at the foot.
            let fill = pow(random(seed, which, 14u), 0.8);
            let top = h * 4.0 * s * (1.0 - s);
            place = plume.base + way * w * (0.08 + 0.35 * s * (0.4 + q2)) * (0.5 + fill) + vec3<f32>(0.0, top * fill, 0.0);
            radius = w * mix(0.2, 0.08, fill) * (1.0 - 0.35 * s) * (0.7 + 0.6 * q3);
            a = SPRAY_COVER * smoothstep(0.0, 0.04, s) * (1.0 - smoothstep(0.55, 1.0, s));
        }
        colour = vec4<f32>(SPRAY_WHITE, a);
        glow = SPRAY_WHITE * SPRAY_SHEEN;
    } else if kind == KIND_SPRAY {
        // Thrown from round the feet, out and up, falling back.
        let born = side * w * 0.25 * sqrt(r3);
        let out = side * w * SPRAY_REACH * t * (0.5 + 0.5 * r1);
        let arc = h * 4.0 * t * (1.0 - t) * (0.5 + 0.5 * r2);
        place = plume.base + born + out + vec3<f32>(0.0, arc, 0.0);
        radius = w * mix(SPRAY_SIZE.x, SPRAY_SIZE.y, t) * (0.7 + 0.6 * r3);
        // A Mech standing still only stirs the water: low spray covers less.
        let a = SPRAY_COVER * clamp(h / 250.0, 0.3, 1.0) * smoothstep(0.0, 0.06, t) * (1.0 - smoothstep(0.55, 1.0, t));
        colour = vec4<f32>(SPRAY_WHITE, a);
        glow = SPRAY_WHITE * SPRAY_SHEEN;
    } else {
        var start = 0.0;
        var rise = SMOKE_RISE;
        var size = SMOKE_SIZE;
        var cover = SMOKE_COVER;
        var grey = SMOKE_GREY;
        if kind == KIND_FIRE {
            start = FIRE_SMOKE_FROM;
            rise = FIRE_SMOKE_RISE;
            size = FIRE_SMOKE_SIZE;
            cover = FIRE_SMOKE_COVER;
            grey = FIRE_SMOKE_GREY;
            // The flames under it light it while it is low.
            let low = 1.0 - smoothstep(0.0, 0.35, t);
            glow = FIRE_GLOW * 0.55 * low * low * glowing;
        }
        // Buoyant: quick off the stack, slowing as it cools; leaning over
        // downwind the higher it goes; wandering as it spreads.
        let up = h * (start + rise * pow(t, 0.75));
        // Straight out of the stack first (the owner, 2026-10-25: the
        // smaller tower's column read off its middle while each puff
        // wandered from the rim): the wander grows as t^1.5, the lean as
        // t^2.5.
        let lean = wind * h * SMOKE_LEAN * pow(t, 2.5);
        let wander = side * w * 0.35 * pow(t, 1.5) * (0.4 + r3);
        let roll = vec3<f32>(sin(clock * 0.35 + f32(which) * 2.3), 0.0, cos(clock * 0.29 + f32(which) * 1.9)) * w * 0.1 * pow(t, 1.5);
        place = plume.base + vec3<f32>(0.0, up, 0.0) + lean + wander + roll;
        radius = w * mix(size.x, size.y, sqrt(t)) * (0.8 + 0.4 * r1);
        // Thickening out of the stack, thinning away at the top.
        let a = cover * smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.45, 1.0, t));
        // Lit by the sun and the sky: shaded per fragment below; the lower
        // column, thicker over it, darker.
        let thick = mix(0.62, 1.0, smoothstep(0.0, 0.6, t));
        colour = vec4<f32>(grey * thick, a);
    }
    let sides = across();
    // Its octagon (`octagon`); a puff stretched along its way judged by its
    // width across.
    let corner = octagon(index % CORNERS, as_quad(place, radius));
    var at = place + (sides[0] * corner.x + sides[1] * corner.y * tall) * radius;
    if stretch > 1.0 {
        // Stretched along its way: its head where it is, its tail
        // `stretch` times its width back along its way in the world, so
        // streaks laid end to end meet whatever the view; as wide as its
        // radius across the screen.
        let forward = frame.forward.xyz;
        let tail = place - along * stretch * radius;
        let flat = along - forward * dot(along, forward);
        if dot(flat, flat) > 1e-6 {
            let e = normalize(cross(forward, flat));
            at = (place + tail) * 0.5 + (place - tail) * 0.5 * corner.y + e * corner.x * radius;
        }
    }
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.corner = corner;
    // **Faded at the eye** (item 13): a puff within NEAR_FADE of the eye
    // fades away, so one burst against the cockpit is fire round the view,
    // not a wall across it.
    let near = smoothstep(NEAR_FADE.x, NEAR_FADE.y, out.clip.w);
    out.colour = colour * near;
    out.glow = glow * near;
    out.fog = fog_colour_at(out.clip.w, at);
    // **A billboard the fade draws at nothing covers no pixel** (ADR 0218):
    // every corner of one not stretched along its way stands at its
    // centre's depth, so all of it is faded or none is; put past the far
    // plane it is clipped whole. A hot Mech's own steam, round the pilot's
    // eye, cost the GTX 960 3.4 ms a frame of pixels that changed nothing.
    // (Above the stage's last lines, which `plumes.rs`'s probe matches.)
    if near <= 0.0 && stretch <= 1.0 {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    out.look = vec4<f32>(1.0 - fog_share_at(out.clip.w, at), f32(which) + r1 * 61.0, lit, r2);
    out.spin = spin_of(out.look);
    out.right = vec4<f32>(sides[0], pow(clamp(dot(frame.forward.xyz, -frame.sun.xyz), 0.0, 1.0), 4.0));
    out.up = sides[1];
    return out;
}

// **The lattice's hashes, worked out once** (ADR 0145): `hashes` holds
// `random(u32(x + 4096), u32(y + 4096), 7u)` for x and y from HASH_FROM,
// HASH_SIDE of each (`plumes.rs`, `lattice_hash`), the same 24-bit numbers
// to the bit; a lattice cell inside it reads its four corners in one gather
// rather than hashing each (the GTX 960's pixels, where a 32-bit integer
// multiply takes several instructions and the noise was most of a smoke
// pixel's work). A cell outside (an explosion's churn, which runs on with
// the clock) hashes them as before.
@group(0) @binding(1) var hashes: texture_2d<f32>;
@group(0) @binding(2) var hash_sampler: sampler;
const HASH_FROM: i32 = -16;
const HASH_SIDE: i32 = 128;

// **Value noise** on the integer hash, for the puffs' texture.
fn lattice(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let at = i - vec2<i32>(HASH_FROM);
    var a: f32;
    var b: f32;
    var c: f32;
    var d: f32;
    if all(at >= vec2<i32>(0)) && all(at < vec2<i32>(HASH_SIDE - 1)) {
        // The four texels about their shared corner: x (i, j+1), y (i+1,
        // j+1), z (i+1, j), w (i, j).
        let g = textureGather(0, hashes, hash_sampler, vec2<f32>(at + 1) / f32(HASH_SIDE));
        a = g.w;
        b = g.z;
        c = g.x;
        d = g.y;
    } else {
        a = random(u32(i.x + 4096), u32(i.y + 4096), 7u);
        b = random(u32(i.x + 4097), u32(i.y + 4096), 7u);
        c = random(u32(i.x + 4096), u32(i.y + 4097), 7u);
        d = random(u32(i.x + 4097), u32(i.y + 4097), 7u);
    }
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// **A puff's texture**: its own noise, by its spun corner and its number's
// offset. Read where a branch of `fs_main` uses it, not ahead of them all,
// so a kind that draws none of it does not pay for it (the M2's heavy
// fight, 2026-10-28: the fireballs, every one of their pixels).
fn puff_noise(spun: vec2<f32>, offset: vec2<f32>) -> f32 {
    return 0.65 * lattice(spun * 2.2 + offset) + 0.35 * lattice(spun * 5.1 + offset.yx);
}

@fragment
fn fs_main(in: Puff) -> @location(0) vec4<f32> {
    let c = in.corner;
    let r2 = dot(c, c);
    if r2 >= 1.0 {
        discard;
    }
    // Each puff's texture its own (`spin_of`, worked out at its corners).
    let offset = in.spin.xy;
    let spun = vec2<f32>(c.x * in.spin.z - c.y * in.spin.w, c.x * in.spin.w + c.y * in.spin.z);
    // The texture's own noise is read only where it is used (`puff_noise`):
    // a glow, a streak, a beam, a spark and an explosion's fireball read
    // none of it.
    let visible = in.look.x;
    if in.look.z > 8.5 {
        // A round glow: light falling off from its middle.
        return vec4<f32>(in.colour.rgb * exp(-r2 * 3.0) * visible, 0.0);
    }
    if in.look.z > 7.5 {
        // A bolt's streak or trail: as a beam's, fading to its tail (the
        // stretched puff's far end, `c.y` -1).
        let across = abs(c.x);
        let toward_head = c.y * 0.5 + 0.5;
        let profile = exp(-across * across * 3.5) * toward_head;
        return vec4<f32>(in.colour.rgb * profile * visible, 0.0);
    }
    if in.look.z > 6.5 {
        // A laser's beam: light across its width, softest at its edge.
        let across = abs(c.x);
        let profile = exp(-across * across * 3.5);
        return vec4<f32>(in.colour.rgb * profile * visible, 0.0);
    }
    if in.look.z > 5.5 {
        // A PPC's spark: a line of light the streak's whole length, white
        // at its core in a faint halo, soft at its ends.
        let across = abs(c.x);
        let core = exp(-across * across * 120.0);
        let halo = exp(-across * across * 6.0) * 0.22;
        let ends = 1.0 - smoothstep(0.55, 1.0, abs(c.y));
        let light = (vec3<f32>(1.6) * core + in.colour.rgb * halo) * ends;
        return vec4<f32>(light * visible, 0.0);
    }
    if in.look.z > 4.5 {
        // A PPC's sear: a ragged ring of light at its rim, added.
        let rho = sqrt(r2);
        let bearing = c / max(rho, 0.0001);
        let ragged = 0.6 * lattice(bearing * 3.0 + offset) + 0.4 * lattice(bearing * 9.0 + offset.yx);
        let rim = 0.62 + 0.25 * ragged;
        let noise = puff_noise(spun, offset);
        let ring = (1.0 - smoothstep(0.0, 0.12, abs(rho - rim))) * (0.6 + 0.4 * noise);
        return vec4<f32>(in.colour.rgb * ring * visible, 0.0);
    }
    if in.look.z > 2.5 {
        // An explosion's flash, fireball or flame puff, jagged rather than
        // round (the owner, the night video: "rather than the oval yellow
        // and orange plumes ... a bit more jagged and explosion-like"): its
        // edge thrown out in licks by layered noise read round its rim, its
        // inside turbulent, hot white-yellow where the noise runs high and
        // dark red-brown where it runs low; both churning with the clock.
        // Its light added, its body covering some of what is behind it.
        let rho = sqrt(r2);
        let bearing = c / max(rho, 0.0001);
        let churn = offset + vec2<f32>(frame.forward.w * 0.7, -frame.forward.w * 1.1);
        let ragged = 0.5 * lattice(bearing * 2.0 + churn)
            + 0.3 * lattice(bearing * 5.0 + churn.yx * 1.7)
            + 0.2 * lattice(bearing * 11.0 + churn * 2.3);
        let edge = 0.42 + 0.55 * ragged;
        // Torn, not stamped: a soft band at the edge, and a faint glow
        // past it.
        let body = (1.0 - smoothstep(edge - 0.2, edge, rho)) + 0.18 * exp(-r2 * 3.0) * (1.0 - smoothstep(edge, 1.0, rho));
        let swirl = 0.5 * lattice(spun * 3.0 + churn)
            + 0.3 * lattice(spun * 7.0 - churn)
            + 0.2 * lattice(spun * 15.0 + churn.yx);
        let hot = smoothstep(0.3, 0.85, swirl + 0.45 * (1.0 - rho));
        let shade = mix(vec3<f32>(0.42, 0.22, 0.14), vec3<f32>(1.25, 1.15, 1.0), hot);
        let light = in.colour.rgb * shade * body * mix(0.3, 1.0, hot) * visible;
        let a = in.colour.a * body * mix(0.55, 1.0, hot) * visible;
        return vec4<f32>(light, a);
    }
    if in.look.z > 1.5 {
        // A blast mark: the burn's reach wandering by bearing (read round
        // a circle, so it meets itself), torn finer by the texture, its
        // middle scorched darker; and the scrapes, each a line from near
        // the centre tapering out to its own length. Thinned by the fog.
        // Its number rounded, not cut (ADR 0145, the octagons): the same at
        // every corner, but interpolated across a thin triangle it can land
        // a rounding under itself, and a cut number is another mark's
        // scrapes.
        let mark = u32(round(in.look.y));
        let rho = sqrt(r2);
        let bearing = c / max(rho, 0.0001);
        let wander = 0.6 * lattice(bearing * 1.7 + offset) + 0.4 * lattice(bearing * 4.3 + offset.yx);
        let reach = mix(MARK_REACH.x, MARK_REACH.y, wander);
        let noise = puff_noise(spun, offset);
        let burn = 1.0 - smoothstep(reach * 0.55, reach, rho + (noise - 0.5) * 0.12);
        let scorched = 1.0 - smoothstep(0.0, reach * 0.45, rho);
        var scrape = 0.0;
        for (var k = 0u; k < MARK_SCRAPES; k++) {
            let way = random(mark, k, 33u) * 6.2831853;
            let d = vec2<f32>(cos(way), sin(way));
            let length = mix(0.65, 1.0, random(mark, k, 34u));
            let along = dot(c, d);
            let off = abs(c.x * d.y - c.y * d.x);
            if along > reach * 0.3 && along < length {
                let taper = 1.0 - along / length;
                let width = mix(0.035, 0.07, random(mark, k, 35u)) * (0.4 + taper);
                let line = (1.0 - smoothstep(width * 0.4, width, off)) * pow(taper, 0.6);
                scrape = max(scrape, line * mix(0.6, 0.9, random(mark, k, 36u)));
            }
        }
        let cover = max(burn * mix(0.8, 1.0, scorched), scrape);
        let a = in.colour.a * cover * (0.78 + 0.22 * noise) * visible;
        return vec4<f32>(in.colour.rgb * a, a);
    }
    if in.look.z > 0.5 {
        // A flame's tongue, round below and pointed above: its light,
        // softest at its rim and torn by the texture, faded by the fog.
        let tongue = vec2<f32>(c.x * (1.0 + 0.8 * max(c.y, 0.0)), c.y);
        let noise = puff_noise(spun, offset);
        let core = exp(-dot(tongue, tongue) * 3.6) * smoothstep(0.2, 0.8, noise + 0.3 * (1.0 - r2));
        return vec4<f32>(in.colour.rgb * core * visible, 0.0);
    }
    // A ball of smoke: its rounded side towards the eye, billowed by its
    // texture so its surface is lumpy rather than smooth.
    let towards = -frame.forward.xyz;
    let noise = puff_noise(spun, offset);
    let bulge = (noise - 0.5) * 0.5;
    let n = normalize((in.right.xyz * c.x + in.up * c.y) * (1.0 + bulge) + towards * sqrt(1.0 - r2));
    // The sky's light, less underneath; the sun's, falling off round the
    // ball's far side; the ground's bounce from below.
    var light = frame.ambient.rgb * mix(0.55, 1.0, n.y * 0.5 + 0.5);
    if frame.sun.w > 0.5 {
        let to_sun = -frame.sun.xyz;
        let wrap = clamp(dot(n, to_sun) * 0.5 + 0.5, 0.0, 1.0);
        // Its edge lit through when the sun is behind it.
        let through = in.right.w * (1.0 - sqrt(1.0 - r2)) * 0.6;
        light += frame.sun_colour.rgb * (pow(wrap, 1.6) + through);
    }
    if frame.fill.w > 0.5 {
        let wrap = clamp(dot(n, -frame.fill.xyz) * 0.5 + 0.5, 0.0, 1.0);
        light += frame.fill_colour.rgb * wrap * wrap * 0.7;
    }
    light = mix(light, vec3<f32>(dot(light, vec3<f32>(0.2126, 0.7152, 0.0722))), DESATURATE);
    // An explosion's smoke takes the fire's light on its underside.
    let underside = select(1.0, mix(1.7, 0.25, n.y * 0.5 + 0.5), in.look.z > 0.1);
    var colour = in.colour.rgb * light + in.glow * underside;
    let share = 1.0 - visible;
    colour = mix(colour, in.fog, share);
    let density = exp(-r2 * 2.6) * smoothstep(0.15, 0.75, noise + 0.25 * (1.0 - r2));
    let a = clamp(in.colour.a * density, 0.0, 1.0);
    return vec4<f32>(colour * a, a);
}

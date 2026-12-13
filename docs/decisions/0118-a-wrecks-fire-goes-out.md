# ADR 0118: A wreck's fire goes out at its burn's end instead of shrinking away; heavy hits blow chunks out of the ground and buildings

- Status: **Building**, 2026-11-02, the fleet's `fx` lane, item 1 of
  design notes's debris round; unflown. **An Enhanced
  departure** in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md), under
  [ADR 0104](0104-enhanced-debris-the-thing-broken.md)'s debris. Classic
  draws the original's burn (ten seconds of pops over the wreck, which
  simply stop) and has no such fire. No `RULE` version: nothing here
  reaches the simulation.
- The owner (2026-11-02): "Debris flames shouldn't shrink away"; asked
  "Enhanced only, or Classic too?", he answered Enhanced only.

## Context

The simulation burns a wreck for `WRECK_BURN_TICKS` (0x712, 1,810 ticks,
10 s) and drops it from `EffectPool::wrecks()` the tick its burn runs out.
Under Enhanced the client draws each burning wreck a continuous fire
(item 9's lit fire, `PlumeKind::Fire`, 8.5 m across and 19 m high): 28
flame tongues living 0.7 to 1.3 s and 20 puffs of smoke living 4 to 6 s,
each puff looping statelessly on the frame's clock and the plume's seed.

Before this ADR the fire's width and height were both scaled by
`min(left / 1.5 s, lit / 2 s, 1)`: over the burn's last 1.5 s **the whole
fire, flames and smoke, shrank to nothing**, and the tick the burn ended
the plume was gone, smoke in mid-air included.

## Decision

1. **The client keeps each wreck's fire past its burn** (`debris.rs`,
   `WreckFire` and `keep_fires`): matched each step to the simulation's
   burns by the wreck it burns on (`Wreck::of`), a released burn (no
   wreck, after a regeneration) by place. A burn with no fire starts one;
   a fire whose burn has gone goes out at that tick, keeps its last place,
   and is dropped once its last smoke is done (2.5 + 6 s later). A new
   burn on the same wreck after one went out is a fire of its own.
2. **Full size to the end**: only the catching at the start
   (`lit / 2 s`) scales the fire. Mid-burn the plume is the plain
   `PlumeKind::Fire`, the same bytes as before.
3. **The shader stops new flames, not old ones**: from 2 s before the
   burn's end the plume is a `PlumeKind::FireOut(tick)` (mercs-render,
   additive; the kind word `1 | tick << 8`, 24 bits). In `plumes.wgsl`'s
   `vs_main`, each puff's generation's birth (`(floor(running) - phase) *
   period`, the generation formula itself) is held against the out time:
   - a flame born after it is not drawn; over the `FIRE_GUTTER` (1 s)
     before it fewer are born (kept while a fresh random is below
     `(out - born) / FIRE_GUTTER`), so the tongues thin out rather than
     shrink, each living out its own 0.7 to 1.3 s;
   - a smoke puff is born on, thinning the same way, until
     `FIRE_SMOULDER` (2.5 s) after it, so the last smoke rises off the
     debris and thins away at the top as smoke always does;
   - the flames' glow on the smoke fades from `out - FIRE_GUTTER` to
     `out + 1.3 s`, with the flames.
4. **The light follows the flames**: the fire's point light is full until
   `FIRE_GUTTER` before the end and gone 1.3 s after it (a smoothstep, as
   the shader's glow); a fire gone out gives none.
5. **`MERCS_WRECK_FIRE=shrink`** brings back the fire as it was, exactly
   (its dying term, the plain kind, gone with its burn).
   `MERCS_DEBRIS_COST_OFF=fires` leaves out the new kind too.

Not changed tonight (the orchestrator's decision, the owner's flight
first): the flamers' fires, the brands' ground fires and the map's fires,
which also shrink at their ends; the same shader path serves them if he
wants them to go out the same way. (ADR 0122 moved the brands' fires to
it, then the flamers' and the map's, `MERCS_FIRE_END=shrink` their
control.)

## Evidence

**`--probe wreck-fire-review bet1scn1`** (the first AI Mech, a Commando,
killed on the ground with `MERCS_WRECK_FIRE_LIFT=0`; a frame every 30
ticks to 20 s after the death, 1280x800, the 3090), with and without
`MERCS_WRECK_FIRE=shrink`; the burn ends between ticks 1,800 and 1,830:

- **The control**: the two runs' frames are equal to the byte through
  tick 1,530 (8.45 s, the last frame before the old fire began to die
  down at 1.5 s before the end) and again from tick 3,210 (17.7 s, the new
  fire's last smoke done); differing from 1,560 on, as they must.
- **The whole scene** (`end-a`): the old fire's column is gone by 9.6 s;
  the new one stands full size through the end and on.
- **The fire alone** (`MERCS_DEBRIS_COST_OFF=blasts,flames,dust,trails,marks,pieces`,
  the pops' flares and debris left out; `iso-1`, `iso-2`): the old fire
  shrinks from 9.1 s and is gone at 9.6 s; the new one burns at full size
  to 9.6 s, its flames thin out from 9.9 s and are gone by 10.4 s, its
  smoke column is born on and lifts off the ground from about 11 s,
  rising and thinning away by 16 to 17.6 s. The brands' small ground
  fires are the same in both. (In this pair two early frames, 0.8 and
  1.0 s, also differ in the dash's tactical display alone, the cockpit's
  own timing; nothing in the world.)
- The probe's own verdict prints `FAIL` and exits 1 here: it is the
  mid-jump fall's check, and these runs kill the Mech on the ground.

**The cost** (the 3090 at 1920x1200, `MERCS_WRECK_FIRE_TIMED=1` with
`MERCS_SELFTEST_PROFILE=1`, 561 frames from 10.2 s to 19.5 s, four runs in
the order new, old, old, new): the GPU's row "world: plumes and trails"
mean 0.107 and 0.102 ms against 0.097 and 0.096 ms (+0.006 to +0.011 ms),
95th percentile 0.203 and 0.191 against 0.180 and 0.179 ms; the frame
span 1.69 to 1.77 ms either way (its spread between runs is larger than
the difference). Mid-burn the plumes are the same bytes as before, so
the cost there is the shader's added test alone. **The GTX 960's
measurement is owed.**

Unit tests (`debris::tests`): the fire's life (catching, full size to the
end, out the tick its burn goes, kept until its smoke is done, dropped
after), the plain kind mid-burn and the kind word, the light, a released
burn kept by place and a new burn on the same wreck a fire of its own, the
shader's times; `hardware::plumes::tests::the_shader_parses_and_validates`.

## Consequences

- A wreck's fire is on screen about 8.5 s longer (its smoke): one more
  full plume per wreck for that time, in a big fight a few.
- The out tick rides in 24 bits: a mission's clock past 25 hours would
  pin the out time (no such mission).
- The `--probe wreck-fire-review` gains `MERCS_WRECK_FIRE_SECONDS`,
  `MERCS_WRECK_FIRE_FROM` and `MERCS_WRECK_FIRE_TIMED`; its frames are
  named `fire-TTTT.png` (four digits).

## Part two: heavy hits blow chunks out of the ground and buildings

- Status: **Building**, 2026-11-02, the fleet's `fx` lane, item 2 of the
  debris round; unflown. **An Enhanced departure**, under the same debris
  gate (`debris::chosen`: not under Classic's look, nor with
  `MERCS_DEBRIS=cards`). Classic draws exactly what it drew: its burst
  cards stay, and nothing here runs. No `RULE` version: nothing reaches
  the simulation.
- The owner (2026-11-02): chunks blow out of buildings and terrain when
  hit by missiles or heavier weapons (AC/10, AC/20, PPC, Gauss and the
  like), thrown from the hit point and sized by the weapon; asked
  "Enhanced only, or Classic too?", he answered Enhanced only.

### Context

`MissionRuntime::step_impacts` holds every shot that struck in the step,
presentation only: its target (`GROUND_TARGET`, a scenery index from
`SCENERY_TARGET_BASE`, a thrown part, an actor), weapon type, impact
effect, damage, entry point and line. Before this part, under Enhanced, a
ballistic round's or a missile's burst cards were each answered by 6 clods
(ground) or 4 chips (building) of 8 to 60 cm at 4 to 11 m/s whatever the
weapon (a Gauss slug 3 times as many), and a PPC, whose effect is not a
burst, threw nothing.

### Decision

1. **Each step's impacts are classed by weapon** (`debris/chunks.rs`,
   `Class::of`, from the catalog's `impact_effect`, `weapon_type` and
   damage): a missile's warhead (effect 3: an LRM's one point, an SRM's
   or a Streak's two), a PPC's (6), a Gauss slug (11, type 7), an AC/20's
   and an AC/10's shell (11, damage 20 and 10; the AC/2 and AC/5 keep
   only their clods), a torpedo's (34) and Arrow IV's (35). Lasers,
   machine guns, AMS, flamers, infernos, the NARC and the nuke throw none.
   A unit test walks the catalog: 33 records classed, the rest not.
2. **A hit on the ground or a piece of scenery throws a blowout**
   (`chunks::answer`, from `Debris::observe` once a step); one on a Mech,
   a thrown part, or within half a metre over water (a splash's own
   test) throws none, so a torpedo throws chunks only above water. **By
   eye, for the owner to judge in flight:**

   | Class | Chunks | Across | Speed | Dust plume (width) |
   | --- | --- | --- | --- | --- |
   | LRM | 2 | 15-35 cm | 3-7 m/s | none (the burst's stands) |
   | SRM, Streak | 3 | 20-45 cm | 4-8 m/s | none (the burst's stands) |
   | AC/10 | 5 | 25-60 cm | 5-10 m/s | 350 |
   | PPC | 6 | 25-70 cm, scorched, glowing | 5-11 m/s | 400 |
   | Gauss | 8 | 30-80 cm | 8-16 m/s | 450 |
   | AC/20 | 9 | 30-100 cm | 6-12 m/s | 500 |
   | Torpedo (above water) | 9 | 30-100 cm | 6-12 m/s | 500 |
   | Arrow IV | 12 | 30-120 cm | 6-14 m/s | 650 |

   Sizes run small more often than large (the square of a draw). The
   torpedo's row borrows the AC/20's (the plan gave it none).
3. **Thrown out of the surface it entered**, in a cone 40 degrees about
   the way out: off the ground its normal (from the support heights a
   metre each way) leaned back towards the shooter; off a building the
   face of the scenery box nearest the entry, lifted a little (`-line`
   where the entry is not near the box); a Gauss slug's off the ground
   on along its glancing line in a 25-degree cone.
4. **Each chunk rests where it comes down**: its rest height is sampled
   once at the throw, under the point its first fall reaches, from 4 m
   over a ground hit (a rise, or a roof it flies onto) and from the hit's
   own height off a wall, so a wall's chunks do not land on its roof.
   They fly, bounce once and lie `chunks::LIE_SECONDS` (12 s, the clods'
   25 being for a fight's lasting litter) and sink over 3 s through the
   pieces' own law, moved unchanged into `debris::Fall` (`Throw::flown`
   now calls it with the clods' 25 s).
5. **Look**: the stone meshes, in the dressing's instanced batches beside
   the pieces; off the ground clods of the soil's colour and greyed
   stones (as the clods); off a building its two main colours, a third of
   them flattened into slabs; a PPC's darkened to 30% and glowing, cooling
   from white-hot over 1.5 s.
6. **Dust**: AC/10 and up raise one `PlumeKind::Dust` plume (no new kind)
   in the soil's or the building's first colour, one a cluster within
   5 m on a step; where it does, the burst's own first-card dust at that
   hit is left out, so there are not two. The missiles keep their burst's
   dust.
7. **Held apart**: at most 96 blowouts (`MAX_BLOWOUTS`), the oldest going
   first, so a fight's chunks do not push out the clods, marks or parts;
   culled once unseen for `UNSEEN_SECONDS` as the throws are; drawn within
   300 m. A clock run back drops them.
8. **Levers**: `MERCS_HIT_CHUNKS=off` (the control: no chunks, the
   burst's dust back); `chunks` in `MERCS_DEBRIS_COST_OFF` (the chunks and
   their dust left undrawn, still thrown).

### Evidence

`--probe debris-review gra1scn1` (release, 1280 x 800), one round of the
weapon fired at the ground 20 m ahead, and (`MERCS_DEBRIS_REVIEW_TARGET=wall`,
new) at the near face of the nearest standing static object, which stays
up; frames 0.15, 0.35, 0.85, 2.05 and 5 s after the shot (the impacts land
0.04 to 0.13 s after it), each against `MERCS_HIT_CHUNKS=off`. The probe
now prints every impact with its class and the chunks held: an AC/20 on
the ground `(1 blowout, 9 chunks, 1 dust)`, Arrow IV `(1, 12, 1)`, an
LRM's one missile `(1, 2, 0)`; on the wall the target `0x1001c` (scenery
28), the same counts.

Pixels differing from the control in a 400 x 300 crop about the hit
(more than 8 of 255 in brackets):

| Weapon | 0.35 s | 0.85 s | 2.05 s | 5 s |
| --- | --- | --- | --- | --- |
| LRM-20 (one missile), ground | 35 (34) | 37 (32) | 36 (32) | 36 (30) |
| SRM-6 (one), ground | 156 (141) | 186 (136) | 226 (215) | 226 (216) |
| AC/10, ground | 9,351 (856) | 18,678 (1,467) | 18,011 (1,706) | 623 (595) |
| PPC, ground | 6,864 (1,724) | 26,524 (11,522) | 31,925 (4,850) | 196 (196) |
| Gauss, ground | 18,052 (4,991) | 31,087 (7,552) | 41,957 (8,746) | 435 (407) |
| AC/20, ground | 16,594 (4,189) | 34,065 (8,452) | 46,961 (11,276) | 1,418 (1,385) |
| Arrow IV, ground | 15,510 (3,692) | 35,398 (6,459) | 56,745 (15,709) | 25,499 (602) |
| AC/20, wall | 14,586 (6,330) | 27,265 (17,611) | 32,762 (19,934) | 0 |
| Arrow IV, wall | 16,430 (9,731) | 30,549 (20,007) | 49,231 (34,919) | 0 |

Looked at: the chunks fly out of the fireball as dark angular stones,
larger than the clods, and lie about the hit at 5 s; the PPC's glow orange
at 0.35 to 0.85 s and lie dark by 2 s; off the wall they leave its face
towards the player, the dust a wider, lighter puff in the wall's colour.
The wall's chunks at 5 s lie at its foot, which this framing hides under
the dash (hence 0 in the crop). Sheets (on over off):
`<lane-scratch>\fx\sheets\ground-<weapon>.png` and
`wall-<weapon>.png`.

**Cost on this PC (RTX 3090, 1920 x 1200)**: the probe's cost run
(`MERCS_DEBRIS_REVIEW_COST=1 _COST_FIRE=1`: three Mechs killed, missile
salvos, and every quarter second a PPC, a Gauss slug and an AC/20 round
among them, twice an LRM-20's twenty), now read by the GPU's own timers
(`MERCS_SELFTEST_PROFILE=1`), four runs, on, off, off, on: at most 71
chunks held in 13 blowouts, 8 raising dust (most of the volley strikes the
Mechs, which throw none), 8 plumes more of 13,830.

| Row (mean ms) | on (1) | off (2) | off (3) | on (4) |
| --- | --- | --- | --- | --- |
| world: props (the instanced batches) | 0.032 | 0.025 | 0.025 | 0.031 |
| world: plumes and trails | 2.048 | 2.001 | 1.976 | 1.971 |
| frame span | 3.384 | 3.320 | 3.277 | 3.279 |

The chunks cost about 0.006 ms of the props' row; the plume row and the
frame span move with run order, not the lever (the second "on" is the
lowest plume row). **The GTX 960's and the M2's measurement is owed** (no
R2 run in this lane).

Unit tests (`debris::chunks::tests`): the catalog's classes, the laws
growing with the weapon (dust from the AC/10 up), a chunk leaving a wall's
face and resting on the ground sampled where it lands (lower beyond a
step), lying then gone, rising off the ground towards the shooter, and a
PPC's glow cooling. Not unit-tested (no runtime in the unit tests): the
Mech, thrown-part and water refusals and the cap, which are `answer`'s
and `observe`'s guards. The probe checked the first: an AC/20 round on a
standing Mech (`MERCS_DEBRIS_REVIEW_TARGET=mech`, the crab; impact target
`0x201`) holds no blowout at 0.35 and 1 s.

### Consequences

- A heavy fight on the ground leaves more stones lying for 12 s; the cap
  pops the oldest blowout's chunks at once when a 97th lands.
- The burst's dust at an AC/10-and-up hit is replaced by the larger
  chunk dust, which lingers longer (the shader keeps a plume wider than
  300 up longer).
- The debris review gains `MERCS_DEBRIS_REVIEW_TARGET=wall`, prints each
  impact and the chunks held, and its cost run reads the GPU's timers.
- `debris::Fall` is new and public (`seed`, `gravity`, `ground`, `lie`);
  `Debris::observe` takes a third closure, `wet`.

# ADR 0199: Locked LRMs against dumbfired ones, measured

- Status: **Built**, 2026-11-13 (round twenty-two's lane weapons, item 15
  of design plan; proposed the same day). **Unflown.** The
  owner chose option 2, **"Enhanced leads the target"**: guided missiles
  steer at where the target will be when they arrive, the pull and the
  let-go unchanged, every guided shot (the AI's at him too), `RULE` 100;
  Classic keeps the original's seeker. Built in `213d7aea`; measured
  before and after in *The lead, built*.
- The owner's report (2026-11-13): "Locked on LRMs seem to be doing less
  damage to a target than when they are dumbfired at a target and hit.
  Investigate?" His flight reports are evidence (memory
  `owner-flight-reports-are-evidence`): the question was what he saw, not
  whether.

## In short

**A locked salvo that lands does exactly what a dumbfired one does.** On a
standing Mech, from 200 to 600 m, at every weight and facing, under both
presets' columns, the two land the same missiles and the same points to
the hundredth. **What he saw is the lock missing a target that moves
across his line.** The seeker both original builds use is pure pursuit
with a weak pull: it turns a 100-unit-a-tick missile by at most about a
unit a tick, so it lags a target walking across its line and passes behind
it. At 14.5 m/s square across the line, **no locked missile of 360 landed,
in either preset**, where a dumbfired salvo aimed ahead of the target
landed 88 to 100 per cent; every locked missile lands up to about 7 m/s
across the line, half at 10, none from 14.5 (section 4). On a target walking straight at him or away the
two are equal again. So in a fight a lock earns a pilot nothing against a
Mech that strafes, and a dumbfired salvo that is seen to hit has, by
being seen to hit, done all it can.

The seeker is the recovery (`0x10011A5E`, 8-bit `0x1000C370`;
`docs/behavior/weapons-and-projectiles.md`, *The seeker*), so this is the
original's behaviour, not a defect of the reproduction. A better seeker is a
departure, Enhanced's, for the owner to choose: see *Options*.

**He chose the lead, and it is built** (`RULE` 100, Enhanced only; *The
lead, built*). Measured with the same harness, **every locked missile now
lands on a target crossing at 14.5 and 21.7 m/s, at every course and
range**, where the pursuit landed none square across; the standing target,
and one walking straight at the shooter or away, take exactly what they
took before. Classic's numbers, the control, keep the pursuit's shape.

Two things measured on the way matter for item 14: **most of an LRM's
damage is its impact's splash, not its hit**, and the splash of a salvo
on one Mech is capped by the effect spawner's crowd rule, so an LRM 10
salvo out-damages an LRM 20 salvo on a standing Mech (*The splash*).

## How it was measured

`mercs-session`'s `locked_lrms` tests (archive, ignored; `cargo test -p
mercs-session --release --features instruments --test locked_lrms -- --ignored
--nocapture`, the feature since 2026-12-08,
through `tools/archive-one.sh`). **The mission is assembled as the client
assembles it** (`assembly::start`, `bind_effects`, `configure`,
`install_world`, `install_roof_tiers`, `review_levers`, in that order)
under each preset's whole column (`FlightRules::of(Ruleset::CLASSIC)` and
`ENHANCED`): Classic aims a seeker at the body origin (`MissileAim::Original`),
lets a missed missile crawl and flies the recovered weapon records;
Enhanced aims at the hit sphere's centre, lets a missed missile go (ADR
0163) and flies the balance pass's records (ADR 0176). Every rule the
client sets is set, so the effect pool is bound with its models' radii, the
splash bypass is single player's, and the target's part boxes are its own
chassis's: a stand-in chassis is put in the target actor's place before
`configure` measures anything. `mercs-app`'s wave-5 harness
(`missile_aim_comparison`) builds its runtime by hand, with no part boxes
and no bound effects, and gives the target 100,000 points a face, below
whose float step a splash tick vanishes, so it never saw a splash.

**Per opportunity** (memory `measure-a-rule-per-opportunity`): `sig2scn1`,
the player's Pegasus armed with an LRM 20 and an LRM 10 from their records
(paced by the column, with a bin that never runs dry), the target (a Jenner,
Hunchback, Timber Wolf or Atlas) and the shooter pinned every tick on a
level line in the open, every other actor disarmed and held 300 m behind
the shooter, the target's armour reset to 1,000 a face before each salvo,
every salvo from the same saved random state. **The only difference
between a pair of salvos is the lock**: locked earns it over the dwell;
dumbfired keeps the target selected (so everything that reads the target,
the aim distance among them, is the same) and holds the missile lock
unmade. The torso is tilted onto the target's body origin in both modes.

**The damage is split tick by tick**: a section's loss rounded to whole
missiles is the direct hits on it, the rest is splash. The control: the
whole points equal the step's impacts on the target in every salvo, and
the splash is 7.5/256 for every (burst, target) pair the sweep reported
wherever nothing else in the scene was burning.

## The measurements

### 1. A standing target (1,536 salvos)

Four weights, 200, 400 and 600 m, four facings, two lines, two random
states: 192 salvos a cell.

| Preset | Launcher | Mode | Landed | Direct a salvo | Splash a salvo | Total a salvo | Sections hit | Bursts placed / refused |
| --- | --- | --- | ---: | ---: | ---: | ---: | --- | ---: |
| Classic | LRM 20 | locked | 3,840 of 3,840 | 20.00 | 22.24 | **42.24** | torsos 73%, arms 10%, legs 17% | 576 / 3,232 |
| Classic | LRM 20 | dumbfired | 3,840 of 3,840 | 20.00 | 22.24 | **42.24** | torsos 72%, arms 11%, legs 17% | 576 / 3,251 |
| Classic | LRM 10 | locked | 1,920 of 1,920 | 10.00 | 44.47 | **54.47** | | 1,152 / 768 |
| Classic | LRM 10 | dumbfired | 1,920 of 1,920 | 10.00 | 44.47 | **54.47** | | 1,152 / 768 |
| Enhanced | LRM 20 | locked | 3,840 of 3,840 | 20.00 | 22.24 | **42.24** | torsos 71%, arms 11%, legs 19% | 576 / 3,264 |
| Enhanced | LRM 20 | dumbfired | 3,840 of 3,840 | 20.00 | 22.24 | **42.24** | torsos 69%, arms 11%, legs 19% | 576 / 3,264 |
| Enhanced | LRM 10 | locked | 1,920 of 1,920 | 10.00 | 44.47 | **54.47** | | 1,152 / 768 |
| Enhanced | LRM 10 | dumbfired | 1,920 of 1,920 | 10.00 | 44.47 | **54.47** | | 1,152 / 768 |

The same in every cell (weight, range, facing) to the hundredth. **No
missile was lost, no arrival was a dud, none let go.** Where the hits land
differs a little and the other way from the guess: the locked salvo goes
to the torsos alone on a Jenner and an Atlas (3 sections), the dumbfired
one spreads onto the legs and an arm (5 to 7), because the seeker steers
every missile at one point and the dumbfired salvo flies its spawn scatter.

### 2. A target walking at 14.5 m/s (432 salvos)

A Jenner and a Timber Wolf walking through the range's point at the
trigger, facing their way; locked, the pilot holds the crosshair on the
target (the lock's cone asks it); dumbfired, on it or on its lead point.

| Preset | Launcher | Course | Locked | Dumbfired, crosshair on it | Dumbfired, led |
| --- | --- | --- | ---: | ---: | ---: |
| Classic | LRM 20 | closing | 240 of 240, 65.2 a salvo | 240, 66.8 | 240, 68.7 |
| Classic | LRM 20 | opening | 240, 41.6 | 240, 41.5 | 240, 41.6 |
| Classic | LRM 20 | **crossing** | **0 of 240, 0.0** | 0, 0.0 | 228, 46.5 |
| Classic | LRM 10 | crossing | **0 of 120, 0.0** | 0, 0.0 | 118, 43.4 |
| Enhanced | LRM 20 | closing | 240, 65.5 | 240, 65.4 | 240, 65.5 |
| Enhanced | LRM 20 | opening | 240, 44.5 | 240, 44.5 | 240, 44.5 |
| Enhanced | LRM 20 | **crossing** | **0 of 240, 0.0** | 0, 0.0 | 211, 44.8 |
| Enhanced | LRM 10 | crossing | **0 of 120, 0.0** | 0, 0.0 | 107, 42.6 |

Every lock was made at the trigger (12 of 12 salvos a cell: two weights,
three ranges, two lines). Crossing, the locked missiles pass behind the
target and end on their lives (Classic's crawl, the seeker braking a
missile it cannot turn; Enhanced's let-go, ADR 0163) or on scenery beyond.

### 3. Where a dumbfired salvo bursts (960 salvos)

On a standing target, dumbfired with the crosshair on its body origin
(section 1's), on its feet, and on the ground 5 and 10 m short of it. A
salvo that bursts partly on the target and partly on the ground beside it
is spread over more than one of the spawner's 5-m crowds, so more of its
bursts are placed, and those within reach splash the target too:

| Classic, LRM 20, a light Mech | 200 m | 400 m | 600 m |
| --- | ---: | ---: | ---: |
| locked (any aim), or dumbfired on the body | 42.2 | 42.2 | 42.2 |
| dumbfired on the feet | 43.3 | 38.6 | 28.9 |
| dumbfired 5 m short | 49.2 | 35.6 | 31.7 |
| dumbfired 10 m short | 51.7 | 31.1 | 26.3 |

At 200 m a salvo that half hits does up to a fifth more than one that all
hits; beyond, the misses cost more than the extra bursts give. A second,
smaller reason a dumbfired salvo can look the better one up close; it
does not reverse the comparison at range.

### 4. Course and speed (1,920 salvos)

A Jenner and a Timber Wolf, an LRM 20 and an LRM 10, 200, 400 and 600 m,
two lines: 360 missiles a cell. The course is the target's angle off the
line toward the shooter (0, straight at him; 90, square across). **The
share of a locked salvo's missiles that land:**

| Course | 3.6 m/s | 7.2 m/s | 14.5 m/s | 21.7 m/s |
| --- | --- | --- | --- | --- |
| 0 | 100 / 100 | 100 / 100 | 100 / 100 | 100 / 100 |
| 30 | 100 / 100 | 100 / 100 | 100 / 100 | 17 / 17 |
| 45 | 100 / 100 | 100 / 100 | 50 / 53 | 0 / 0 |
| 60 | 100 / 100 | 100 / 100 | 17 / 3 | 0 / 0 |
| 90 | 100 / 100 | 100 / 62 | 0 / 0 | 0 / 0 |

(Classic / Enhanced, per cent.) **It goes by the speed across the line**:
every missile lands up to about 7 m/s of it (14.5 m/s at 30 degrees is
7.3), about half at 10 m/s (14.5 at 45), a sixth at 11 to 13, and none from
14.5. The dumbfired salvo led onto the same targets lands 95 to 100 per
cent in Classic and 71 to 100 in Enhanced (the least, square across at 21.7
m/s). Section 2's walker, 14.5 m/s, is the crossing speed of missile-hang's
census (8 units a tick, ADR 0163).

## The splash

The missile impact's effect (index 3, `mercs_sim::effects::TABLE`) sweeps
everything within its model's reach (5.64 m) plus the target's collision
radius (5.45 m on the Timber Wolf to 8.1 m on the Atlas) of the target's body origin: 1/256 a tick in 7.5
shares for its 253 ticks, **7.41 points a burst** on a Mech that stays in
reach, against the missile's 1 point of hit. The spawner refuses a fourth
live effect of an index within 5 m of a point (`CROWD_LIMIT`, `0x10012218`),
so a salvo's bursts on one standing Mech are as many as can be live at once
there: an LRM 20's twenty missiles 11 ticks apart place 3 (the first three;
the rest arrive while those live), so **22.24** points of splash; an LRM
10's ten 45 ticks apart place 6, **44.47**. On a walking target the bursts
stay where they went up (effect 3 does not ride its Mech), so they crowd
less and reach the Mech for less time: 65 a closing LRM 20 salvo, 42 an
opening one. Both builds' rule, both presets (the single-player bypass
byte); the figures are the recovery's.

## Options for the owner

1. **Keep the original's seeker** (no rule). LRMs hit what stands, walks
   straight at you or away; a strafing Mech is a target for a led
   dumbfire. The AI's LRMs at a strafing player miss the same way.
2. **Lead the target, Enhanced** (`RULE` 100): the seeker steers at where
   its target will be when the missile gets there (its position plus its
   velocity times the distance over the missile's speed), the pull and
   the let-go unchanged. The smallest change that lets a lock hit a
   crossing walker; every guided shot takes it, the AI's at the player
   too. Classic keeps the original's.
3. **A stronger pull, Enhanced** (`RULE` 100): the seeker's acceleration
   times a gain. One constant, but pure pursuit still lags, and the
   stronger braking slows a missile that turns.
4. **Proportional navigation, Enhanced** (`RULE` 100): the textbook seeker.
   The best hit rate and the largest departure from the original's feel.

**Recommendation: option 2**, measured with this harness before and after
(section 4's sweep as the yardstick), then flown. With it the lock would be
worth having against a strafing Mech, which is what a pilot expects of it,
and item 14's LRM figures should be set after it lands, since it changes
how much of an LRM's damage arrives.

**The owner's answer** (2026-11-13, through the orchestrator): "Enhanced
leads the target (Recommended)": option 2, every guided shot, the AI's at
him too, Classic keeping the original's seeker; measured before and after
with the same harness, then flown; item 14's LRM numbers set after it.

## The lead, built (`RULE` 100)

**The rule** (`mercs_sim::missile_lead`, Enhanced only). Where the seeker
takes the point it steers at (`projectiles::steer`: the column's
`MissileAim`, the hit sphere's centre under Enhanced, the body origin under
the original's aim), a target that is an actor is **led**: the point moves
on by the actor's velocity times the missile's time to go, every update.
The velocity is the actor's integration's (`MissionRuntime::seek_velocity`:
a pilot's or an AI actor's Mech, vehicle or craft; the triple the AI's own
lead `0x10005CAA` and the HUD's lead marker read). The time to go is the
range to the point over the closing speed (the missile's velocity less the
target's, along the line between them), or over the missile's own speed
where it is not closing, and never more than the ticks it has left. One
pass, no iteration; refreshed each update, it converges as the missile
closes. **Unchanged**: the pull (`projectiles::seek`), the let-go (ADR
0163) and the arrival, which see the led point; a static, a thrown part and
a dead target, steered at where they are; a target standing still, steered
at its own point to the bit (`a_still_target_is_its_own_point`). Every
shot that carries a target takes it: the player's, an AI's, another
pilot's; a net game's client leads another's drawn missile by the velocity
it poses its target with (`net_shots`).

**Its plumbing** (memory `departures-live-above-the-recovery`): the
recovered `seek` and `guide` are untouched; `ProjectilePool::update_led`
is `update_seen` with a velocity lookup, and `update_seen` leads nothing,
so every harness and the soak fly the pursuit. `Rules::missile_lead`
(`Pursuit` in Classic's column, `Lead` in Enhanced's), one byte at ruleset
version 100 after 99's: a career saved before it takes its column's, a
recording made before it replays the pursuit (the 11 replays and the soak
unchanged). `MERCS_MISSILE_LEAD=pursuit|original|classic|off` or
`lead|led|on`; the review launcher's Classic block sets it; the options
page's *Combat* row "Locked missiles lead their target"
(`Shell::set_missile_lead`). ADR 0019's version 100.

### Before and after, with the same harness

Every test flew three columns: **Classic** (the control, the original's
pursuit), **Enhanced with the lead off** (`MERCS_MISSILE_LEAD=pursuit`,
the column before the rule) and **Enhanced** (the lead). One change to
the harness came with the rule: the target, pinned every tick, now has its
velocity set to the harness's drift (zero standing), since the lead reads
it; its own drive moved it off that by at most 0.16 units a tick within a
step under Enhanced (2 per cent of a 14.5 m/s walk; `velocity_error`). The
change moved one of Classic's dumbfired cells on a standing target (a heavy
Mech side-on at 200 m, 42.24 to 40.38 a salvo, one burst fewer placed) and
Classic's walking totals by a few points, as the target now stands where
its drift puts it within each step; Enhanced with the lead off repeats
section 2's locked Enhanced figures, and its led dumbfire within a few
missiles. Logs: `<lane-scratch>\weapons\rule100\`.

**A standing target** (section 1's 1,536 salvos a column): unchanged in
both Enhanced columns, every missile landed, the LRM 20's locked salvo
42.24 points and the LRM 10's 54.47, as dumbfired; Classic the same but
for the cell above (its dumbfired LRM 20, 42.20). Section 3's aim points
(960 salvos a column) agree: the locked LRM 20 salvo 42.24 in all three
columns; the dumbfired rows are unguided and take no lead.

**Walking at 14.5 m/s** (section 2's 432 salvos a column; missiles landed,
points a salvo):

| Launcher | Course | Classic, locked | Enhanced, pursuit, locked | **Enhanced, lead, locked** | Enhanced, led dumbfire |
| --- | --- | ---: | ---: | ---: | ---: |
| LRM 20 | closing | 240 of 240, 68.3 | 240, 65.5 | 240, 65.5 | 240, 65.5 |
| LRM 20 | opening | 240, 41.5 | 240, 44.5 | 240, 44.5 | 240, 44.5 |
| LRM 20 | **crossing** | 0 of 240 | 0 of 240 | **240 of 240, 48.9** | 216, 46.0 |
| LRM 10 | closing | 120 of 120, 70.9 | 120, 66.9 | 120, 66.9 | 120, 66.9 |
| LRM 10 | opening | 120, 36.8 | 120, 40.6 | 120, 40.6 | 120, 40.6 |
| LRM 10 | **crossing** | 0 of 120 | 0 of 120 | **120 of 120, 45.6** | 108, 42.5 |

Closing and opening, the lead changes nothing a pilot could count. The
led dumbfire is unguided and takes no lead, yet it lands 216 against 212
(and 108 against 105) between the two Enhanced columns: the salvos of a
cell follow each other, and the target's AI carries what the locked salvo
before did to it into the next, so the isolation between modes is close,
not exact.

**Course and speed** (section 4's sweep, 1,920 salvos a column; per cent of
a locked salvo's missiles that land, Classic / Enhanced pursuit /
**Enhanced lead**):

| Course | 3.6 m/s | 7.2 m/s | 14.5 m/s | 21.7 m/s |
| --- | --- | --- | --- | --- |
| 0 | 100 / 100 / **100** | 100 / 100 / **100** | 100 / 100 / **100** | 100 / 100 / **100** |
| 30 | 100 / 100 / **100** | 100 / 100 / **100** | 100 / 100 / **100** | 25 / 25 / **100** |
| 45 | 100 / 100 / **100** | 100 / 100 / **100** | 52 / 54 / **100** | 0 / 0 / **100** |
| 60 | 100 / 100 / **100** | 100 / 100 / **100** | 17 / 3 / **100** | 0 / 0 / **100** |
| 90 | 100 / 100 / **100** | 100 / 61 / **100** | 0 / 0 / **100** | 0 / 0 / **100** |

Over the salvos fired locked. At 21.7 m/s on courses 0 to 45 degrees, the 8
salvos of 24 at 600 m fired unlocked in every column (the target walked in
from 650 to 700 m, past the lock's reach, and the dwell was not done at
the trigger) and are left out; with them those cells read 17 / 17 / 67 at
30 degrees and 0 / 0 / 67 at 45. **The lead lands every locked missile in
every cell, 200 to 600 m, a light and a heavy target.** The led dumbfire
onto the same targets lands as before: 94 to 100 per cent in Classic, 70
to 100 in both Enhanced columns (the least square across at 21.7 m/s).

**Not measured here**: an AI's guided shots at the player, which take the
same seeker (the harness's shooter is the player); the Streaks, NARCs,
torpedoes and Arrow IVs, which share it; a target that turns or stops in
the missile's flight (the lead is refreshed every update, so it follows,
but a juke late in the flight can still beat it). For the flight.

## Consequences

- Under Enhanced a lock is worth having against a Mech that strafes: a
  locked LRM salvo crossing at 14.5 m/s does 48.9 (LRM 20) and 45.6 (LRM
  10) a salvo where it did nothing; the AI's locked missiles at a strafing
  player land the same way, so Enhanced's fights against missile boats get
  harder for him. Classic's seeker, and every recording made before `RULE`
  100, are the original's.
- `mercs-session` gains its first integration test target,
  `tests/locked_lrms.rs` (archive, ignored); the fast archive suite reaches
  it through `mercs-session`. It flies three columns since `RULE` 100.
- Item 14's proposal (`docs/BALANCE_PROPOSAL_RANGE.md`) takes the splash
  into an LRM's damage, and the crowd cap into its cycle, and sets the LRM
  numbers against the led figures above.

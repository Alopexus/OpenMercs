# The missiles' aim: the three rules compared (wave 5, MC7)

For the owner's decision on M6's question (2026-10-15: "Leaning towards
original's as M6 built it, but I'd like a proper comparison breakdown first
before deciding"). No rule or default was changed to make it.

## In short

**In an ordinary fight the three rules land the same.** On level ground,
every guided missile fired at a Mech of any weight, from any side, at any
range, struck under all three rules and both presets (LRM 20 at 200 to
600 m: 4,800 of 4,800 per rule and preset; Streaks at 90 to 260 m: all of them), and the
AI's missiles at your Catapult struck every time under all three too. The
rules part company in four places only. **The lofted shot** over a crest at
middle tilts (20 to 30 degrees of torso pitch) against light Mechs: under the
original's aim a third to two fifths of those missiles overshoot and hover in
the air above the target for about two seconds until they burn out, where
the sphere's centre puts all of them on the target; against a low hover hull
(the Pegasus) it is the other way round. **Sloped ground**: with the target
well above or below you, about 3 per cent of LRMs and 1 per cent of Streaks
burst harmlessly on medium Mechs under the original's rule (the dud), where
the striking arrival and the sphere's centre deliver all of them.
**Buildings**: the original steers at a building's own origin, often its foot,
and lands a third of a salvo where the sphere's centre lands two thirds to
all of it. **The original game itself**, which moved its missiles in steps of
two or three ticks a frame, would have let more shots arrive (and burst for
nothing) than this project's one-tick step does: a fifth of LRMs at a
Hunchback in a pool-only test. The numbers favour the sphere's centre for
how a pilot expects missiles to behave, and the striking arrival as the
smallest change that keeps the original's aim and removes its dud; only the
original's rule as built keeps both of the original's oddities.

## The rules

| Name here | Lever | What a guided missile steers at | What happens within 1 m of that point |
| --- | --- | --- | --- |
| **original** (today's default, RULE 25 placeholder) | `-MissileAim original` | the target's body origin (about its hips) | it bursts there and **delivers nothing** to a Mech (the original's dud); a building is struck |
| **strike** | `-MissileAim strike` | the body origin | it strikes the Mech |
| **sphere** (the earlier rule) | `-MissileAim sphere` | the centre of the target's hit sphere | nothing special: it is struck when it meets the box |
| **8-bit** (measured only, no lever) | none | the body origin, under the 8-bit build's steering law | as the original's |

**The 8-bit build's rule**, read in its own code (`0x1000C370`, and its
normaliser `0x100348D0`): the same aim and the same dud as the 16-bit
original, but it measures every length with an estimate (the largest axis
plus a quarter of the other two, up to 13 per cent short) instead of a square
root, and it has **no** near-range easing (the 16-bit build's 0.95 inside
30 m). It was flown here through a test-only switch on the projectile pool;
its 16.16 fixed-point rounding is not reproduced.

## How it was measured

`mercs-app`'s `missile_aim_comparison` tests, on `sig2scn1` at ground
detail 20 (recipe 4, as you fly), under the Classic and Enhanced simulation
columns. The shooter and the target are pinned every tick, every other
actor is disarmed and moved out of the way, the target's armour is made too
thick to break, and **every salvo starts from the same random state**, so one
rule's different outcome cannot change the next salvo. Counted per missile:

- **struck**: on the target (an arrival that struck included);
- **dud**: an arrival that delivered nothing (the original's rule);
- **hover**: missiles that flew slower than 10 units a tick (a tenth of an
  LRM's speed); a hovering missile always burns out;
- **crest**: into the relief; **expired**: ran out of time;
- **damage a salvo**: points taken off the target.

Targets: a light Mech (Jenner, 35 t), a medium (Hunchback, 50 t), a heavy
(Timber Wolf, 75 t), an assault (Atlas, 100 t), the map's own Pegasus (35 t,
a long low hover hull, the one M6's duds were counted on) and, for the lofted
shot, the map's own Kit Fox (30 t). Four facings each (front, right, rear,
left). Every number is reproducible with the command at the end; the full
tables (1,335 lines) are `tables-final.md` in the share folder below.

**A control**: the plain SRM 6 is unguided, so no rule can touch it. Across
the rules it varies by up to 23 missiles in 1,440 (87 to 88 per cent): that is
the noise floor of these counts.

## The cases

### 1. LRMs and Streaks in the open, level ground

Two lines from different spots, four facings, two random states: 4,800 LRMs,
1,440 Streak 6, 480 Streak 2 per rule and preset.

| Rule | Preset | LRM 20, 200-600 m | Streak 6, 90-260 m | Streak 2, 90-260 m | Dud | Hover | Damage a salvo (LRM) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| original | Classic | 100% | 100% | 100% | 0 | 0 | 20.0 |
| original | Enhanced | 100% | 100% | 100% | 0 | 0 | 20.0 |
| strike | Classic | 100% | 100% | 100% | 0 | 0 | 20.0 |
| strike | Enhanced | 100% | 100% | 100% | 0 | 0 | 20.0 |
| sphere | Classic | 100% | 100% | 100% | 0 | 0 | 20.0 |
| sphere | Enhanced | 100% | 100% | 100% | 0 | 0 | 20.0 |
| 8-bit | Classic | 100% | 100% | 100% | 0 | 0 | 20.0 |
| 8-bit | Enhanced | 100% | 100% | 100% | 0 | 0 | 20.0 |

The same at every weight, range and facing. No missile arrived.

### 2. The same on sloped ground

Two lines on which the target stands between 17 and 184 m above you at one
range or more; the torso tilted onto the target, as you would to hold the
lock. One random state: 2,400 LRMs and 720 Streak 6 per rule and preset.

| Rule | Preset | LRM struck | LRM dud | LRM missed | Streak 6 struck | Streak 6 dud | Damage a salvo (LRM) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| original | Classic | 2,347 (97.8%) | 15 | 38 | 714 | 6 | 19.6 |
| original | Enhanced | 2,344 (97.7%) | 17 | 39 | 712 | 8 | 19.5 |
| strike | Classic | 2,400 (100%) | 0 | 0 | 720 | 0 | 20.0 |
| strike | Enhanced | 2,400 (100%) | 0 | 0 | 720 | 0 | 20.0 |
| sphere | Classic | 2,400 (100%) | 0 | 0 | 720 | 0 | 20.0 |
| sphere | Enhanced | 2,400 (100%) | 0 | 0 | 720 | 0 | 20.0 |
| 8-bit | Classic | 2,343 (97.6%) | 57 | 0 | 709 | 11 | 19.5 |
| 8-bit | Enhanced | 2,343 (97.6%) | 57 | 0 | 711 | 9 | 19.5 |

Where it bites: the duds are all on the Hunchback (medium), and the misses
are all on the Pegasus (the original's aim point, 2.3 m over the ground and
under a metre above the bottom of its hull's box, puts 25 LRMs into the
ground beside it and lets 13 fly past). The light,
heavy and assault Mechs took every missile under every rule. No hover.

### 3. The lofted shot over the crests

F6's eight crest spots (264 to 432 m) for each target, an LRM 20 salvo at
each tilt. **With a NARC beacon**: the target behind the crest from the
start, the torso tilted before the trigger. **Without**: the lock earned in
the open, the target behind the crest as the salvo leaves, the torso tilted
from the trigger (your "lock first, then as you launch, aim your mech's
torso upwards aggressively"). The tilt is the controller's: 40 is 20 degrees
of torso pitch, 90 is 45. All six targets together (960 missiles, 48 salvos
a cell):

**With a beacon** (struck of 960; hovering salvos, the longest hover):

| Rule | Preset | Level | 20 | 40 | 60 | 90 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| original | Classic | 60 | 960 | 787, 7 salvos hover, 2.2 s | 794, 7, 2.1 s | 960 |
| original | Enhanced | 20 | 960 | 782, 7, 2.2 s | 813, 5, 2.0 s | 960 |
| strike | Classic | 60 | 960 | 786, 7, 2.2 s | 790, 6, 2.1 s | 960 |
| strike | Enhanced | 20 | 960 | 780, 7, 2.2 s | 812, 6, 2.0 s | 960 |
| sphere | Classic | 40 | 920 | 860, none | 897, none | 960 |
| sphere | Enhanced | 16 | 920 | 860, none | 899, none | 960 |
| 8-bit | Classic | 60 | 960 | 777, 8, 2.2 s | 801, 4, 2.1 s | 960 |
| 8-bit | Enhanced | 20 | 960 | 774, 8, 2.2 s | 846, 1, 1.8 s | 960 |

**Without a beacon** (struck of 680: 560 of the 1,920 salvos never earned a
lock in the open, flew unguided under every rule and are left out):

| Rule | Preset | Level | 20 | 40 | 60 | 90 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| original | Classic | 60 | 577 | 584, 5 salvos hover | 550, 7 | 647, 7 |
| original | Enhanced | 20 | 602 | 578, 6 | 572, 7 | 654, 6 |
| strike | Classic | 60 | 573 | 586, 5 | 550, 7 | 647, 6 |
| strike | Enhanced | 20 | 603 | 578, 5 | 570, 6 | 654, 6 |
| sphere | Classic | 40 | 568 | 617, none | 628, none | 674, none |
| sphere | Enhanced | 13 | 594 | 625, none | 645, none | 674, none |
| 8-bit | Classic | 60 | 580 | 575, 5 | 546, 7 | 653, 6 |
| 8-bit | Enhanced | 20 | 604 | 570, 6 | 560, 6 | 655, 6 |

**By target, with a beacon, tilt 40 and 60** (struck of 160):

| Target | original | strike | sphere | 8-bit |
| --- | --- | --- | --- | --- |
| Kit Fox, 30 t (the map's) | 100 and 133-140 (3 salvos hover) | the same | **160 and 160** | 100 and 100-106 |
| Jenner, 35 t (light) | 94-98 and 92-95 (3 to 4 salvos hover) | the same | **160 and 160** | 72-74 and 81-100 |
| Hunchback, 50 t | 160 and 129-138 (the rest into the crest) | the same | **160 and 160** | 160 and 160 |
| Timber Wolf, 75 t | 160 and 160 | 160 and 160 | 160 and 160 | 160 and 160 |
| Atlas, 100 t | 160 and 160 | 160 and 160 | 160 and 160 | 160 and 160 |
| Pegasus, 35 t (low hull) | 108 and 120 | the same | **60 and 97-99** (into the crest) | 122 and 140-160 |

Level, every rule puts most of the salvo into the crest (it is a crest);
flat out at 90, every rule strikes. The hover is a whole salvo at once: a
salvo aimed at the low body origin passes a few metres over the target,
turns round, loses its speed in the turn and is left crawling at about a
unit a tick, metres above the target, until its 724 ticks run out. **It is
not only the 16-bit build's near-range easing**: the 8-bit law, which has
none, hovers as often (a test in `mercs-sim` shows why: the steering only
ever turns a missile, so one that turns round has nothing left to speed it
up again).

### 4. Vehicles and buildings

**Why M6's vehicle took no lock: the map's two turrets are dead from the
first tick.** Not a harness gap and not the lock's rule: `sig2scn1`'s two
Clan turrets (`TURRETB`) carry a loadout with no armour and no structure in
both side torsos and both legs, and this project's sweep that settles every
section at zero (`MissionRuntime::settle_every_mech`) reads the two empty
legs as lost legs and destroys each turret at tick 1, before a shot is
fired. A destroyed actor is refused by the lock's validator. Your own
self-tests on `sig2scn1` report it ("2 destroyed", "AI 9 destroyed, credited
to nobody" at tick 1). The same chassis with an armoured loadout, on
`mcc2scn1` and `iva1scn1`, lives. Whether the original destroys these
turrets at spawn was not read: see the questions.

Live vehicles, LRM 20 at 200, 400 and 600 m, four facings, both presets:

| Target | original | strike | sphere | 8-bit |
| --- | --- | --- | --- | --- |
| LBT tank, `bet2scn1` (class 4) | 100% | 100% | 100% | 100% |
| Turret, `mcc2scn1` (class 3, alive) | 100% | 100% | 100% | 100% |
| Turret, `iva1scn1` (class 3, alive) | 100% | 100% | 100% | 100% |

**Buildings** (`sig2scn1`'s three destructible buildings at least 5 m tall
that the search found in the open, one LRM 20 salvo each; struck read off the building's own hit points):

| Rule | Preset | 200 m struck | 400 m struck | Damage a salvo |
| --- | --- | ---: | ---: | ---: |
| original | both | 20 of 60 (33%) | 20 of 60 | 6.7 |
| strike | both | 20 of 60 | 20 of 60 | 6.7 |
| sphere | both | **60 of 60** | 40 of 60 | 20.0 / 13.3 |
| 8-bit | both | 20 of 60 | 20 of 60 | 6.7 |

The original steers at a building's own position, which for these is a
corner of their footprint at ground level, so most of the salvo goes into the
ground or a neighbouring part at the foot. A building has no dud (the
arrival strikes a static), so original and strike are the same here.

### 5. The AI's missiles at you

One hostile (the map's Kit Fox) armed with an LRM 20 or a Streak 6, pinned in
the open at 150 to 300 m and firing as its own rules decide for ten minutes;
your Catapult idle and too thickly armoured to break. Once with the lock as
its pilot rolls it and once with a made lock held, so every guided cycle
carries you. **The AI decides when to fire**, so the salvo counts differ
between the rules (one landed shot changes the random stream); read the
shares.

| Rule | Preset | LRM 20, 200 m | LRM 20, 300 m | Streak 6, 150 m | Dud | Hover |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| original | both | 340 of 340 | 260 of 261 | 294 of 294 | 0 | 0 |
| strike | both | 320 of 320 | 421 of 420 | 198 of 198 | 0 | 0 |
| sphere | both | 460 of 460 | 400 of 400 | 276 of 276 | 0 | 0 |
| 8-bit | both | 260 of 260 | 340 of 340 | 240 of 240 | 0 | 0 |

(Both lock modes summed. One missile in flight across the window's edge
makes 421 of 420 and 260 of 261.) **The rule does not change what the AI
lands on you** in the open. The AI does not fire the lofted shot.

### 6. The original game's own step (the 8-bit build too)

This project moves a missile one tick an update; the original moved it once a
frame by the frame's ticks (your captures average 2.3 to 2.7). A bigger step
lets more shots end a move within the metre before their path is tested, so
more arrive. Measured on the projectile pool alone (each target's own box and
body origin, 24 bearings, LRMs level from 200 to 600 m and lofted 20 to 45
degrees from 300 m, Streaks level from 90 to 260 m, aimed at the box's
centre), arrivals of all missiles:

| Target | Law | LRM, 1 tick | LRM, 2.5 ticks | Streak, 1 tick | Streak, 2.5 ticks |
| --- | --- | ---: | ---: | ---: | ---: |
| Jenner (light) | 16-bit | 0 of 576 | 60 (10%) | 0 of 288 | 0 |
| Jenner (light) | 8-bit | 0 | 4 | 0 | 4 |
| Hunchback (medium) | 16-bit | 0 | **120 (21%)** | 24 (8%) | **36 (13%)** |
| Hunchback (medium) | 8-bit | 60 (10%) | **108 (19%)** | 20 (7%) | **48 (17%)** |
| Timber Wolf (heavy) | both | 0 | 0 | 0 | 0 |
| Atlas (assault) | both | 0 | 60 (10%) | 0 | 0 (16-bit), 8 (8-bit) |
| Pegasus | both | 0 | 0 | 0 | 0 |

Under the original's rule every one of those arrivals is a dud. So **in the
original game, in both builds, a noticeable share of missiles at some
chassis burst for nothing**; this project, stepping finer, shows fewer of
them under the same rule.

## What each rule feels like in play

- **original**: you will not notice it in most fights. You will notice it
  in two ways. A lofted salvo at a light Mech behind a hill sometimes stops
  dead in the air above it, a cluster of missiles hanging there for two
  seconds and then vanishing. And now and then a missile visibly bursts on a
  Mech and its armour does not change. LRMs at a building land at its foot.
  It is the original game's behaviour, warts included, and the original
  showed the dud more often than this build does.
- **strike**: the same flight paths as the original, so the same hovering
  salvos over the crest and the same misses at a building's foot, but a
  missile that reaches the target always hurts it. No dud.
- **sphere**: missiles go where the target box is. The lofted shot over a
  hill lands on light and medium Mechs every time at 20 to 30 degrees of
  pitch, with no hover; buildings take the whole salvo up close. Its one
  weak spot: a long, low hull (the Pegasus) behind a crest, where the box's
  centre sits so that more of the salvo clips the crest.
- **8-bit**: like the original, with slightly more duds on medium Mechs and
  about as much hovering.

## The options

1. **Keep the original's rule (today's default).** It is the original's, in
   both builds, and it is what a Classic purist gets. It keeps the lofted
   tactic you described in Q15 working at full pitch (45 degrees: every
   missile, every target) but makes it unreliable at middle pitches against
   light Mechs (a third to two fifths of those missiles hover and burn out)
   and keeps the dud. Cost: about 2 per cent of LRMs on sloped ground, a
   third of a lofted salvo now and then, two thirds of a salvo at a building.
2. **The striking arrival, in both presets or in Enhanced only.** Keeps the
   original's aim point and therefore its hover and its building misses, and
   corrects only the dud. The smallest change from the original; it does not
   help the lofted shot.
3. **The sphere's centre, in Enhanced (Classic keeps the original's).** The
   most reliable for the lofted tactic and for buildings, no hover and no
   dud; the only case it does worse is the Pegasus-like low hull behind a
   crest. A departure from the original in both aim and arrival.
4. **The sphere's centre in both presets.** As 3, with Classic losing the
   original's behaviour too.

**What the numbers favour**: for how you described the lofted shot, the
sphere's centre (option 3), because it is the only rule under which a salvo
at 20 to 30 degrees never hovers; with Classic keeping the original's rule
for the purist. If you would rather keep the original's flight paths
everywhere, option 2 removes the part a player can only read as a bug (the
dud) at no other cost.

## The clips

On the share, `<imports-share>/remake/world/mc7/`:

- `clips-lofted-enhanced-1/` and `clips-lofted-classic-1/`: the lofted shot
  at tilt 40 over a crest 324 m out, beaconed, at the map's Kit Fox (the
  spot where the harness counts a hover under the original's aim). The three
  rules side by side: `clip-lofted-side-rules.gif` (from the flank),
  `-cockpit-rules.gif`, `-chase-rules.gif`; each rule's own GIFs and frames
  in its folder. Under original and strike all 20 missiles slow to under a
  unit a tick about 20 m from the Kit Fox's hips and hang until they burn
  out (the client's log: "20 in flight, slowest 0.0 units a tick"); under
  the sphere the salvo comes down on it.
- `clips-streak-open-1/`: a Streak 6 salvo at the map's Pegasus at 200 m,
  and an LRM 20 salvo at the nearest hostile 400 m out, in the open, the
  three rules side by side. They look the same under all three rules, as
  the tables say for level ground; a dud on level ground did not occur to
  film (it needs the target well above or below you, case 2).

## To reproduce

```text
MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration \
    missile_aim_comparison:: -- --ignored --nocapture --test-threads=1 > comparison.log
python tools/world-review/missile_aim_tables.py comparison.log > tables.md
python -I tools/world-review/missile_clips.py --client <exe> --archive <MW2.PRJ> \
    --mech-root assets/remake --world-roots <packages> --output <fresh folder> \
    --cases lofted --spot lofted=28284,28284,180,324 \
    --extra MERCS_SELFTEST_MISSILE_CLIP_TARGET=30
```

The whole set takes about an hour on this machine (the level
ground case is most of it).

# ADR 0176: Enhanced's weapons rebalanced, record by record

- Status: **Built**, 2026-11-07, unflown; `RULE` version 96 (a value of
  81's weapon pace byte, 2; no byte appended). **An Enhanced departure** in
  the rules group of [ADR 0019](0019-the-ruleset-switch.md), over
  [ADR 0105](0105-enhanced-retimes-gauss-ppc-and-autocannons.md)'s
  retiming; Classic keeps every weapon record as recovered. **Amended**
  2026-11-07 (round eleven's lane balance2): *The other weapons*, the
  second proposal's 29 rows under the same `RULE` 96 value, unreleased.
- The owner's decisions: he approved `docs/BALANCE_PROPOSAL_BALLISTICS.md`
  ("your proposal looks solid to me", 2026-11-06) and
  `docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`, then (2026-11-07) "fold the
  docs/BALANCE_PROPOSAL_BALLISTICS.md, then
  docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md changes into this next round".
  Enhanced only.

## Context

ADR 0105 gave the autocannons MechWarrior 5's tier-1 cycles and kept their
damage, so every calibre does about the same damage a second and a heavier
gun buys nothing for its weight; the Gauss rifle is offered to the AI at
1,820 m where its slug dies at 967 m; and one critical hit on a Gauss bin
kills the Mech that carries it. The two proposals set the numbers; this
ADR is how they are laid over the records.

## Decision

**A third pace, not a changed one.** `WeaponPace::Rebalanced` (in
`mercs_sim::weapons` and `mercs_campaign::ruleset`) is everything
`Retimed` does, then each record's row of one table,
`mercs_sim::weapons::REBALANCED`, laid over the retimed class. Enhanced's
column moves to it under `RULE` 96. `Retimed` stays as it was, so a
recording made at 81 to 95 replays as flown, and it is the balance pass's
control.

**The table is keyed by catalog index**, with the record's name beside it
(a test holds the two together and refuses a second row for a record).
A row says what it changes over the retimed class: the round's damage,
the cycle **first round to first round** (`WeaponClass::period_ticks`,
the recycle plus one cadence a projectile; the recycle takes the cycle
less the salvo's cadences, so a salvo keeps its count and ripple), the
heat of a shot, the offered range made the reach, and whether the
record's ammunition is inert. A row is found by the mount's `catalog_index`, so no
row depends on a value another row changes, and a class built by hand (no
index) takes none. `weapons::paced(class, catalog_index, pace)` now takes
the index; every caller has it (`MechState::set_weapon_pace`, the debris
review's shot, the ammunition explosion).

**The ballistics** (`docs/BALANCE_PROPOSAL_BALLISTICS.md`):

1. Every AC/10 (`AC10`, `LBAC10`, `cLBAC10`, `cuAC10`) at **15** a round
   and every AC/20 (`AC20`, `cLBAC20`, `cuAC20`) at **28**; their retimed
   cycles (3.00 and 4.80 s) kept. The AC/2s and AC/5s keep 2 and 5 and
   take no row.
2. The Gauss rifles (`GAUSS`, `cGAUSS`) are **offered to their reach**:
   `maximum_range_units` becomes the retimed class's speed times lifetime,
   450 x 215 = 96,750 units (967 m), where the records offer 182,000. The
   AI's selection, the alpha strike, the lock and the HUD's band read it.
3. **Gauss ammunition is inert**: a critical hit on a bin with rounds
   empties it and does nothing else (no damage, no effect 7, no
   destruction, no ejection); the player is still told (the critical cue,
   the palette dip and `0xCD`), since he lost the rounds. The step's
   report counts it as `inert_ammunition_lost`, not as an explosion. **The
   heat override's walk passes an inert bin**: it cannot cook off, so the
   episode goes on to the next live bin or to the dry arm (a judgement the
   proposal did not make; see *Consequences*).
4. **A cook-off takes the paced damage a round**: an AC/20 bin's rounds
   take 28 each under the balance pass. Under the other paces the paced
   damage is the record's, so nothing moves there.

**The other weapons** (`docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`; the
owner chose the machine gun's 0.5 on 0.33 s and the Clan ER PPC's 22.5):

5. **Every missile launcher at MechWarrior 5's tier-1 cycle for its
   size**: the eight LRMs at 4.0 s (724 ticks), the SRM 4s and 6s and the
   Clan Streak 4 and 6 at 3.4 s (615; MW5 lists no Streak 4 or 6), the
   SRM 2s at 2.8 s (507) and the Streak 2s at 2.4 s (434). Each keeps its
   missiles, their cadence, damage and heat; an LRM 20's recycle is 504
   (2,534 recovered), so twenty missiles 11 ticks apart then 504 ticks
   make 724. The infernos (no damage) take no row.
6. **The LRMs take tabletop's heat a salvo**, spread over the missiles:
   0.4 a missile for the LRM 5 and 10 (2 and 4 a salvo), 1/3 for the LRM
   15 (5) and 0.3 for the LRM 20 (6), where the records carry none.
7. **The machine guns** (`MGun`, `cMGun`): 0.5 a round on a 60-tick
   cycle (recycle 49, cadence 11), 1.51 a second where the records do
   8.23; a ton of rounds then lasts 66 s and holds 100 damage. A bin
   cooks off at 0.5 a round (the paced damage, as above).
8. **The six pulse lasers**: MechWarrior 5's tier-1 ratio to the standard
   laser of the size on this game's standard laser, small 1.17 s (211),
   medium 1.29 s (234), large 1.39 s (251), the Clan ones the Inner
   Sphere's; two pulses, cadence, damage and heat kept.
9. **The PPCs**: the PPC and ER PPC at **15** a bolt, the Clan ER PPC at
   **22.5**; the retimed bolt, the 2.62 s cycle, the heat and the 3.5
   heat a bolt puts into the target kept.

**The Gauss strike is keyed on the weapon's type.** The client chose a
Gauss slug's strike (`debris.rs`, `is_gauss`) by a round doing exactly 15,
which an AC/10 now does. It reads the impact's `weapon_type` (7) instead,
which `mercs_sim::projectiles::Impact` already carries from the
projectile, as the hit chunks' `Class::of` does. Every other site that
classes a weapon by its damage was read (see *Evidence*); none needs the
type, and the wire is unchanged (protocol 22): a net shot's damage and
type come from the client's own copy of the shooter's mount, and a net
impact carries its effect alone.

**The controls**: `MERCS_WEAPON_PACE=retimed` is Enhanced before 96,
`recovered` (or `original`, `classic`, `off`) the records as recovered,
`rebalanced` (or `on`) Enhanced's. Any but the column's makes a flight
Custom.

**The save.** 81's byte takes 2 for the balance pass (as 79's tank drive
took 7, a value with no byte). A career saved before 96 that stored the
retiming, Enhanced's column then and never Classic's, takes the balance
pass (`take_corrections`), so its preset is unchanged; a recording made
before 96 replays as flown. None stored 2 before 96; it is read at any
version from 81.

## Evidence

**The census** (`mercs-app`'s `balance_census`; `cargo test -p mercs-app
--test integration balance_census:: -- --include-ignored --nocapture`
with `MERCS_PRJ`): nine records change from `retimed` under
`rebalanced`, exactly the table's nine rows; every other record is the
retimed class. Under `rebalanced` the AC/10s do 15 every 3.00 s (5.00 a
second, 3.33 retimed), the AC/20s 28 every 4.80 s (5.83, 4.17 retimed),
the Gauss rifles 15 every 4.12 s (3.64, unchanged) offered to 968 m
(1,820 m retimed). The time each of the archive's Mechs that mount an
AC/10, an AC/20 or a Gauss rifle takes to strip a fresh centre torso
with its ballistics alone (every round landing, no heat, ammunition or
misses), against the most spawned light, medium, heavy and assault Mech
(centre torsos of 19, 34, 59 and 69 armour and structure): 68 of 68
matchups as fast or faster than `retimed`; an AC/10 Mech against the
heavy 9.0 s against 15.0 (x0.60), an AC/20 Mech against the assault 9.6
s against 14.4 (x0.67), a Gauss-only Mech unchanged (12.4 s); the
ratios run from x0.60 to x1.00 (x1.00 where the extra damage saves no
shot: two AC/20 rounds strip the medium either way). The records as
recovered (Classic) take 0.2 to 1.9 s with an autocannon alone. The
fight suites fly no flight rules, so they say nothing of this.

**The client** (`--probe debris-review gra1scn1`, one round of the named
weapon at the scene's Catapult 40 m off, Enhanced): an AC/10 under
`rebalanced` strikes for 15, its impact weapon type 5 and class `Ac10`,
and draws the shell fireball (8 throws) as the retimed AC/10 at 10 does;
an AC/20 strikes for 28 and draws the AC/20's fireball; a Gauss rifle
strikes for 15, weapon type 7, and draws the white strike (10 throws:
the strike's extra kick). Under the old key the AC/10's 15 would have
drawn the strike; the rewritten pin test shows the AC/10s at 15 under
`rebalanced` and the strike chosen for the Gauss rifles alone under all
three paces.

**The client, the other weapons**: the same probe under `rebalanced`
fires a PPC for 15 (weapon type 6, effect 6, class `Ppc`) and a Clan ER
PPC for 22.5 (class `Ppc`); the PPC's stills at 0.1 to 0.6 s are
pixel-identical to the retimed PPC's at 10 (the white burst and blue
arcs, not the Gauss strike nor a shell); a machine gun's round strikes
for 0.5, class none, as at 1. The missile clip
(`MERCS_SELFTEST_MISSILE_CLIP=open`, sig2scn1, Enhanced,
`MERCS_SELFTEST_MISSILE_CLIP_SALVOS=6`, the trigger tapped so the LRM 20
fires as soon as it is ready) opens its cycles at the mission's ticks
549, 1271, 1996, 2721, 3443, 4168 and 4893 under `rebalanced` (722 to 725
apart, the frame's steps; 724.0 on average: 4.0 s), twenty missiles a
salvo; under `retimed` at 549 and 3303 (2,754: 15.2 s). Its stills show
a salvo leaving every 4 s and the HUD's heat at 1 to 3 after each;
the player's heat peaks at 3.6 a salvo (its 6 over the salvo's 1.2 s,
less what the Catapult sheds meanwhile) and is gone before the next.

**The tests**: `paced`'s per-record tests (the 14 autocannons, the Gauss's
offered range, the table's indices against its names, `Rebalanced` as
`Retimed` with no row); the inert Gauss bin under `Rebalanced` and its
explosion under `Recovered` and `Retimed`; an AC/20 bin's cook-off at 28
and 20; the heat override passing an inert bin; the save's version 96
(an Enhanced career at 81, 89 and 95 loads the balance pass and its
preset; a recording at 95 replays the retiming); the lever's three words.
The amendment adds one per family (the 18 launchers' recycle, cycle and
heat a salvo, the 2 machine guns, the 6 pulse lasers, the 3 PPCs, each
changing only its fields), the table's 38 names, and every row's cycle
measured in `update_slot`. The 11 replays and the soak (`0x59a0704d2ca632d2`) unchanged.

**The other weapons' census** (the same census at the amendment): 38
records change from `retimed`, exactly the table's 38 rows (the 9
ballistics and the 29). Every figure is the proposal's: an LRM 20 does
5.00 a second (1.31 retimed; its cycle 4.00 s first round to first round
against 15.22), an LRM 5 1.25; an SRM 6 3.53 (1.20), an SRM 2 1.43, a
Streak 2 1.67; a machine gun 1.51 (8.23); a medium pulse laser 9.28
(37.45), the Clan one 10.83 (43.69), a small pulse 5.15 (27.15), a large
pulse 12.98 (19.75), the Clan one 14.42; a PPC and ER PPC 5.73 (3.82),
the Clan ER PPC 8.59 (5.73). Fired without a pause on ten single sinks, a
medium pulse laser reaches 80 heat in 45.3 s (7.0 retimed), a small in
233 s (10.4), a large in 12.8 s (8.2); an SRM 6 now in 202 s and a Streak
2 in 266 s (never before; their heat is the record's, their cycle
faster); an LRM 20 not within 600 s (1.50 heat a second against 1.38).
The time to strip a whole Mech (every section's front armour and
structure: 210 the medium Crab, 321 the heavy Timber Wolf, 359 the
assault Warhawk), one weapon alone: an LRM 20 against the Timber Wolf
9.1 s (31.5 retimed), an SRM 6 15.2 (41.6), a PPC 55.0 (83.8), a medium
pulse laser 33.7 (8.4; 20.4 at the overheat line), a machine gun 212.5
(38.9). Each of the 47 spawnable Mechs that mount a changed record, its
whole loadout, against the four targets: 152 of 188 matchups as fast or
faster cold and 135 at the overheat line; the slower are the pulse-laser
and machine-gun Mechs (the Nova's two Clan medium pulses x1.99 cold,
x1.39 at the line), and some missile Mechs at the line (*Consequences*).
No loadout whose changed records are only missiles and PPCs is slower
cold (asserted).

**The firing loop** (`every_rebalanced_record_fires_on_its_cycle`):
every row's class driven through `update_slot` by a pilot's trigger (held,
let go one update after each cycle) fires each cycle's first round
exactly the row's cycle after the last: 724 ticks for the LRM 20's twenty
missiles, 60 for the machine gun, 234 for the medium pulse's two pulses.

**Sites that class a weapon by its damage**, read for this: the Gauss
strike (`debris.rs`, re-keyed); the shell fireball and the tracer
(`debris.rs`'s `SHELLS`, `bolts.rs`'s `TRACERS`, stepped at 2, 5, 10 and
20: 15 reads as an AC/10 and 28 as an AC/20); the hit chunks, craters and
holes (`debris/chunks.rs`'s `Class::of`, the Gauss by its type, the
autocannons at 10 and 20); a ballistic round's light (`bolts.rs`, at 1.5);
the autocannon's muzzle sparks (`bolts.rs`, a share and a width that grow
with damage: an AC/20's burst is drawn 0.81 of the time rather than 0.65
and 318 units across rather than 270; left, it is the bigger gun). The
target card's band and damage read the shell's weapon table, not the
simulation's, and are unchanged. Nothing in the simulation, the AI or
the server classes a weapon by its damage. A net shot's damage and type
come from the client's own copy of the shooter's mount, and a net impact
carries its effect alone, so the wire is unchanged.

The same sites against the other weapons' figures: a PPC is classed by
its impact (6) alone (`Class::of`), so 15 and 22.5 stay PPCs and never
reach the shell fireball or the Gauss strike (both read impact 11); the
machine gun's 0.5 stays under every step (no tracer light, the smallest
tracer, no muzzle sparks, `Class::of` none, as at 1); the missiles' damage
does not change. The display shake and the PPC's signal loss
(`cockpit_instruments.rs`) are held to one at 20 and 10, which a PPC
already reached, so a 15 or 22.5 bolt shakes and glitches as a 10 did; a
machine gun's round shakes half as much, three times a second. The
palette dip (`PALETTE_DIP_DAMAGE`, over 2) is never reached by a machine
gun either way.

## Consequences

- Fights between autocannon Mechs shorten, toward but well short of
  Classic's; an AI Gauss holds fire past about 970 m; a critical on a
  Gauss bin costs its rounds and nothing else.
- **The inert bin's tells**: the player still hears the critical cue and
  `0xCD` (the ammunition explosion's) and sees the palette dip, as the
  proposal keeps them; if `0xCD` reads as an explosion that did not
  happen, it can be dropped for the critical cue alone.
- **The heat override passes an inert bin** (a judgement the proposal
  left open): a heat episode can't cook off a slug, so a Gauss carrier
  that overheats takes the next live bin's cook-off or the dry arm's
  structure, as a laser boat does, rather than losing its Gauss rounds
  for free. Recorded as a question for the owner.
- A Mech whose weapons are built after the mission starts would take no
  pace; that was so for the retiming and is unchanged (every Mech and
  vehicle is seated before `set_weapon_pace`).
- **The other weapons** (`docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`) add
  their rows to the same table under the same `RULE` 96 value while it
  is unreleased (built: *The other weapons* above).
- **The AI reads the new figures**, as the proposal intends: its heat
  projection reads a shot's heat, so an AI near its limit now holds its
  LRMs (it projects one missile's 0.3 to 0.4, not the salvo's, as it does
  for every multi-shot weapon); its weapon preference reads the recycle
  (ADR 0105), so its faster missiles and slower pulse lasers move its
  choices.
- **The cockpit's HEAT AND WEAPONS page shows the cycle** (amended
  2026-11-08, round twelve's `heat-cycle` lane, on the owner's answer
  "show the cycle"): first round to first round, `WeaponClass::period_ticks`
  (the recycle plus one cadence a projectile), under the column `CYC S`
  (it was `RC S`, the recycle). An LRM 20 reads 4.0 s (724 ticks) where its
  recycle is 2.8 s (504), and it read 14.0 where it fired every 15.2 before
  this pass; a one-round weapon reads its recycle plus its one cadence. The
  figure follows the pace as mounted (recovered, retimed or rebalanced: the
  class the Mech carries). The page is the Enhanced HUD's; Classic's HEAT
  page (`clan_pages`) draws heat only and has no recycle column, so
  nothing changed there. Presentation only.
- **At the overheat line a loadout can slow**: the census's pilot who
  rides the line (a cycle only while heat plus the cycle's stays under 80)
  strips a whole Mech slower with some missile-only loadouts (a JagerMech's
  two LRM 15s and its autocannons 20.9 s against 15.2), because the LRMs'
  new heat takes cycles from the other weapons. Cold, a loadout whose
  changed records are only missiles and PPCs is never slower (a test
  holds it).

# ADR 0071: Enhanced flies the remade Mechs wherever a chassis has a package, and the thermal glow is 1.5

- Status: **Built**, 2026-10-21, wave 5's B13; unflown. The number is a
  placeholder until integration, as is `RULE` version 51 (the branch's 50,
  renumbered at the pick after R10's 50, which appends one byte; 51 appends
  nothing). Both decisions are the owner's: his
  Q13 and Q12 of stage 8.
- **Amends [ADR 0043](0043-remade-mechs.md)'s section 2** ("Enhanced also
  draws the archive's until every chassis has a remade package") and
  **[ADR 0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md)**
  (its *What a player without the launcher gets*, and decision 2.3's
  default glow of 0.6).
- **Amended by [ADR 0083](0083-older-enhanced-careers-take-the-remade-mechs-and-packages-beside-the-exe.md)**
  (B14, a placeholder; the owner's Q22 and Q26 of stage 9): decision 1.2's
  "a career saved before it keeps what it stored" now holds only for a
  presentation that was Custom when saved, since an Enhanced career saved
  at 9 to 50 moves to the remade on load; and *Where packages are found*
  now also looks for `remake` beside the executable, after `MERCS_REMAKE`
  and before the build tree's.

## Context

His Q13 of stage 8 (B12's question): "Enhanced's own stored setting still
says the original Mechs too (written 'until every chassis has a remade
package'); you see the remade Catapult only because the launcher asks for
it. Should Enhanced's column take the remade Mechs wherever a chassis has
one (the original's elsewhere), so a player without the launcher flies
them?" His answer: "yes." Classic keeps the archive's Mechs and cockpit
(his note 4 of stage 7, ADR 0063).

His Q12: "lets set ThermalGlow to 1.5. I tested a few different settings
and liked that the most."

**What selects the Mechs, read before building:**

- `Presentation::mech_models` was `MechModels::Archive` in both columns.
  A flight sets the career's switch from its resolved presentation
  (`remake::set_career_models` in `build_mission`), the shell each frame
  from its career's; `remake::enabled` reads `MERCS_MECHS=remade|archive`
  over it (a restarted flight reads its own ruleset alone,
  `remake::set_lever_resolved`).
- **`MechModels::Remade` already means "the remade where a chassis has a
  package, the archive's elsewhere"**: `remake_mission::Mission::load`
  asks `remake::package` for each chassis of the mission, and a chassis
  with no package directory, or one that fails validation, says why once
  (`remake: <chassis> draws the archive's model: it has no package`) and
  draws the archive's. The software device always draws the archive's. So
  no new value is needed: Enhanced's column takes `Remade`.
- **The cockpit follows the Mechs** (ADR 0063): the remade interior loads
  for a player drawn remade whose package carries `cockpit.glb`
  (`Mission::with_cockpit`). The Catapult's does; the Commando's package
  has none, so a remade Commando flies the archive's cockpit shell with its
  own remade body (ADR 0044); a chassis with no package flies the archive's
  model and cockpit.
- **Where packages are found** (`remake::root`): `MERCS_REMAKE` where it is
  set (the launcher sets it from `-MechRoot`), and otherwise the build
  tree's `assets/remake`, the path `CARGO_MANIFEST_DIR` bakes in at compile
  time. **Nothing looks beside the executable.** So a player who starts a
  build on this machine without the launcher draws the packages committed
  in the tree it was built from: `assets/remake/catapult` (model and
  cockpit) and `assets/remake/commando` (model); every other chassis is
  the archive's. An executable copied away from its tree, its tree gone,
  draws the archive's everywhere (the memory note *a kept exe needs its
  source tree*); a distributed build will need its packages found beside
  it (not built; a question for him).

## 1. Enhanced's column draws the remade Mechs

1. **`Presentation::ENHANCED.mech_models` is `MechModels::Remade`**; Classic's
   stays `Archive`. The Options page's row (*Mechs drawn as the remade
   models where one exists*), the shell's Enhanced preset and a new
   Enhanced career follow it; its note says so.
2. **`RULE` version 51 (a placeholder) appends nothing**: version 9's byte
   keeps its two values, as version 22 moved Classic's column and appended
   nothing. **A career saved before it keeps what it stored** (the
   decision recorded with his answer): an Enhanced career saved at 9 to 50
   stored the archive's, loads with the archive's, and now reads as a
   Custom presentation; the Options row or the Enhanced preset gives it the
   remade. A save older than version 9, which stored nothing, takes its
   preset's column, as every setting a save predates does. **A recording
   made before version 9 replays with the archive's Mechs**, which every
   column drew then (`decode_ruleset`); a later one keeps what it stored.
   The version marks the saves written under the new column, so a later
   correction (say, moving the older Enhanced careers too) can tell them
   apart.
3. **`MERCS_MECHS=remade|archive` still decides a flight where it is set.**
   The review launcher no longer sets it for an Enhanced flight, so its
   flights fly what a player without it flies, and its Catapult check asks
   for the package unless a lever or the Classic block says the archive's;
   the Classic block keeps `MERCS_MECHS=archive`.
4. **The restart** (ADR 0031, `preset_restart`): the two columns now differ,
   so the setting votes for its side and is picked as the others are. A
   restart from a Classic launch into Enhanced draws the remade (Enhanced's
   column, where B12's drew the archive's); a restart as Classic still flies
   the archive's Mechs and cockpit, the rule B12 wrote kept. The tests'
   `LAUNCHER_ENHANCED` mirrors the launcher, without `MERCS_MECHS`.
5. **The look's routing is unchanged.** `Presentation::look_preset` and
   `dressing::classic_look` route the shadows, the world's repairs, the
   dressing and the Classic images; every one of their readers asks only
   whether the look is Classic's, and `classic_look` sets the Mech models
   aside. A launcher flight on the remade Mechs read as Custom before and
   reads as Enhanced now, which no reader tells apart.

## 2. The thermal view's glow is 1.5

`thermal_glass::DEFAULT_GLOW` is 1.5 (from 0.6; inside `GLOW_BOUNDS`, 0 to
4), the strength he chose in the headset. It is read only where the light
amplification falls through the remade cockpit's glass (`Thermal::Glass`,
Enhanced's column); Classic's whole-picture read-back has no glow.
`MERCS_THERMAL_GLOW=<strength>` stays the lever (`0.6` for B12's first
glow, `0` for none).

## Consequences

- Enhanced draws the remade Mechs (and the Catapult's interior) from the
  shell, a new career and a command-line flight with no lever; a mission of
  mixed models is normal while the roster is being remade.
- Self-tests and tests that build an Enhanced flight with no lever on the
  hardware device now draw the remade Mechs; the archive suites, which
  compare whole frames, are the coordinator's at integration.
- An Enhanced career saved before version 51 is a Custom presentation until
  its player turns the row on or chooses Enhanced again.
- Under thermal through the glass the interior glows 2.5 times as strongly
  as B12 built it.

## Related

[ADR 0019](0019-the-ruleset-switch.md) (the presentation group, version
51), [ADR 0043](0043-remade-mechs.md), [ADR
0044](0044-the-pilot-sits-inside-the-remade-mech.md), [ADR
0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md), [ADR
0031](0031-the-mission-menu.md) (the restart), the divergences' *A remade
Mech is drawn in place of the archive's* and *Vision modes*.

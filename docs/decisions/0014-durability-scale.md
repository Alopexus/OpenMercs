# ADR 0014: Every Mech's armour and structure is doubled

- Status: Accepted
- Date: 2026-09-06
- Relates to [ADR 0013](0013-leg-loss-survival-roll.md), which is half the
  reason this one exists.
- Relates to [ADR 0007](0007-classic-numerical-behaviour.md): this is the
  first change that moves **authored data** rather than a rule, and it says so
  loudly for that reason.

## Context

The project owner, after flying the leg rule of ADR 0013:

> it's also making me realize just how much of the jank was holding the
> original game together. The terrible hit registration made fights last long
> enough to be interesting. We'll likely have to double the health value of
> everything (or halve weapon damage across the board) in order to find some
> kind of equilibrium that works now that our hit registration is actually
> reliable and the janky math keeping legs on is fixed.

That is a diagnosis, and the changes behind it are all recorded:

- **The hit volume is the recovered one and the hit resolution follows the
  shot's line**, where it used to resolve from the box's face and record the
  impact at the step's endpoint (project notes). Sweeping the recovered
  box alone took the landing rate from about a half to between a fourteenth and
  a quarter — and then the authored fire origins put it back up, because shots
  had been leaving from a point four metres from the barrel.
- **The muzzles are the authored nodes**, so a shot travels the line the barrel
  does: measured at 18.5% against 7.1% on `bet3scn1`, 30.6% against 16.4% on
  `dou1scn1`.
- **A leg emptied of structure now comes off** for a predictable amount of
  damage, where the module's per-hit draw made it cost about twenty-one hits
  and rewarded rate of fire (ADR 0013).

Each of those is right on its own terms and each shortens a fight. Nothing in
the module is wrong; the numbers were authored against a game that missed more
than this one does.

**PGI reached the same place with MechWarrior Online** and solved it the same
way, doubling the tabletop armour values rather than reworking the weapons.

## Decision

**Every Mech's authored armour and internal structure is multiplied by two at
mission assembly**, and the factor is a setting.

- `mercs_sim::mech::scale_durability` is the multiply. `mercs_sim::
  mission_runtime::StandIns::durability_scale` is the setting, and
  `mercs_assets::mission_runtime` applies it to the built `ChassisSpec` at each
  of the three places a Mech is assembled.
- The client reads **`MERCS_DURABILITY`**: any positive number, `1` for the
  archive's own figures, `2` when unset.
- **`mercs_assets::chassis::from_mek` is untouched.** It keeps converting the
  `MEK` record exactly as authored, which is what the corpus tests measure and
  what a later reader will compare against the archive. The departure lives at
  assembly, one layer above the recovery, exactly as `MERCS_LEG_LOSS` and
  `MERCS_AUDIO_PAN` do.
- **Armour and structure move together.** Every ratio inside a chassis is
  preserved, which matters because two rules read those figures rather than
  just displaying them: the breach criticals fire on *this hit breached with
  structure left*, and the two-stage leg restores a fraction of the section's
  own structure. Scaling only the armour would quietly re-tune both.

## Why two, and why not halve the damage instead

**Two is the owner's number and MWO's**, and it is the setting rather than a
constant precisely because the right figure is a matter for flying and not for
argument. Nothing here claims two is correct; it claims two is a sensible place
to start and one variable to move.

**Doubling durability rather than halving damage** keeps every damage figure in
the game the archive's own — the weapon catalog, the splash tables, the
collision and landing damage, the ammunition explosion — so a shot still does
what its record says and only the things it hits got tougher. Halving damage
would have meant touching a much larger surface and would have made the
recovered numbers unreadable against the module.

## Consequences

- **A fight takes about twice as long**, which is the intent, and the owner
  will fly it and move the number.
- **Heat is unchanged**, so a Mech that could alpha-strike its way through a
  fight now overheats partway through one. That is a second-order effect worth
  watching, and it is an argument *for* this direction rather than against it:
  heat management becomes a real decision again.
- **What is not scaled**: static world objects' hit points, which come from
  `GT +0x18` and are a different data path; and
  `StandIns::destruction_threshold`, the stand-in for an actor with no chassis,
  which no real mission reaches. Both are deliberate — the complaint is about
  Mech-versus-Mech fight length — and both are one multiply away if the owner
  wants them.
- **The soak does not move**: it holds at `0xcdc445440332ff1f`, because its
  own `StandIns` keeps `durability_scale: 1.0`, as every test fixture does. A
  test measures what the archive authored; the shipped balance is the client's.
- **This is the first change to authored data**, and the line ADR 0007 draws is
  still where it was: what the original *does* is reproduced, and what this
  project *chooses* is labelled. A reader who finds a Timber Wolf with twice
  the armour the `MEK` says should find this document one grep away, and
  `MERCS_DURABILITY=1` gets the archive back in one run.

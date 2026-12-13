# Combat return: critical losses and ammunition

Recovered 2026-09-14 from the local `mercsw.dll`; implemented in
`mercs-campaign::combat`, the simulation ammunition ledger and the existing
shell settlement/repair callers. This is separate from salvage judgement.

## The actual boundary

The five named result/handoff files are not the entire return channel.
`mercsw!0x100598B1`, called from teardown `0x10047529` before actors are freed,
also rewrites existing generated MEK files for eligible single-player actors.
Its writer is `0x10058F90`. Our client passes the resulting configuration by
owned identity for the player and launched lance mates; the shell applies it
before settlement cleanup and the existing autosave. No reload fee, deployment
gate or new repair-affordability rule is introduced.

The module SHA-256 is
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`.
Local-only recovery logs are `out/persistence-sim-fwrite.log`,
`out/persistence-ammo-constructor-callers.log`,
`out/persistence-ammo-spend.log`, `out/persistence-critical-handler.log` and
`out/persistence-export-instructions.log`. Decompiled source stays local.

## Durable and transient state

- Surviving internal structure and front/rear armour return as integer MEK
  values. Dead sections return zero durability. The original divides armour
  by its difficulty multiplier. Our durability option scales structure too,
  so the adapter divides both; an undamaged return cannot multiply structure.
- Surviving packed critical assignments are matched back to the accepted
  layout, including repeated codes. Lost assignments become zero in their
  original positions. This project's unused cells remain opaque: some archive
  configurations contain unrelated bytes after the active critical count.
- Destroyed weapon mounts are omitted. Empty ammunition does not itself
  destroy a launcher. Jettison disables firing for the current flight but
  retains its weapon on return; its bins are removed.
- Current runtime jump count is written. Gyro damage can therefore return
  zero jump even while jet critical cells remain. Repairing the gyro restores
  the accepted jet count, less any still-missing jet cells.
- The instruction dump resolves two misleading decompiler details. Movement
  is derived from the base drive value at `+0xDB8`, not its temporary impairment.
  The writer computes a heat-sink census in a local variable but never stores
  it to the cooling header at `+0xEC7`. Cooling and temporary drive impairment
  consequently reset on relaunch. Their lost critical cells and replacement
  liabilities still persist. We preserve this rule; we do not substitute a
  newly invented persistent cooling or actuator penalty.

## Ammunition is consumed by physical record

Construction (`0x10030534`, inside `0x1002F9E0`) creates records in MEK order
and a shared total per weapon class. Each record starts with catalog rounds
per ton multiplied by projectiles per cycle. Firing (`0x1006C554`) consumes
these records in order within the class. Unlimited fire does not spend them.
Cook-off and forced section destruction remove the affected physical load
from the shared total; heat override skips already-spent physical records.

The return writer omits records with no rounds remaining. It writes no
partial-round count. **A partly used bin remains and receives its normal
capacity on the next launch; a spent bin is absent until replaced.** Existing
repair sourcing consumes owned ammunition stock for a missing bin. There is
no separate automatic reload purchase.

The archive census contains 291 MEKs. Three authored configurations repeat a
bin code: `ARO01STD`, `ARO02STD`, `TUR00MGU`. Export retains surviving records
by record index, not by code uniqueness. As in the original writer, any spent
record removes the shared critical code even if a duplicate record survives.
These anomalies are preserved, not silently renumbered. Ordinary refits issue
distinct codes. The existing grouped repair rule remains one replacement
transaction per resolved critical-code group.

## Repair targets and refits

`Mech.config` is the current deployable layout. Optional `Mech.repair_config`
retains the last accepted component layout across mission returns, alongside
the existing accepted armour/structure levels. Missing cells in surviving
sections are repair work, just like missing cells in destroyed sections.
Preview, stock sourcing, signed charge calculation and atomic commit use the
existing M5 transaction functions. Restored weapon/bin metadata and record
order come from the accepted reference. A repeated commit consumes nothing.

Deliberate MechLab edits update only changed reference cells and records.
Unchanged losses remain repairable. Reusing a lost weapon's code in a new
location retires its old footprint, preventing a later repair from creating
a second mount. Missing cells are labelled `Lost … (repair)` in MechLab;
Hangar distinguishes missing weapons/bins from installed copies.

MECH chunk version 3 adds the optional accepted configuration using the same
bounded record codec. Version 2 is still emitted when no component reference
exists, preserving earlier save fingerprints. Version 1 and 2 remain readable.
Version 3 carries the normal Mech/repair-level payload followed by a second
Mech record containing the accepted configuration, matching identity and no
nested repair levels. It has no recursive component-reference payload. Invalid
identity/flags, truncation and future versions are refused by the reader.

## Explicit boundaries

This closes the campaign's persistent critical layout and ammunition-bin return
path. It does not implement damaged HUD elements, change the established fatal
cook-off rule, revive destroyed owned Mechs, replace salvage rolls, or constitute
an owner flight. Existing settlement decides full-unit and personnel loss.
The second full career, advanced-refit/customised flights and later campaign
milestones remain separately tracked in the review handover.

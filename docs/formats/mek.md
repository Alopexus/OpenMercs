# MEK chassis configuration resources

Status: primary header, body-location records, critical-slot code classes,
weapon/ammunition arrays, location metadata, and identity trailer confirmed for
standard-layout resources; several encoded values remain unnamed

## Source identity

- 8-bit archive SHA-256:
  `3366EC2C5E4791802A932FC11E5953234F6F46F91D621F21E28ACE8706F5A950`
- 16-bit/installed archive SHA-256:
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Resource group: `MEK`
- Simulation loader: preferred address `0x1002F9E0` in `mercsw.dll`
- Cached resource accessor: preferred address `0x10014554`
- Evidence types: `static`, local parser integration

Both archives have 303 `MEK` directory slots and 295 active symbols. A strict
parser accepts 292 standard-layout resources from the 8-bit archive and 291
from the 16-bit archive. The 291 shared parsed summaries are identical.

Both variants deliberately reject two zero-length drop-ship entries and one
shorter tank record. The 16-bit archive additionally has one group-index entry
that does not point to a valid `DATA` envelope; its 8-bit counterpart parses.
These cases must not be silently treated as ordinary Mech configurations.

## Record layout

All integers are little-endian. Content begins after the PRJ resource envelope.

```text
MekConfig {
    i32 tonnage
    i32 movement
    i32 jump
    i32 base_cooling
    i32 weapon_count
    i32 ammunition_count
    Piece pieces[8]
    Weapon weapons[weapon_count]
    Ammunition ammunition[ammunition_count]
    byte display_name[30]
    i32 trailer_unknown[5]
    byte optional_padding[]
}
```

Counts must be nonnegative and all derived regions must fit within the bounded
PRJ content. The simulation caps weapon processing at 14; the observed ordinary
records do not exceed that value.

Of the 291 resources accepted in both variants, 248 end immediately after the
50-byte trailer and 43 contain eight additional padding bytes. Padding is
reported rather than folded into the trailer.

## Body locations

The fixed portion contains eight 40-byte records in this order:

1. head
2. left torso
3. center torso
4. right torso
5. left arm
6. right arm
7. left leg
8. right leg

Each record is:

```text
Piece {
    i32 armor
    i32 rear_armor
    i32 internal_structure
    u16 critical_slots[12]
    i16 active_critical_slot_count
    u16 location_metadata
}
```

The stored armor and internal values are integers. Mech construction copies the
records and converts selected runtime fields to floating point. The active slot
counts and representative armor distributions independently corroborate the
location ordering; head and leg records expose six active slots, while torso
and arm records expose twelve. The final word initializes packed location
metadata. The damage path later uses its low nibble for a front-armor visual
reference, bits 4 through 7 for a rear-armor one, and high bits for runtime
hit, breach, and destruction state. Not every serialized low-bit meaning is yet
known, so importers should preserve the complete `u16`.

**The two nibbles are almost never authored, and reading them as authored data
is the trap.** 2,312 of the archive's 2,328 body records write zero in both,
and the spawn pass computes each from the section's own armour and structure at
full — over five, capped at fifteen — marking the word with bit `0x0800` so it
is done once. The sixteen records that already carry that mark keep the nibbles
they were serialized with. A section under five points of armour and structure
together gets a reference of zero, which the appearance treats as *skip this
facing*. See [damage resolution](../behavior/damage-resolution.md), *The damage
appearance*, and the census in
`mercs-assets/tests/integration/corpus_damage_appearance.rs`. This correction is
confirmed by a simulation loop that reads the active count at byte `+36`, while
weapon construction scans the twelve codes at bytes `+12` through `+35`.

Slots beyond the active count can contain serialized residue. Importers should
preserve all twelve raw codes but treat only the active prefix as valid
equipment assignments. The classic weapon-location path nevertheless scans all
twelve codes, an observable legacy behavior that a strict compatibility mode
may need to reproduce.

Critical-slot codes divide into four classes:

| Code | Class | Decoding |
| ---: | --- | --- |
| `0`, `0xFFFF` | empty/sentinel | no assignment |
| `1..6999` | weapon | class `code / 100`, instance `code % 100` |
| `7000..9999` | installed equipment | family `(code / 50) * 50`, instance `code % 50` |
| `10000..65534` | ammunition | linked weapon code `code - 10000` |

The shell independently applies the same class boundaries. Its 24-entry
installed-equipment lookup contains the family bases `7000` through `7900` in
steps of 50, followed by `8000`, `8500`, `9000`, `9500`, and `9550`. All family
names and shell purchase values are recovered in
project notes.

## Weapon and ammunition records

Each weapon record is eight bytes:

```text
u32 equipment_code
u32 mount_metadata
```

The equipment code decomposes as:

```text
weapon_class = equipment_code / 100
instance     = equipment_code % 100
```

`weapon_class` indexes the 66-entry simulation weapon catalog directly. This
is confirmed both by the constructor and by representative loadouts. For
example, a standard 100-ton assault configuration resolves to class 48
(AC/20), class 35 (LRM 20), four class-56 medium lasers, and class 39 (SRM 6).

The second word contains mount metadata. The constructor extracts bits 8
through 11, accepts values zero through four, maps larger values to zero, and
stores the result separately from the weapon's critical-slot-derived body
location. In the 8-bit corpus, 1,362 of 1,376 weapons contain `0xFFFFFFFF`; the
remaining fourteen contain only the low values zero through five. Consequently
the extracted selector is zero for every observed weapon. The low bits' meaning
is not yet established; ten non-sentinel examples belong to the `TUR01DRP`
DropShip/turret configuration. Its low-byte station interpretation remains an
unconfirmed hypothesis; the constructor discards those bits. See
project notes.

### A weapon's body location is the join, not a field

Confidence `confirmed`, evidence `static` plus a full-corpus scan.

**Nothing on a weapon record says where the weapon is mounted.** The flat weapon
array says what a chassis carries; the eight body-location records say where,
because a weapon's `equipment_code` appears again as one of the critical-slot codes
of the location holding it. Scanning the eight in order and taking the first
location whose twelve codes contain it is the whole derivation.

That join is load-bearing at runtime rather than descriptive: the original stores
the resulting location on the firing slot and uses it to index an eight-entry array
of scene nodes on the actor's object, and the node it lands on is where the shot
leaves the Mech from. The nodes are authored — see
[`POFO`](bwd-model-states.md#pofo-is-a-fire-origin-and-its-payload-is-two-halves).

Over the 1,370 weapon records of the 291 configurations with eight pieces:

| Measurement | Result |
| --- | ---: |
| resolve to exactly one location | 1,367 |
| resolve to none | 0 |
| resolve to two | 3 |
| found past their location's active slot count | 0 |

This table is complete. The distribution corroborates the record's own ordering:
head 54, side torsos 252 and 269, centre torso 122, arms 338 and 333, one weapon in
each leg — near-symmetric pairs at exactly the positions the ordering puts them.

Two consequences for a reimplementation:

- **Last match wins in the original** (corrected 2026-11-07; this bullet first
  said the first; this project follows the original under `RULE` 98, ADR 0178,
  and keeps the first match as the rule before it). Both builds'
  loader scans every location's twelve codes with no break (16-bit
  `0x10030A0C`-`0x10030A48`, 8-bit `0x10022D91`-`0x10022DAD`), so the last
  location holding the code is stored. The three ambiguous weapons — the
  `Naga Prime`'s two Arrow IVs (`NGA00STD`, code 3401 left torso and left arm,
  3402 right torso and right arm) and the `CPLT-C3 Catapult`'s left one
  (`CAT01STD`, 6501, left torso and left arm) — each have their code in a torso
  *and* in the arm on the same side, so the side is never in doubt, but the
  original stores the arm, whose muzzle is not the torso's.
- **A leg weapon is stored as its side torso.** The same loop stores a weapon
  found in the left leg (6) as the left torso (1) and the right leg (7) as the
  right torso (3), so it fires from the torso's muzzle; the corpus has one
  weapon in each leg, both on the `ASN-101 Assassin` (`ASAFASTD`, small lasers
  5702 and 5703). See
  [weapons without a muzzle](../behavior/weapons-without-a-muzzle.md).
- **Five weapons in all move between the two joins**
  (`mercs-assets` `corpus_chassis::every_weapon_the_original_join_moves`).
  Only the Naga Prime spawns in a mission (an AI in `lut3scn1`, `sig3scn1`,
  `sig4scn1` and `wou1scn1`; `corpus_chassis::every_spawn_of_a_mech_the_original_join_moves`).
  The critical-hit and section-loss paths find a weapon by its code in the
  struck location's slots, not by this location, so they do not move.
- **The all-twelve scan is unobservable here.** The classic path scans all twelve
  codes rather than the active prefix, noted above as a legacy quirk; not one
  shipped weapon sits in the residue, so the two rules agree on the whole corpus
  and only a synthetic fixture can tell them apart.

Each ammunition record is also eight bytes:

```text
u32 ammunition_code
u32 weapon_instance_code
```

The second value links ammunition to the corresponding encoded weapon class
and instance. The ammunition code normally equals `10000 +
weapon_instance_code`, matching its critical-slot assignment. Runtime
construction derives ammunition capacity using that weapon class's compiled
simulation record.

Across the 292 parsed 8-bit resources, all 1,376 weapon records occur in active
critical assignments. Of 669 ammunition records, 666 occur once in active
slots, one occurs twice, and two occur zero times. Separately, one once-assigned
ammunition record lacks its linked weapon record. These exceptional records are
reported rather than silently normalized.

## Identity trailer

The trailer begins with a 30-byte NUL-terminated display field. Some records
include a newline before the terminator; the parser accepts ASCII whitespace
and trims it for reporting. Five following `i32` values are copied into runtime
state but remain semantically unnamed.

The PRJ symbol is the stable archive lookup name, while this display field can
be a chassis/configuration label such as a model designation or a generic
primary-configuration label. Importers should preserve both.

## Reimplementation consequence

- The user-owned `MW2.PRJ` importer can enumerate `MEK` resources by directory
  and symbol ID without guessing filenames or scanning for strings.
- Classic runtime construction should preserve the encoded equipment-instance
  relationship and the compiled weapon-class indices.
- The modern schema should give body locations and decoded critical-slot classes
  explicit types while retaining raw codes, mount metadata, and trailer fields.
- Exceptional vehicle/building/drop-ship resources require separate schemas;
  rejecting them from this parser is intentional.

# ADR 0178: The original's `MEK` join

- Status: **Built**, 2026-11-07, unflown; `RULE` version 98 (one byte
  after the muzzle rule's 97, before the slope pull's 99), **the original's
  rule in both presets**: `Rules::mek_join` is `Original` in both columns,
  and the flight takes it from the ruleset (the runtime's own default stays
  the join before, for the harnesses and the soak).
- Round eleven's lane mek-join, on round ten's muzzle census
  (`docs/behavior/weapons-without-a-muzzle.md`, lane muzzle-census) and the
  owner's answer to "Follow it? Three weapons change.": **"Yes."**

## Context

Nothing on a `MEK` weapon record says where the weapon is mounted: its
equipment code appears again among the twelve critical-slot codes of the
location holding it (`docs/formats/mek.md`, *A weapon's body location is
the join*). The location is stored on the firing slot and picks the muzzle
the shot leaves from.

Both original builds' loader (16-bit `0x10030A0C`-`0x10030A48`, 8-bit
`0x10022D91`-`0x10022DAD`) scans every location's twelve codes **with no
break**, so the last location holding the code is stored, and it stores a
weapon found in the left leg (6) as the left torso (1) and one in the right
leg (7) as the right torso (3). This project took the first location and
kept a leg weapon in its leg.

The census over the archive's 1,370 weapon records
(`mercs-assets` `corpus_chassis::every_weapon_the_original_join_moves`)
finds **five weapons that the two joins place differently**:

| Configuration | Weapon | Code | Critical slots | Before | Original |
| --- | --- | ---: | --- | --- | --- |
| `NGA00STD` Naga Prime | `cArrowIV` | 3401 | LT, LA | LT | LA |
| `NGA00STD` Naga Prime | `cArrowIV` | 3402 | RT, RA | RT | RA |
| `CAT01STD` CPLT-C3 Catapult | `ArrowIV` | 6501 | LT, LA | LT | LA |
| `ASAFASTD` ASN-101 Assassin | `SLAS` | 5702 | LL | LL | LT |
| `ASAFASTD` ASN-101 Assassin | `SLAS` | 5703 | RL | RL | RT |

(The brief's "three weapons" are the three ambiguous ones; the two leg
weapons are the second half of the same loop.)

**Who flies them** (`corpus_chassis::every_spawn_of_a_mech_the_original_join_moves`,
every spawn of every mission scene): the Naga Prime is an AI in
`lut3scn1`, `sig3scn1`, `sig4scn1` and `wou1scn1`, one in each; no
scene's player Mech is one of the three, and the 11 standard replays fly
`sig2scn1`, `bet1scn1` and `lut4scn1`, which spawn none. The player can
still field all three: `--mech nga00std`, `cat01std` or `asafastd`, and a
career's purchase or salvage.

## Decision

**Follow the original's join in both presets**, as the rule of `RULE`
version 98 (`mercs_sim::mek_join`, `MekJoin::{FirstMatch, Original}`,
`MissionRuntime::mek_join`).

- `mercs_assets::chassis::body_location(config, code, join)` is the join
  under either rule; `from_mek` stores both on the mount:
  `WeaponMount::location` (the first match, the rule before) and
  `WeaponMount::original_location` (the last match, a leg as its side
  torso). `WeaponMount::location_under(join)` picks one.
- **Read under the runtime's join** at every site the location reaches:
  the firing site (`muzzle_origin`, the player's and the AI's), the net
  copy's `posed_muzzle` (the same `muzzle_offset`), the thrown-muzzle sweep
  (`destroy_thrown_muzzles`, `RULE` 95's second column through 97's
  source), the player's cockpit shot pan (`classic_cockpit_shot_placement`),
  and the HUD's two weapon columns (`mercs_app::hud::weapon_columns`).
- **Both fields are carried rather than one rewritten at assembly**, so a
  Mech built after the runtime is configured (a career's, a net game's
  respawn) reads the join in force without a pass over it.
- **`FirstMatch` is the runtime's default**: every harness, the soak, and
  every recording made before 98. `Original` is both presets' column,
  which the session's `configure` sets on every flight, with the control
  lever (below).

The rule is the original's, so it is not a departure above the recovery: it
is the recovery corrected, with the old join kept as the control.

## What moves with the location

Measured by `mercs-app`
`vehicle_hits::every_weapon_the_original_join_moves_and_its_muzzle` (all
three chassis author all eight muzzles, so `RULE` 97 gives each weapon its
own location's under either join):

| Weapon | Before: fires from | Original: fires from | Muzzle carried by |
| --- | --- | --- | --- |
| Naga `cArrowIV` 3401 | LT (-194, 971, 61) | LA (-386, 937, 237) | CT -> CT, LA |
| Naga `cArrowIV` 3402 | RT (182, 970, 61) | RA (388, 938, 237) | CT -> CT, RA |
| C3 `ArrowIV` 6501 | LT (-117, 636, 521) | LA (-366, 953, 126) | CT -> CT, LA |
| Assassin `SLAS` 5702 | LL (-92, 739, -186) | LT (-107, 678, 203) | CT -> CT |
| Assassin `SLAS` 5703 | RL (95, 739, -186) | RT (106, 677, 203) | CT -> CT |

(Offsets in model units off the actor's position, unturned; "CT" is the
centre torso's throw, which only the death makes.)

- **Where it fires from**: moves, as the table. The Naga's and the C3's
  Arrow IVs leave the arm, about 190-250 units further out; the Assassin's
  lasers leave the torso, 390 units further forward and 60 lower.
- **Which part's destruction takes it**: unchanged on all five. Under
  `RULE` 95's second column the arm weapons' muzzles are now carried by the
  arm's throw, but their codes are in the arm's critical slots too, so the
  arm's loss already took them; the Assassin's lasers' muzzles are carried
  by the death alone under both. The mechanism follows the join (a
  synthetic chassis: `mission_runtime`'s
  `a_leg_weapon_goes_with_its_side_torsos_muzzle_under_the_original`).
- **Critical hits and damage**: unchanged. `critical_hit` and the section
  loss's component sweep find a weapon by its code in the struck location's
  critical slots, never by this location: the Assassin's lasers are still
  lost with their legs, and the Arrow IVs with either location holding
  their code.
- **The HUD's weapon display**: unchanged on the archive. The columns put
  each side's torso, arm and leg in one column (5, 3, 7 and 4, 1, 6), so
  none of the five changes column or place
  (`hud::the_original_join_moves_no_weapon_between_the_columns`, with a
  synthetic head-and-arm code as the control that would).
- **The cockpit shot's pan** (the player's own shot, cockpit view; the
  table at `0x1006C540` as compiled: the left arm and left leg `0x2F`, the
  centre torso and right arm `0x4F`, every other location the centre). Under
  the original's join the Naga's and the C3's left Arrow IV pans `0x2F`
  (the left arm) instead of the centre, the Naga's right one `0x4F` instead
  of the centre; the Assassin's left laser pans the centre (the left torso)
  instead of `0x2F`, its right one the centre under both. The table's leg
  entry is never reached under the original's join, which stores no leg.
  Presentation only.

## `RULE` 98

A recording on the Naga's four missions, and any flight of the three
Mechs, can move: the Arrow IVs' and lasers' shots leave elsewhere, so what
they clear and strike moves. So the join is a `RULE` (98), with the lever
`MERCS_MEK_JOIN=first|first-match|before|off` for the control, and
`original|last|classic|on` for the rule; a recording before 98 replays
the first match. Lane slope-pull plumbed 99 first and left 98 a zero-byte
placeholder; this lane's plumbing fills it (lane mek-join2):

- `mercs_campaign::ruleset::MekJoin::{FirstMatch, Original}` and
  `Rules::mek_join`, `Original` in `CLASSIC` and `ENHANCED`.
- The save: one byte at version 98, after 97's and before 99's (0 the first
  match, 1 the original's); `RULESET_VERSION` stays 99. A career saved
  before 98 takes `Original` and keeps its preset
  (`read_ruleset_as_stored`); a recording before 98 decodes `FirstMatch`
  (`decode_ruleset`). The save fixture's fingerprint
  `0x45ea_aafc_9405_d66c` (from `0x604e_49b0_70d0_6f1c`); the tests'
  `appended_since` 98 => 1; the footing's distance 54 at 98 and 55 from 99.
- The shell's `Overrides::mek_join`; the session's `FlightRules::mek_join`
  onto `MissionRuntime::mek_join` in `configure` (its line "MEK join:
  Original"); the client's `MEK_JOIN_LEVER`; `preset_restart`'s votes and
  pick; the standard run's old rules take the first match. The client's
  recording fixtures cut one byte more wherever they cut 99's.

No wire change: the rule reaches the server, the prediction and the copy
through the match's ruleset, as 97 did; the protocol stays 22.

## Evidence

- `mercs-sim`: `mek_join`'s unit tests (the last match under the original,
  the first before; a leg to its side torso; one location is itself but for
  the legs); `mission_runtime`'s `a_shot_leaves_the_location_its_join_gives`
  (the posed muzzle for the Naga's and the Assassin's shapes under both
  joins, and the firing site's shot height along an aim down the left arm)
  and `a_leg_weapon_goes_with_its_side_torsos_muzzle_under_the_original`.
- `mercs-assets`: `chassis`'s
  `a_code_in_two_locations_takes_the_last_under_the_original` and
  `a_leg_weapon_lands_on_its_side_torso_under_the_original`; the archive
  censuses above.
- `mercs-app`: the HUD test and the muzzle census above.
- A client self-test pair on `lut3scn1` (where the Naga Prime is an AI),
  the player flying it (`--mech nga00std`), the missile clip firing his own
  left Arrow IV mount (`MERCS_SELFTEST_MISSILE_CLIP=open`, `_WEAPON=cArrowIV`,
  `_OWN=1`, `_TARGET=80`) under each join (`_JOIN=original|first`, set by the
  clip until the plumbing gives the flight its rule): the first launch is
  seen at (-412, 1007, -394) off the player under the original's join
  against (-205, 1041, -236) under the one before, a difference of 260
  units across and 34 down, the left arm's muzzle against the left torso's
  (the census's (-192, -34, 176) apart, turned by the heading 280). The
  chase view's frame 201 shows the missile leaving over the arm against
  over the side torso (`<lane-scratch>\mek-join\pair-chase-0201.png`,
  the runs `st2-original` and `st2-first` beside it). The player's shot
  and an AI's go through the one `muzzle_origin`.
- The 11 standard replays and the soak (`lane-sp-check.sh`) with the
  runtime's default, before the plumbing: 11 of 11, the soak's
  `0x59a0704d2ca632d2` unchanged.
- **With the plumbing** (`96c9d811`, on the candidate holding 96, 97 and
  99): the pair again with the flight's own rule, no clip `_JOIN`. The
  default flight logs "MEK join: Original" and its first launch leaves at
  (-412, 1007, -394) off the player; under `MERCS_MEK_JOIN=first` it logs
  "MEK join: FirstMatch" and launches at (-205, 1041, -236), the same two
  muzzles as the clip's override gave (`<lane-scratch>\mek-join\st3-original`,
  `st3-first`, `pair3-crop.png`: the chase view's frames 198 and 201,
  the missile over the arm's block against the side torso's edge). The
  11 replays (each recorded before 98, so each decodes the first match)
  and the soak: 11 of 11, `0x59a0704d2ca632d2` unchanged. The three
  archive censuses above pass unchanged.

## Consequences

- The Naga Prime's and the C3's Arrow IVs fire from their arms, the
  Assassin's leg lasers from its side torsos, in both presets.
- `WeaponMount` grows a field, `original_location`; a mount built by hand
  sets it beside `location` (`WeaponMount::ungrouped` sets both `None`).
- Readers with no runtime (diagnostics, tests) still see `location`, the
  first match.

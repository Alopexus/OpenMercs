# Balance proposal: missiles, machine guns, pulse lasers and PPCs under Enhanced

- Status: **built** 2026-11-07, unflown: [ADR 0176](decisions/0176-enhanced-weapons-rebalanced-record-by-record.md),
  *The other weapons*; `RULE` 96, the 29 rows after the ballistics' in
  `mercs_sim::weapons::REBALANCED` (round eleven's lane balance2). A
  cycle here is first round to first round, as the tables say; the rows
  hold it, and a test measures each in `update_slot`. Written 2026-11-06 at the owner's
  request ("All four of your points here are good and I'd like to rebalance
  each of the mentioned weapon systems accordingly"). He then chose the
  machine gun's 0.5 a round on a 0.33 s cycle ("sounds sensible to me") and
  the Clan ER PPC at 22.5 ("makes sense to me, I think we'll go with it").
- Companion to `docs/BALANCE_PROPOSAL_BALLISTICS.md` (the autocannons and
  the Gauss rifle), and **measured against it**: every comparison below
  assumes that pass has landed.
- Scope: **Enhanced only.** Classic keeps every recovered record. Nothing
  edits `weapon_catalog.rs` or a `classic_*` function.
- Baseline: `fleet/main` at `677d544b`. The ruleset is at 93. **`RULE` 96 is
  reserved for the balance pass** by the fleet session, and it builds this
  proposal and the ballistics one together.

## The changes in one table

| Family | Today (Enhanced) | Proposed |
| --- | --- | --- |
| LRM 5/10/15/20, IS and Clan | 9.2 to 15.2 s cycle, no firing heat | **4.0 s cycle** (MW5 tier 1); **firing heat 2/4/5/6 a salvo** (tabletop) |
| SRM 4/6, IS and Clan; Clan Streak SRM 4/6 | 7.5 to 10.0 s cycle | **3.4 s cycle** (MW5 tier 1) |
| SRM 2, IS and Clan | 6.5 s cycle | **2.8 s cycle** (MW5 tier 1) |
| Streak SRM 2, IS and Clan | 8.5 s cycle | **2.4 s cycle** (MW5 tier 1) |
| Machine gun, IS and Clan | 1 a round, 0.12 s cycle | **0.5 a round, 0.33 s cycle** |
| Pulse lasers, IS and Clan | 0.22 to 0.91 s cycle | **1.17 s (small), 1.29 s (medium), 1.39 s (large)** |
| PPC and ER PPC (IS) | 10 a bolt | **15 a bolt** |
| ER PPC (Clan) | 15 a bolt | **22.5 a bolt** |

Nothing else changes: per-shot damage (except the machine gun's and the
PPCs'), per-shot heat (except the LRMs'), salvo cadence, speed, lifetime,
range and rounds per ton all stay as they are. The standard and ER lasers,
Arrow IV, the torpedo, the flamer, the infernos, NARC and AMS are untouched.

## The yardstick

Lasers are limited by heat, and autocannons and missiles by weight and
ammunition. So a raw damage-per-second figure can't compare the families.
The measure used here is **sustained damage a second per ton of weapon plus
the single heat sinks needed to fire it without stopping**. Ten sinks shed
1.38 heat a second (`docs/behavior/heat.md`), so one sink is 0.138.

On that measure the weapons nobody is proposing to touch sit in a band:

| Weapon | Dmg/s | Heat/s | Band |
| --- | ---: | ---: | ---: |
| Medium laser | 6.03 | 1.81 | 0.43 |
| ER medium laser (Clan) | 8.45 | 3.02 | 0.37 |
| Large laser | 8.62 | 4.31 | 0.24 |
| ER large laser | 8.62 | 6.46 | 0.17 |
| AC/5, AC/10, AC/20 after the ballistics pass | 3.33 / 5.00 / 5.83 | 0.33 / 0.50 / 0.73 | 0.32 / 0.32 / 0.30 |
| Gauss rifle | 3.64 | 0.12 | 0.23 |

The small laser (0.75) is the band's light outlier and is left alone. A
half-ton gun with 90 m of offered range earns it.

Every figure below was measured or derived from the sim's own firing loop at
181 ticks a second. A cycle is first round to first round: the recycle plus
one cadence per projectile.

## 1. Missiles: MechWarrior 5's tier-1 cycles, and heat for the LRMs

**Why.** After the ballistics pass, an LRM 20 does 1.31 damage a second
against an AC/20's 5.83, and an SRM 6 does 1.20. In MW5 the LRM 20
*out*-damages the AC/20 (6.0 against 4.17). MW2's missile cycles were tuned
for MW2's autocannons, which fired three times a second.

**The rule.** Each launcher's full cycle becomes MW5's tier-1 cooldown for
its size, the same treatment the autocannons got. Recycle = target −
missiles × cadence, so each salvo's ripple stays as it is. Damage a missile
stays tabletop's (1 for an LRM, 2 for an SRM), because this game keeps
tabletop armour; MW5 raises it 20% against doubled armour.

MW5 lists no tier-1 Streak SRM 4 or 6. They take the SRM 4/6 cycle.

**LRM heat.** All eight LRM records carry no firing heat (`heat_per_shot`
0). At a 15 s cycle that cost nothing. At 4 s it would make a 5-ton Clan LRM
20 the best weapon per ton in the game (1.0, cold). Give them tabletop's
heat a salvo, spread over the missiles: 0.4 a missile for the LRM 5 and 10,
1/3 for the LRM 15 (5 a salvo), and 0.3 for the LRM 20 (6 a salvo).

| Record | Index | Tons | Missiles x cadence | Recycle today → proposed | Cycle | Dmg/s | Heat/s | Band | Ammo: s / dmg a ton |
| --- | ---: | ---: | --- | --- | ---: | ---: | ---: | ---: | --- |
| `LRM20` | 35 | 10 | 20 x 11 | 2534 → **504** | 4.00 s | 5.00 | 1.50 | 0.24 | 24 / 120 |
| `LRM15` | 36 | 7 | 15 x 22 | 2172 → **394** | 4.00 s | 3.75 | 1.25 | 0.23 | 32 / 120 |
| `LRM10` | 37 | 5 | 10 x 45 | 1810 → **274** | 4.00 s | 2.50 | 1.00 | 0.20 | 48 / 120 |
| `LRM5` | 38 | 2 | 5 x 45 | 1448 → **499** | 4.00 s | 1.25 | 0.50 | 0.22 | 96 / 120 |
| `cLRM20` | 0 | 5 | 20 x 11 | 2534 → **504** | 4.00 s | 5.00 | 1.50 | 0.32 | 24 / 120 |
| `cLRM15` | 1 | 3.5 | 15 x 22 | 2172 → **394** | 4.00 s | 3.75 | 1.25 | 0.30 | 32 / 120 |
| `cLRM10` | 2 | 2.5 | 10 x 45 | 1810 → **274** | 4.00 s | 2.50 | 1.00 | 0.26 | 48 / 120 |
| `cLRM5` | 3 | 1 | 5 x 45 | 1448 → **499** | 4.00 s | 1.25 | 0.50 | 0.27 | 96 / 120 |
| `SRM6` | 39 | 3 | 6 x 60 | 1448 → **255** | 3.40 s | 3.53 | 1.77 | 0.22 | 51 / 180 |
| `SRM4` | 40 | 2 | 4 x 45 | 1267 → **435** | 3.40 s | 2.35 | 1.18 | 0.22 | 85 / 200 |
| `SRM2` | 41 | 1 | 2 x 45 | 1086 → **417** | 2.80 s | 1.43 | 1.43 | 0.13 | 140 / 200 |
| `cSRM6` | 4 | 1.5 | 6 x 60 | 1448 → **255** | 3.40 s | 3.53 | 1.77 | 0.25 | 51 / 180 |
| `cSRM4` | 5 | 1 | 4 x 45 | 1267 → **435** | 3.40 s | 2.35 | 1.18 | 0.25 | 85 / 200 |
| `cSRM2` | 6 | 0.5 | 2 x 45 | 1086 → **417** | 2.80 s | 1.43 | 1.43 | 0.13 | 140 / 200 |
| `SSRM2` | 42 | 1.5 | 2 x 45 | 1448 → **344** | 2.40 s | 1.67 | 1.67 | 0.12 | 120 / 200 |
| `cSSRM2` | 9 | 1 | 2 x 45 | 1448 → **344** | 2.40 s | 1.67 | 1.67 | 0.13 | 120 / 200 |
| `cSSRM4` | 8 | 2 | 4 x 45 | 1448 → **435** | 3.40 s | 2.35 | 1.18 | 0.22 | 85 / 200 |
| `cSSRM6` | 7 | 3 | 6 x 45 | 1086 → **345** | 3.40 s | 3.53 | 1.77 | 0.22 | 51 / 180 |

These are all at full hit rate. Missiles spread and miss, LRMs need a lock,
and Streaks always hit, so in a real fight the LRMs and plain SRMs land below
these figures. That is why landing them at the band's centre rather than its
top is right.

The 2-packs stay low (0.12 to 0.13) because their records carry 2 heat a
missile, against 1 on the larger SRMs. That is recovered data, and they are
filler weapons. It is left alone here.

The inferno SRMs (`cInfSRM`, `InfSRM`, `cInfSSRM`, `InfSSRM`) do no damage
(their payload is the target's heat) and are not retimed.

## 2. Machine guns: half the damage at a third of the rate

**Why.** A machine gun does 8.23 damage a second for half a ton (a quarter
for the Clan one), with no heat. That is 16 a second per ton, against 0.42
for any autocannon after the ballistics pass. Nothing in the damage code
reduces it against armour (MW5 does). Its only limits are reach (offered to
90 m, the bullets fly 171 m) and ammunition: 200 rounds is 24 s of fire.

**The rule.** MW5's machine gun does 1.5 a second, 0.45 times its AC/5.
Here that is 1.5 a second. Get there with **0.5 damage a round on a 60-tick
cycle** (recycle 11 → **49**, cadence 11): 1.51 a second. A ton of
ammunition then lasts 66 s and holds 100 damage, which lines up with the
autocannons' 90 to 150 a ton.

| Record | Index | Tons | Cycle | Damage | Dmg/s | Ammo: s / dmg a ton |
| --- | ---: | ---: | --- | --- | ---: | --- |
| `MGun` | 43 | 0.5 | 0.12 → **0.33 s** | 1 → **0.5** | 8.23 → 1.51 | 24 / 200 → 66 / 100 |
| `cMGun` | 10 | 0.25 | 0.12 → **0.33 s** | 1 → **0.5** | 8.23 → 1.51 | 24 / 200 → 66 / 100 |

**The owner chose this over the alternative** (2026-11-06). The alternative
kept the 0.12 s rattle and cut the damage to 0.2 a round (1.65 a second),
but a ton of ammunition then held only 40 damage in 24 s, out of line with
every other ammunition. The rattle goes from eight rounds a second to three,
and the firing sound, played once a round, slows with it.

Even at 1.51 a second the machine gun stays well above the band per ton (3.0
for the IS gun alone, 1.0 with a ton of ammunition). It pays with a reach
that is a fraction of every other weapon's, as in MW5, where its figure is
also 3.0 a ton. MW5's other half, seven times the damage against internal
structure, is a new mechanic and is not proposed here.

## 3. Pulse lasers: MechWarrior 5's ratio to the standard laser

**Why.** A medium pulse laser fires two 6-point pulses every 0.32 s: 37
damage a second (the Clan one 44), and 12.5 heat a second. A standard medium
laser does 6.0 for 1.8 heat. Damage per heat is level (3.0 against 3.33), so
over a long fight they end even. But a pulse Mech dumps its whole heat budget
in about 7 s, delivering several times a laser boat's burst. The small and
large pulse lasers are the same story (27 and 20 damage a second).

**The rule.** The standard lasers stay as recovered and are the anchor. Each
pulse laser takes MW5's tier-1 ratio to the standard laser of its size,
applied to this game's standard laser: medium 1.54×, small 1.25× and large
1.51×. Each keeps its two pulses, its cadence, its damage and its heat; only
the recycle changes. The Clan pulse lasers take the IS cycles.

| Record | Index | Tons | Recycle today → proposed | Cycle | Dmg/s | Heat/s | Band | Burst to 80 heat (10 sinks) |
| --- | ---: | ---: | --- | --- | ---: | ---: | ---: | --- |
| `MPLAS` | 59 | 2 | 36 → **212** | 0.32 → 1.29 s | 37.45 → 9.28 | 12.48 → 3.09 | 0.38 | 7 s → 47 s |
| `cMPLAS` | 26 | 2 | 36 → **212** | 0.32 → 1.29 s | 43.69 → 10.83 | 12.48 → 3.09 | 0.44 | 7 s → 47 s |
| `SPLAS` | 60 | 1 | 18 → **189** | 0.22 → 1.17 s | 27.15 → 5.15 | 9.05 → 1.72 | 0.38 | 10 s → 235 s |
| `cSPLAS` | 27 | 1 | 18 → **189** | 0.22 → 1.17 s | 27.15 → 5.15 | 9.05 → 1.72 | 0.38 | 10 s → 235 s |
| `LPLAS` | 58 | 7 | 45 → **131** | 0.91 → 1.39 s | 19.75 → 12.98 | 10.97 → 7.21 | 0.22 | 8 s → 14 s |
| `cLPLAS` | 25 | 6 | 45 → **131** | 0.91 → 1.39 s | 21.94 → 14.42 | 10.97 → 7.21 | 0.25 | 8 s → 14 s |

Each pulse laser still out-damages its standard laser (9.28 against 6.03 for
the mediums), as in MW5, and lands in the band beside it.

## 4. PPCs: 15 a bolt for the IS PPC and ER PPC, 22.5 for the Clan ER PPC

**Why.** A PPC does 3.82 damage a second for 7 tons. On the yardstick it is
0.18 (the ER PPC 0.14), the weakest energy weapon. In MW5 a PPC does twice a
medium laser's damage a second; here it does 0.63 times.

**The rule.** Raise the IS PPC's and ER PPC's bolt from 10 to 15, the Clan
ER PPC's figure today. The Clan ER PPC rises to 22.5, keeping tabletop's 1.5
times the IS ER PPC. The cycle (2.62 s), heat (5 and 7.5), the 3.5 heat a
bolt delivers to the target, and Enhanced's faster bolt all stay.

| Record | Index | Tons | Damage | Dmg/s | Heat/s | Dmg per heat | Band |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| `PPC` | 53 | 7 | 10 → **15** | 3.82 → 5.73 | 1.91 | 2.0 → 3.0 | 0.18 → 0.28 |
| `erPPC` | 52 | 7 | 10 → **15** | 3.82 → 5.73 | 2.86 | 1.33 → 2.0 | 0.14 → 0.21 |
| `cerPPC` | 21 | 6 | 15 → **22.5** | 5.73 → 8.59 | 2.86 | 2.0 → 3.0 | 0.21 → 0.32 |

The PPC becomes the large laser's equal on the yardstick (0.28 against
0.24), and the ER PPC the ER large laser's (0.21 against 0.17). The PPCs pay
for their weight with their reach and with the heat they put into the target.
A 15-point bolt matches the Gauss and the rebalanced AC/10.

The Clan ER PPC lands at 0.32, above the Clan ER large laser (0.21) but
inside the band, as the Clan's best heavy energy weapon. Its 22.5-point bolt
sits between the rebalanced AC/10 (15) and AC/20 (28).

**The rejected alternative**: MW5's own ratio (a PPC at 1.33 times a large
laser's damage a second) would mean a 10-point bolt every 0.87 s. Under
Enhanced a PPC passing or striking the player glitches the HUD's panels for
0.8 s (`182f7e1d`, ADR 0106). A PPC on that cycle would keep a target's HUD
glitching almost without a break, and it would lose the slow, heavy cannon's
character.

**Why the Clan ER PPC moves too**: left at 15, it would match the IS ER PPC
and keep only a ton and its reach as its edge. The owner chose to keep
tabletop's ratio.

## How to build it

1. **One pace with the ballistics pass, under `RULE` 96.** The fleet session
   reserved 96 for the balance pass, which builds both proposals. They share
   one `WeaponPace::Rebalanced`.
2. **Key the table on the record, not on field values.** The ballistics pass
   keys the autocannons on their damage, and this pass would need weapon
   type, impact effect, projectile count and minimum range together to tell
   an LRM from a Streak from an inferno, or a pulse laser from a laser.
   Every mount carries `catalog_index`. A rebalance table by catalog index
   (with the name beside it, as `weapon_catalog.rs` does) is exact and can't
   be re-routed by a value it changes. `weapons::paced` currently takes only
   the class. Give the mount's path the index (`MissionRuntime::set_weapon_pace`,
   `mech.rs` around line 1112, `probe/debris_review.rs`), and consider moving
   the ballistics pass onto the same table.
3. **What each record changes**: recycle (missiles, machine guns, pulse
   lasers), damage (machine guns and all three PPCs) and heat a shot (the
   eight LRMs). Nothing else.
4. **Things that read these fields**, checked on `fleet/main`:
   - The hit chunks, craters and holes (`debris/chunks.rs`, `Class::of`)
     class an LRM by `damage < 1.5` on impact 3, an SRM by impact 3 and a PPC
     by impact 6. LRM and SRM damage don't change, and the PPC is classed by
     impact alone, so 15 and 22.5 are still PPCs. The machine gun (impact 5) is
     classed as nothing either way.
   - `is_gauss` and `shell()` in `debris.rs` only see impact 11.
   - The AI's heat projection reads heat a shot (`0x10005B4D`). With LRM
     heat, an AI near its limit will now hold its LRMs as it holds its
     lasers. That is intended, but watch it.
   - The AI's weapon preference reads the recycle (ADR 0105). Faster
     missiles and slower pulse lasers move its choices.
   - An ammunition cook-off reads the recovered damage a round
     (`ammunition_explosion`). With the ballistics pass's change it takes the
     paced figure; a machine-gun bin then cooks off at 0.5 a round.
   - The HUD's recycle bar and weapon figures read the mounted class.
5. **Sounds**: one a cycle for every weapon here. Faster missiles and slower
   machine guns and pulse lasers change how often each is heard, and nothing
   else.

## Checks before the flight

- The same as the ballistics pass: `fmt`, `clippy`, the sim, campaign,
  client (`--bin mercs-client`), shell, app and server tests. Add a test per
  record for the tables above (cycle, damage, heat), plus one that every
  record not named here is unchanged under the new pace.
- The replays unchanged, and the soak fingerprint verified at HEAD.
- The ignored fight suites (they fly no flight rules, so pin any test a
  default moves to its pace), then `coord_verify archive --packages`.

## What to watch in the flight

- **LRM boats**: four-second salvos should make them a real threat at range.
  Watch their heat now that they have some, and watch AMS.
- **SRM brawls**: a salvo every 3.4 s instead of every 10.
- **Machine guns**: three rounds a second. Listen to the sound, and judge
  whether a 0.5 t gun at 1.5 a second still earns its slot.
- **Pulse lasers**: no more 7-second meltdowns. A pulse Mech should run as
  long as a laser boat, a little harder.
- **PPCs**: 15-point hits (22.5 from a Clan ER PPC), and the HUD glitch no
  more often than today.
- **Control**: `MERCS_WEAPON_PACE=retimed` (today's Enhanced, before the
  whole pass) or `recovered` (Classic).

## Deferred

- **Standard and ER lasers**: the anchor here, kept at MW2's cycles. The
  owner's deferred laser question ("the rest after a flight") is answered for
  the pulse lasers and PPCs, and the standard lasers stay as recovered unless
  the flight says otherwise.
- **The small laser** (0.75 on the yardstick), and the 2-pack missiles
  (0.12 to 0.13), sit outside the band at either end. They are left alone.
- **Arrow IV, the torpedo, the flamer, the infernos, NARC and AMS**: niche or
  damage-free, and not touched.
- **MW5's machine-gun bonus against structure and its LRM damage bonus**:
  both are new mechanics or changes to tabletop values, not proposed.

## Sources

- MechWarrior 5 tier-1 figures: [Sarna, *MechWarrior 5: Mercenaries/Equipment*](https://www.sarna.net/wiki/MechWarrior_5:_Mercenaries/Equipment).
  - LRM 5/10/15/20 at 15 a minute (4.0 s), 6/12/18/24 damage a salvo.
  - SRM 2 at 21.429 a minute (2.8 s); SRM 4 and 6 at 17.647 a minute
    (3.4 s); Streak SRM 2 at 25 a minute (2.4 s); no tier-1 Streak SRM 4
    or 6.
  - Machine gun 1.5 a second, 0.5 t.
  - Lasers: small 3 at 20 a minute, medium 5 at 12, large 10 at 9.023.
  - Pulse lasers: small 3 at 25, medium 6 at 15.385, large 12 at 11.321.
  - PPC 10 at 12 a minute.
- This game: `mercs-sim/src/weapon_catalog.rs` (cycles, damage, heat,
  rounds a ton), `mercs-sim/src/ammunition.rs` (`capacity_for`: rounds a ton
  × missiles a salvo), `mercs-campaign/src/catalog.rs` (tonnage),
  `docs/behavior/heat.md` (dissipation), `mercs-client/src/debris/chunks.rs`,
  `debris.rs`, ADR 0105 and 0106, and design review notes.
- Every cycle, damage and heat figure was measured from the sim's firing
  loop (`weapons::update_slot`) over 60 s per weapon under today's Enhanced
  pace, then derived for the proposed records.

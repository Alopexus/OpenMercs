//! Weapon firing cadence and recycle.
//!
//! A firing cycle is a **counting phase followed by a held phase**, and the
//! full period is the two summed. That was established by observing the slot
//! accumulator alternate between the two, and then confirmed by a difference
//! test: three weapons sharing one cadence value put every cycle difference on
//! the recycle field alone, and both measured separations landed exactly on
//! their predictions.
//!
//! See `docs/behavior/weapons-and-projectiles.md`.

use crate::movement::{ClassicGravity, Vector3};

/// The immutable per-class record the simulation carries, reduced to the fields
/// a firing cycle needs.
///
/// This is plain data injected by a caller. Nothing here reads an archive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponClass {
    /// Recycle delay in ticks — the held phase.
    pub recycle_ticks: i32,
    /// Intra-cycle firing cadence in ticks — the counting phase.
    pub cadence_ticks: i32,
    /// Projectiles emitted in one firing cycle.
    pub projectiles_per_cycle: i32,
    /// Heat added **to the firer** per successful firing callback.
    pub heat_per_shot: f32,
    /// Heat one projectile delivers **to whatever it strikes**, from record `+0x48`.
    ///
    /// **Recovered.** A different quantity from [`Self::heat_per_shot`], and the
    /// projectile creator is where the two part company. At `0x1006C87F` and
    /// `0x1006C88B` it copies exactly two of the record's three floats onto the
    /// projectile it is building:
    ///
    /// ```text
    /// projectile+0x54 = record+0x40      ; damage
    /// projectile+0x58 = record+0x48      ; this
    /// ```
    ///
    /// `+0x44`, the firer's heat, is **not** copied — it is spent at the firing end,
    /// where the AI's own heat projection reads it at `0x10005B4D`. So the record
    /// carries three payloads and the projectile carries the two that travel: what
    /// it does to the target, and what it does to the target.
    ///
    /// **Six of the sixty-six records are non-zero, and they are the right six**:
    /// both flamers at 3, all three PPCs at 3.5, and `cNUKE` at 50. Nothing about
    /// the field's position implies that set. The flamers are the case that settles
    /// it — their damage at `+0x40` is **zero**, so `+0x48` is the whole of what a
    /// flamer does, which is what a flamer is.
    ///
    /// It was zero for every record for several stages, and the reason it was zero
    /// rather than defaulted to the firer's heat is worth keeping: conflating the
    /// two was a real bug with a memorable symptom. With eleven AI Mechs firing on
    /// the player, the player's heat reached **2,317** in a soak against a normal
    /// peak of 93, and the Mech spent the mission shut down. Sixty of the
    /// sixty-six records really do deliver nothing.
    pub target_heat_payload: f32,
    /// Damage one projectile carries to the damage dispatcher.
    pub damage_per_projectile: f32,
    /// Projectile lifetime in ticks.
    pub lifetime_ticks: i32,
    /// Projectile speed in world units per tick, from record `+0x3C`.
    ///
    /// **Recovered**, and it was recorded as absent for several stages. The
    /// projectile creator loads it as an `f32` and multiplies it by the
    /// normalised firing direction to get the velocity, which is the whole of
    /// how a shot's speed is decided. Range therefore follows from this and
    /// [`Self::lifetime_ticks`] together, and neither is a free choice any more.
    ///
    /// Across the 66 compiled records it takes twelve values: 10, 20, 70, 80,
    /// 88, 100, 150, 220, 240, 280, 300 and 600 - and a weapon *family* shares one:
    /// every laser is 280 and every autocannon 240, with the family's members
    /// differing only in lifetime. That is the structure that confirms the
    /// reading, because it is how the catalog encodes range.
    pub projectile_speed: f32,
    /// Whether this weapon's projectiles fall, from record `+0x38`.
    ///
    /// The creator computes the projectile's vertical acceleration as the
    /// negated per-map gravity multiplied by this field, and zeroes the other
    /// two axes. The field is an **integer** in the record — the instruction is
    /// `FIMUL dword ptr` — but it holds only `0` or `1` across all 66 records,
    /// so it is a flag and is carried as one.
    ///
    /// Ten records set it: the three clan streak SRMs and `SSRM2`, both machine
    /// guns, both `NARC` launchers and both `AMS`. Everything else — every
    /// laser, autocannon, gauss rifle, PPC and ordinary missile — flies flat.
    pub falls_under_gravity: bool,
    /// Whether this weapon is **guided**, from record `+0x28`.
    ///
    /// **The field that says a weapon wants a lock.** The HUD's reticle
    /// takes its shape from it: a class with `+0x28 == 0` is a direct-fire
    /// weapon and shows `RETICLE`/`RCLTGT`, while a class with `+0x28 == 1`
    /// shows the lock reticles `RCLGLOC`, `RCLPLOC` and `RCLNOLK` by the
    /// lock bits on the Mech (`docs/behavior/hud.md`, *The reticle*).
    ///
    /// It holds `0` or `1` across all 66 records and **nineteen set it**:
    /// every LRM (`cLRM20/15/10/5`, `LRM20/15/10/5`), every **Streak** SRM
    /// (`cSSRM6/4/2`, `SSRM2`, `cInfSSRM`, `InfSSRM`), both `NARC`
    /// launchers, `cTorpedo` and both `ArrowIV`. Nothing else does — every
    /// laser, autocannon, gauss rifle, PPC, flamer, machine gun and `AMS`,
    /// and the **plain** SRMs, are clear.
    ///
    /// **That the plain SRMs are clear and the Streaks are set is what
    /// corroborates the reading**: it is exactly the tabletop rule, and it
    /// is not a distinction any other field in the record draws — the
    /// family nibble [`Self::weapon_type`] puts `cInfSSRM` with the plain
    /// SRMs and `cNUKE` with the LRMs, and both of those disagree with this.
    pub guided: bool,
    /// The range below which the weapon is not offered, from record `+0x4C`.
    ///
    /// Zero for everything but the LRMs, which hold `3,000`, and `SSRM2`, which
    /// holds `25`. A minimum range on long-range missiles and on nothing else is
    /// the tabletop rule, which is what corroborates the field.
    pub minimum_range_units: f32,
    /// The range beyond which the weapon is not offered, from record `+0x50`.
    ///
    /// **This is BattleTech long range, and it re-fixes the world unit.** Every
    /// record whose tabletop figure is unambiguous - twenty-one of them - holds
    /// exactly `hexes x 30 m x 100 units/m`. The previous session fixed one unit
    /// at a centimetre from the gravity constant; this reaches the same figure
    /// through a table that shares nothing with gravity.
    ///
    /// It is a **different quantity** from [`Self::range_units`], which is speed
    /// times lifetime - how far the projectile can physically get. A flamer is
    /// offered inside 9,000 units and its shot lives to 10,860.
    pub maximum_range_units: f32,
    /// Rounds per ton at record `+0x30`, or `-1` for a weapon that carries none.
    ///
    /// **The `-1` is the same eighteen records the firing path exempts from an
    /// ammunition check** by hard-coded class range, which is what identifies both
    /// readings — see [`crate::ammunition`]. The positive values are canonical
    /// tabletop figures: `LRM20` holds 6, `AC20` 5, `MGun` 200.
    ///
    /// Nothing in the simulation module reads this field; it is the *shell* that
    /// sizes a bin from it. Carried because it is what a bin is built from.
    pub ammunition_per_ton: i32,
    /// Whether a pilot may select this weapon at all, from record `+0x08` bit 2.
    ///
    /// **Recovered, and pinned by which records lack it.** Both the group
    /// selector at `0x1006CFF2` and the advance helper at `0x1006CC81` require
    /// `record.flags & 4` before they will move the selection onto a slot. Exactly
    /// two of the sixty-six records have the bit clear - `cAMS` and `AMS` - and an
    /// anti-missile system is precisely the weapon a pilot should never be able to
    /// point at anything. Nothing about the bit's position says that; the corpus
    /// does.
    ///
    /// Six shipped configurations carry an `AMS` (the AS7-K Atlas `ATL01STD`
    /// among them); the original fires it by itself, never from a group key,
    /// and this project does not build its intercept
    /// (`docs/behavior/weapons-and-projectiles.md`, *The anti-missile
    /// system*).
    pub player_selectable: bool,
    /// Whether a held trigger repeats, from record `+0x20`.
    ///
    /// **Recovered**, and it was carried here as an owner-reported behaviour with
    /// no field behind it. There are two ways into the firing state: from *ready*
    /// on a trigger **edge**, which every weapon has, and from the auto-repeat
    /// recycle state on a still-held trigger, which only a record with `+0x20`
    /// non-zero ever reaches. So a zero is one cycle per press.
    ///
    /// Every laser, autocannon, machine gun and flamer repeats; every missile
    /// launcher does not, and neither do gauss rifles or PPCs - which is the one
    /// place the field disagrees with the original report. See
    /// `docs/behavior/weapons-and-projectiles.md`.
    pub repeats_on_hold: bool,
    /// The `SNDS` resource this weapon fires with, from record `+0x34`.
    ///
    /// **Recovered, and it is what makes a weapon audible.** Two independent
    /// readings fix it, and neither rests on the field's position:
    ///
    /// - a compiled preload loop at `0x1006D2C6` walks all 66 records and, for
    ///   every one whose `+0x34` is positive, hands that value to the cached
    ///   archive loader together with the group name at `0x1009ECDC` — which is
    ///   the literal string `SNDS`. So the field is fed to the archive *as* a
    ///   sound resource number, by the module itself;
    /// - the firing callback plays it. At `0x1006C30E` a non-positive value
    ///   means no sound at all; otherwise the firer is compared against the
    ///   player actor and, for the player **in the cockpit view**, the request
    ///   goes out **non-positional** at half level, panned by the weapon's
    ///   body location; for anyone else, or the player in another view, it is
    ///   **positional** from the weapon's own world position, halved in the
    ///   cockpit view like every placed sound (read in full 2026-09-05;
    ///   `MissionRuntime::request_player_cockpit_shot` and
    ///   `request_weapon_sound`).
    ///
    /// The options word is `0x432` when record `+0x08` carries bit `2` and
    /// `0x32` otherwise — `REFUSE_SAME_RESOURCE` on the weapons that set it.
    /// Read out of the image, **only the two `AMS` records carry the bit**,
    /// and no shipped Mech mounts one, so it is not carried here.
    ///
    /// **All 66 values are positive**, so every weapon in the catalog makes a
    /// noise; there are 34 distinct resources, and families share one — every
    /// clan LRM is 634, every inner-sphere LRM 618. The Clan/IS split is real
    /// rather than an artefact: `cLRM20` is 634 against `LRM20`'s 618. Three
    /// pairs do share across the split — both flamers, both `AMS` and both
    /// `ArrowIV` — which is the kind of asymmetry a transcription error does
    /// not produce.
    ///
    /// The record base and stride were re-verified before this field was
    /// trusted: all 66 records were read out of the image and compared against
    /// this catalog on five other fields, 330 values, with no mismatch.
    pub sound_resource: i32,
    /// Whether the firing sound plays **once per cycle** rather than once per
    /// projectile, from record `+0x08` bit `0`.
    ///
    /// **This is why a twenty-missile salvo is one launch noise and not twenty.**
    /// The firing callback's sound block is gated by a one-shot global,
    /// `[0x100B1958]`. It is set at `0x1006C1C0` only when the slot's remaining
    /// count still equals the class's whole cycle (`slot[+0x24] == class[+0x2C]`)
    /// — the cycle's **first** projectile — and the sound block clears it at
    /// `0x1006C2E3` as it plays. So every later projectile of the same cycle
    /// finds the gate down and makes no noise.
    ///
    /// The block ahead of it is a three-way choice on the same flags word
    /// (`0x1006C2C2`–`0x1006C2DD`), and the corpus resolves it cleanly:
    ///
    /// - bit `0` — the gate above. **64 of the 66 records**, so this is what a
    ///   weapon normally does;
    /// - else bit `1` — ungated, one sound per projectile. **Exactly `cAMS` and
    ///   `AMS`**, whose twenty-four rounds are meant to be a continuous rattle,
    ///   and which are also the two records carrying `REFUSE_SAME_RESOURCE` in
    ///   the options word — the thing that stops twenty-four identical requests
    ///   stacking;
    /// - else neither, and the whole block is skipped. **No record is in this
    ///   arm**, so silence is unreachable in shipped data.
    ///
    /// It matters far beyond the LRMs: every `SRM`, `SSRM`, pulse laser (2 a
    /// cycle), `Torpedo`, `Inferno` and the flamer (10 a cycle) fires more than
    /// one projectile per press. A single-projectile weapon is unaffected, its
    /// only projectile always being its cycle's first.
    pub sound_once_per_cycle: bool,
    /// `+0x14`, the **impact effect** — the index into
    /// [`crate::effects::TABLE`] the projectile spawns where it dies.
    ///
    /// `-1` for a weapon that spawns nothing, which is exactly `NARC` and
    /// `cNARC`: a tagging round with no explosion is what a `NARC` is. The
    /// dataflow is a straight copy — `0x1006C870` puts it on the projectile at
    /// `+0x08` and `0x10011D88` reads it back on death, and **nothing else
    /// writes that field**.
    ///
    /// The semantics are self-evidencing across the corpus, which is what
    /// confirms the reading rather than the offset: `cTorpedo` selects a water
    /// explosion of its own, the flamer and both infernos share a persistent
    /// fire, `cNUKE` selects the large blast, and every laser family shares one
    /// impact while differing in everything else.
    pub impact_effect: i32,
    /// `+0x18` and `+0x1C`, the **two muzzle effects**, spawned at the firer's
    /// hardpoint the moment the shot leaves.
    ///
    /// Both are `-1` on the three weapons that flash nothing. They are visual
    /// only — every muzzle index the catalog uses is silent and none of them
    /// passes the effect table's damage gate — and they come in an A/B pair that
    /// a weapon family shares: 22 ballistic classes select `[23, 24]`, 24
    /// missile classes `[26, 27]`, 13 laser classes `[28, 29]`, the three PPCs
    /// `[30, 31]` and `cTorpedo` `[32, 33]`.
    pub muzzle_effects: [i32; 2],
    /// The weapon type at record `+0x10`, `0..=12`: the partition the catalog
    /// document records — large, medium and small laser (`0`, `1`, `2`),
    /// SRM (`3`), LRM and streak (`4`), ballistic (`5`), PPC (`6`), gauss
    /// (`7`), flamer (`8`), torpedo (`9`), `ArrowIV` (`10`), `NARC` (`12`);
    /// no record is `11`.
    ///
    /// **Its consumer is the projectile creator**, read on 2026-09-05 at
    /// `0x1006C7FC`: a projectile takes the first dead pool slot whose
    /// `+0x00` — the `BTHG` binding's halfword — equals this, and whose node
    /// is set, so the type chooses which authored projectile model the shot
    /// flies as, and a type the world bound no slot to fires nothing. The
    /// update's tail selects the missile trail on it (`0x10011906`: types
    /// `3`, `4`, `9`, `10`, `12`), the creator's spawn scatter and the AI's
    /// incoming-missile reader test the same five, and the creator gives a
    /// type-`5` round its tracer puff. See
    /// `docs/behavior/weapons-and-projectiles.md`, *What a projectile draws*.
    pub weapon_type: i32,
}

impl WeaponClass {
    /// The full cycle: counting phase plus held phase.
    #[must_use]
    pub fn cycle_ticks(&self) -> i32 {
        self.recycle_ticks + self.cadence_ticks
    }

    /// **First round to first round**, for a trigger held (or pressed again
    /// as soon as the weapon is ready): the recycle plus one cadence a
    /// projectile. A cycle's projectiles leave a cadence apart and the
    /// recycle counts from its last, so for a salvo (an LRM 20's twenty
    /// missiles) this is longer than [`Self::cycle_ticks`]; for a one-round
    /// weapon the two are equal. The balance pass's cycles are this (ADR
    /// 0176), and `update_slot` fires on it (a test measures every
    /// rebalanced record).
    #[must_use]
    pub fn period_ticks(&self) -> i32 {
        self.recycle_ticks + self.projectiles_per_cycle.max(1) * self.cadence_ticks
    }

    /// How far a projectile travels before its lifetime ends, absent gravity.
    ///
    /// Speed times lifetime, and it is the quantity a player would call the
    /// weapon's range. Reported rather than stored because the record holds the
    /// two factors and not the product.
    #[must_use]
    pub fn range_units(&self) -> f32 {
        self.projectile_speed * self.lifetime_ticks as f32
    }

    /// Whether a target at `distance` is inside this weapon's offered band.
    ///
    /// The recovered classifier at `0x10005309` returns four values - `3` below
    /// the minimum, `2` inside, `1` exactly at the maximum, `0` beyond - and its
    /// one caller accepts `1` and `2`. That is this predicate; the four-way return
    /// is recorded here rather than in the signature because nothing downstream
    /// distinguishes `1` from `2`.
    #[must_use]
    pub fn offers_at(&self, distance: f32) -> bool {
        distance >= self.minimum_range_units && distance <= self.maximum_range_units
    }

    /// Whether the **alpha-strike** selection offers this weapon at
    /// `distance`, which is band `2` of the range classifier alone.
    ///
    /// **One character from [`Self::offers_at`], and the character is the
    /// reading.** The classifier `0x10005309` answers `3` inside the minimum,
    /// `2` strictly inside the maximum, `1` exactly *on* the maximum and `0`
    /// beyond it. The common selection accepts `1` or `2`
    /// (`0x10005906`-`0x1000590C`), which is [`Self::offers_at`]; the
    /// alpha strike tests `!= 2` and skips (`0x10005ADC`), so a target sitting
    /// exactly on a weapon's maximum range is offered by one path and not by
    /// the other.
    ///
    /// It is a measure-zero difference in floating point and it is reproduced
    /// anyway, because the alternative is a predicate that says it is the
    /// original's and is not.
    #[must_use]
    pub fn alpha_strikes_at(&self, distance: f32) -> bool {
        distance >= self.minimum_range_units && distance < self.maximum_range_units
    }

    /// Whether a target at `distance` may be **locked** by this weapon.
    ///
    /// **Strictly outside the minimum**, where [`Self::offers_at`] accepts a
    /// target exactly at it. The lock update runs the radius test
    /// `0x10015760` twice (`0x1006D97D`, `0x1006D99C`): a target inside the
    /// minimum is refused, since that test answers `|d|^2 <= r^2`, and one
    /// inside the maximum passes. The two predicates therefore disagree at
    /// exactly the minimum range and nowhere else, and the recovered boundary
    /// is kept rather than folded into the other because the LRMs' 3,000-unit
    /// minimum is the one that ever matters.
    #[must_use]
    pub fn locks_at(&self, distance: f32) -> bool {
        distance > self.minimum_range_units && distance <= self.maximum_range_units
    }

    /// The launch velocity for a shot fired along `direction`.
    ///
    /// The direction is **normalised here**, because the original normalises it
    /// before scaling and a caller passing an unnormalised aim would otherwise
    /// change the projectile's speed. A direction of zero length has no
    /// bearing to fire along and yields a zero velocity rather than a NaN.
    #[must_use]
    pub fn launch_velocity(&self, direction: Vector3) -> Vector3 {
        let length =
            (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z)
                .sqrt();
        if length == 0.0 {
            return Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            };
        }
        Vector3 {
            x: self.projectile_speed * (direction.x / length),
            y: self.projectile_speed * (direction.y / length),
            z: self.projectile_speed * (direction.z / length),
        }
    }

    /// The constant acceleration a projectile of this class carries.
    ///
    /// Vertical only: the creator writes the horizontal pair as literal zeroes
    /// rather than leaving them alone, so a projectile never accelerates
    /// sideways whatever the map. `gravity` is the per-map quantity, which is
    /// authored and not a constant — see [`ClassicGravity`].
    #[must_use]
    pub fn launch_acceleration(&self, gravity: ClassicGravity) -> Vector3 {
        Vector3 {
            x: 0.0,
            y: if self.falls_under_gravity {
                gravity.signed()
            } else {
                0.0
            },
            z: 0.0,
        }
    }
}

/// Where a slot is in its cycle.
/// One weapon as a chassis mounts it: which catalog record, which fire group.
///
/// **A [`WeaponClass`] does not identify its record**, so the index is carried
/// rather than searched for: twenty of the sixty-six records are indistinguishable
/// by every field the class holds, because that is mostly what separates the clan
/// and Inner Sphere versions of a weapon. Anything that wants a weapon's *name* -
/// a HUD label, a loadout listing - has to start here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponMount {
    /// The catalog record the authored equipment code decoded to, or `None` for a
    /// class built by hand rather than looked up.
    pub catalog_index: Option<u32>,
    /// Which of the three fire groups the mount belongs to, from the `MEK`
    /// record's mount metadata.
    ///
    /// **Zero on every shipped weapon.** The constructor takes bits 8 through 11
    /// of the second word, accepts `0..=4` and maps anything larger to zero, and
    /// 1,362 of the archive's 1,376 weapon records hold `0xFFFFFFFF` there while
    /// the remaining fourteen hold only low values - so the extracted selector is
    /// zero throughout. Every Mech the archive ships therefore has its whole
    /// loadout in group 0, and the grouping is a lab decision the archive does not
    /// record. See `docs/formats/mek.md`.
    pub group: u8,
    /// Which body location the chassis mounts this weapon in, zero-based over the
    /// `MEK` record's own eight-record order: head, left torso, centre torso,
    /// right torso, left arm, right arm, left leg, right leg.
    ///
    /// **This is where the shot leaves from.** The original stores the firing
    /// object's scene node for this location before it creates the projectile, and
    /// the creator reports that node's position as the shot's origin — so a Mech's
    /// arm weapons fire from its arms. The chassis authors one origin per location;
    /// see `mercs_assets::chassis_model::ChassisModel::fire_origins`.
    ///
    /// **This project's join before `RULE` version 98**: the first location
    /// holding the code, a leg weapon in its leg. The runtime reads a mount's
    /// location through [`Self::location_under`] and its join
    /// ([`crate::mek_join`]); this field alone is what a reader with no
    /// runtime sees (the HUD's columns, which the two joins never part).
    ///
    /// `None` for a class built by hand.
    pub location: Option<u8>,
    /// **Both original builds' join** (`RULE` version 98,
    /// [`crate::mek_join::MekJoin::Original`]): the last location holding
    /// the code, a leg weapon stored as its side torso. Differs from
    /// [`Self::location`] on five of the archive's 1,370 weapon records.
    ///
    /// `None` for a class built by hand.
    pub original_location: Option<u8>,
    pub class: WeaponClass,
    /// The `MEK` weapon record's equipment code, `class * 100 + instance`,
    /// which is what a critical assignment names and what the critical
    /// handler matches a weapon instance by (`+0x2C` at `0x10036B49`).
    /// Zero for a mount built without a record.
    pub equipment_code: u16,
}

impl WeaponMount {
    /// A mount with no catalog identity and no group, for a class built by hand.
    #[must_use]
    pub fn ungrouped(class: WeaponClass) -> Self {
        Self {
            catalog_index: None,
            group: 0,
            location: None,
            original_location: None,
            class,
            equipment_code: 0,
        }
    }

    /// **Where this weapon is mounted under `join`**: [`Self::location`]
    /// under the join before `RULE` version 98, [`Self::original_location`]
    /// under both original builds'.
    #[must_use]
    pub fn location_under(&self, join: crate::mek_join::MekJoin) -> Option<u8> {
        match join {
            crate::mek_join::MekJoin::FirstMatch => self.location,
            crate::mek_join::MekJoin::Original => self.original_location,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotPhase {
    /// Ready and not firing.
    Ready,
    /// Emitting projectiles; the accumulator is counting toward the cadence.
    Firing,
    /// Cycle complete, waiting out the recycle delay.
    Recycling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponSlot {
    /// What is mounted here, including its catalog identity and fire group.
    pub mount: WeaponMount,
    pub phase: SlotPhase,
    /// Cadence remainder, preserved across updates.
    pub accumulator: i32,
    pub projectiles_remaining: i32,
    /// Absolute tick the recycle began.
    pub recycle_started: i32,
    /// Whether a fresh trigger press is available.
    ///
    /// A launcher that does not repeat needs a trigger **edge**, not a level:
    /// without this it would re-arm the instant its recycle finished and fire
    /// forever on a held trigger, which is precisely the behaviour that
    /// distinguishes it from a laser.
    pub armed: bool,
    /// Whether a critical hit has destroyed this weapon (`0x10036C99`: the
    /// instance's first word zeroed, `+8` set to `-1`, `+0x38` set). A
    /// destroyed weapon never fires again.
    pub destroyed: bool,
    /// The target this cycle's projectiles were launched at, latched when
    /// the cycle opened.
    ///
    /// **Sampled once per firing cycle, not per projectile** — the four
    /// creation paths write it beside `slot[+0x24]` and `slot[+0x10]`
    /// (`0x1006D489` and its three siblings), which is where a cycle
    /// begins. So breaking a lock mid-salvo does not disarm the missiles
    /// already committed, and a lock made mid-salvo does not arm them.
    ///
    /// The value is the target handle's own, which is the id
    /// [`crate::projectiles::Target::actor`] carries — so a projectile can
    /// find its target in the same slice the collision pass uses.
    pub latched_target: Option<u32>,
    /// **The point the cycle's next projectile converges on**: taken when the
    /// cycle opens and **refreshed on every tick a shot leaves**, from the aim
    /// as it stands then.
    ///
    /// Corrected 2026-09-19. This used to be sampled once per cycle, on the
    /// reading that a cycle's shots go where the cycle was aimed. The
    /// original's creator casts the aim ray for every projectile
    /// (`0x1006C940` → `0x1006DD6D`), so a missile volley swept across the
    /// ground lands across it, and a burst follows the pilot's hands. With
    /// the point held, every missile of an LRM 20 flew to where the first
    /// was aimed, and their impacts crowded one another out of the pool.
    ///
    /// `None` under `Convergence::Classic`, and under it nothing downstream
    /// reads this. See [`crate::convergence`].
    pub latched_aim_point: Option<crate::movement::Vector3>,
    /// **An anti-missile slot parked by `TOGGLE_AMS`** (the original's
    /// state 4, `RULE` 112): its detector does not run and the update
    /// advances nothing until the toggle wakes it. Only a ready slot parks,
    /// and only a parked one wakes ([`crate::anti_missile`]).
    pub parked: bool,
    /// **The rounds one unit of this weapon's ammunition fires** (`RULE`
    /// 138, [`crate::machine_gun_rounds`]): 1 for every weapon, 3 for a
    /// machine gun under `MachineGunRounds::Three`. The cycle's projectile
    /// is the unit's first round; the rest are owed.
    pub rounds_a_unit: i32,
    /// Ticks between rounds in the current unit. RULE 139 derives this
    /// from the mounted cycle, while 138 always used 20.
    pub round_spacing_ticks: i32,
    /// The rounds of the last unit still to leave (`RULE` 138).
    pub rounds_owed: i32,
    /// The Mech's tick the next owed round leaves on (`RULE` 138).
    pub next_round_tick: i32,
    /// **The weapon's groups, a bit a group** (bit 0 group 1), read only
    /// under `RULE` 142 ([`crate::group_keys::GroupKeys::Shared`], ADR 0282),
    /// where a weapon may be in several groups or in none. Seeded from the
    /// mount's one group ([`crate::group_keys::set_of`]), so a Mech nobody
    /// has set flies as it did; the launch puts a saved set here, the grid
    /// cursor's toggle changes it in flight. Under every other rule the
    /// mount's [`WeaponMount::group`] is the weapon's group and this is
    /// unread.
    pub groups: u8,
}

impl WeaponSlot {
    /// The mounted weapon's class, which is what a firing cycle reads.
    #[must_use]
    pub fn class(&self) -> &WeaponClass {
        &self.mount.class
    }

    #[must_use]
    pub fn new(mount: WeaponMount) -> Self {
        Self {
            mount,
            phase: SlotPhase::Ready,
            accumulator: 0,
            projectiles_remaining: 0,
            recycle_started: 0,
            armed: true,
            destroyed: false,
            latched_target: None,
            latched_aim_point: None,
            parked: false,
            rounds_a_unit: 1,
            round_spacing_ticks: crate::machine_gun_rounds::ROUND_SPACING_TICKS,
            rounds_owed: 0,
            next_round_tick: 0,
            groups: crate::group_keys::set_of(mount.group),
        }
    }

    /// **Whether this weapon is in `group`**: its set under `RULE` 142
    /// (`shared`, [`Self::groups`]), else its mount's one group.
    #[must_use]
    pub fn in_group(&self, group: u8, shared: bool) -> bool {
        if shared {
            u32::from(group) < 8 && self.groups & (1 << group) != 0
        } else {
            self.mount.group == group
        }
    }
}

/// What one update produced.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct FiringOutcome {
    /// Projectiles emitted this update. The loop can emit several, and a
    /// one-shot-per-frame implementation would change burst duration, heat and
    /// ammunition use.
    pub shots: i32,
    pub heat: f32,
    /// The cycle stopped because the bin was empty.
    ///
    /// Distinct from simply firing nothing: it says the trigger was live and the
    /// weapon had nothing to give, which is what a HUD would want to report.
    pub cancelled_for_ammunition: bool,
    /// The slot completed its cycle and entered recycle this update.
    pub cycle_completed: bool,
}

impl FiringOutcome {
    /// The cadence remainder each of this update's shots was emitted at,
    /// oldest first.
    ///
    /// A projectile's lifetime is initialised from the record **adjusted by
    /// this**, so every shot of a multi-shot update needs its own value and not
    /// the slot's final one. They are reconstructed rather than recorded: the
    /// loop subtracts the cadence once per shot, so the remainder at the `i`th
    /// of `n` shots is the final accumulator plus `(n - 1 - i)` cadences. That
    /// is exact, and it keeps the firing loop free of a buffer sized by a
    /// projectile count no record bounds.
    pub fn shot_remainders(
        self,
        final_accumulator: i32,
        cadence_ticks: i32,
    ) -> impl Iterator<Item = i32> {
        let shots = self.shots;
        (0..shots).map(move |index| final_accumulator + (shots - 1 - index) * cadence_ticks)
    }
}

/// What a cycle opening latches: the lock's target for a guided weapon,
/// and nothing at all for any other.
///
/// **The guard is the class's `+0x28`** (`0x1006D850`), so a direct-fire
/// weapon carries no target however good the pilot's lock is.
fn latched(slot: &WeaponSlot, missile_lock: Option<u32>) -> Option<u32> {
    if slot.mount.class.guided {
        missile_lock
    } else {
        None
    }
}

/// Open a firing cycle on one slot: the four writes every path that starts a
/// cycle makes, in the original's own order.
///
/// `0x1006D4F2` does them for every ready weapon of the cursor's group (read
/// as the one weapon a group command landed on until ADR 0241) and
/// `0x1006D615` for every ready weapon at once; they were written twice here
/// before the alpha strike needed a third copy. `RULE` 119's sweep
/// ([`crate::ai_group_fire::sweep`]) is the fourth caller.
///
/// **The armed flag is not among them.** It is this project's per-slot trigger
/// edge, where the original's one-shot guard is the Mech-wide fire latch at
/// `+0xE40` bit 0, so it belongs to the trigger's own branch and not to the
/// cycle.
pub(crate) fn open_cycle(
    slot: &mut WeaponSlot,
    missile_lock: Option<u32>,
    aim_point: Option<crate::movement::Vector3>,
) {
    slot.phase = SlotPhase::Firing;
    slot.projectiles_remaining = slot.mount.class.projectiles_per_cycle;
    slot.accumulator = 0;
    slot.latched_target = latched(slot, missile_lock);
    slot.latched_aim_point = aim_point;
}

/// **The alpha strike, `0x1006D615`**: open a firing cycle on every slot that
/// is ready, and on nothing else.
///
/// The fifth of the weapon update's five input commands, on control block
/// `+0x2D`, which the shipped `GAMEKEY.MAP` binds to `SHIFT+p` under the name
/// `FIRE_ALL_WEAPONS`. Unlike the three group commands it is a **one-shot**
/// that clears itself rather than a held key, so it arrives here as an edge.
///
/// **It asks one question and only one: is the weapon ready.** There is no
/// heat test, no range band and no ammunition test anywhere in the routine,
/// where every other firing path in the module asks at least one of them. A
/// pilot who presses it commits the whole loadout and takes whatever heat
/// comes, which is what an alpha strike is. Ammunition is still spent by the
/// cadence loop as each cycle runs, and a bin that empties cancels that
/// weapon's cycle exactly as it does on any other path.
///
/// Returns how many cycles it opened, which is zero on a Mech whose every
/// weapon is recycling.
///
/// See `docs/behavior/weapons-and-projectiles.md`, *The fifth byte is an alpha
/// strike, and it is a player command*.
pub fn alpha_strike(
    slots: &mut [WeaponSlot],
    missile_lock: Option<u32>,
    aim_point: Option<crate::movement::Vector3>,
) -> usize {
    let mut opened = 0;
    for slot in slots.iter_mut() {
        // `slot+0x08 != 1` skips: the phase is the only gate, and a slot a
        // critical hit destroyed carries `-1` there rather than the ready `1`,
        // an AMS parked by `TOGGLE_AMS` its `4`.
        if slot.phase != SlotPhase::Ready || slot.destroyed || slot.parked {
            continue;
        }
        open_cycle(slot, missile_lock, aim_point);
        opened += 1;
    }
    opened
}

/// **The group volley — a departure, and the owner's**: open a firing cycle on
/// every ready weapon of one group at once.
///
/// **The module has no such routine**, and 2026-09-11 read the whole weapon
/// dispatch to be sure. All four of its group commands — `FIRE_WEAPON_GROUP`'s
/// `+0x27` and the three group bytes `+0x28`, `+0x29`, `+0x2A` — reach
/// `0x1006D4F2`, which advances the weapon cursor and opens a cycle on **the
/// one slot it landed on**. The only routine that opens more than one is
/// [`alpha_strike`], which has a single caller and no group filter. The fire
/// latch clears only when no command at all is held, so holding a group key
/// repeats that one weapon rather than walking the group. So the module gives a
/// pilot one weapon of a group, or every weapon on the Mech, and nothing
/// between.
///
/// **The owner asked for the thing in between**, 2026-09-11, and he is the
/// authority on what this game should play like: with the group-fire toggle on,
/// a group command fires its whole group together. That is what every modern
/// game of this shape means by *group fire*, it is the only reading of the
/// module's own message a pilot will expect, and it is what makes five groups
/// on five mouse buttons worth having.
///
/// **It is this project's own rule and it is levered**, `MERCS_GROUP_FIRE=classic`
/// keeping the recovered one-at-a-time whatever the toggle says. See
/// `docs/divergences-from-the-original.md`.
///
/// The gate is [`alpha_strike`]'s and for the same reason: a slot is taken when
/// it is ready and not destroyed, and nothing asks about heat, range or
/// ammunition, because the cadence loop spends the ammunition and cancels a dry
/// cycle exactly as it does on any other path.
///
/// **It opens the volley; the held key sustains it.** Every slot of the held
/// group takes the group as its trigger, so [`update_slot`]'s recycling arm
/// re-opens each one the moment its own recycle elapses — each weapon at its
/// own rate, and a weapon whose record clears `repeats_on_hold` waiting for a
/// fresh press as it does on every other path. That sustain is the **module's**
/// rule rather than a second departure: its slot loop re-fires a weapon whose
/// recycle has ended whenever a group command byte is held
/// (`0x1006C113`-`0x1006C196`). The only reason a pilot never saw a whole group
/// do it is that the module never puts more than one weapon of a group into the
/// cycle to begin with.
///
/// Returns how many cycles it opened, which is zero on a group whose every
/// weapon is recycling.
///
/// `shared` is `RULE` 142's: the group's members are the weapons whose set
/// holds it ([`WeaponSlot::in_group`]), so a weapon in several groups opens
/// with any of them, once.
pub fn group_volley(
    slots: &mut [WeaponSlot],
    group: u8,
    shared: bool,
    missile_lock: Option<u32>,
    aim_point: Option<crate::movement::Vector3>,
) -> usize {
    let mut opened = 0;
    for slot in slots.iter_mut() {
        if !slot.in_group(group, shared) || slot.phase != SlotPhase::Ready || slot.destroyed {
            continue;
        }
        open_cycle(slot, missile_lock, aim_point);
        opened += 1;
    }
    opened
}

/// Advance one slot by `delta_ticks`.
///
/// `trigger` is whether the group is held this update. A slot that finishes
/// recycling with the trigger still held returns directly to firing, which is
/// what makes a held trigger repeat on a fixed period.
pub fn update_slot(
    slot: &mut WeaponSlot,
    trigger: bool,
    absolute_ticks: i32,
    delta_ticks: u32,
    supply: &mut crate::ammunition::Supply<'_>,
    missile_lock: Option<u32>,
    aim_point: Option<crate::movement::Vector3>,
) -> FiringOutcome {
    let mut outcome = FiringOutcome::default();
    // **A destroyed weapon does nothing, the cycle it was part-way through
    // included.** The critical hit writes `-1` over the original's phase word
    // (`0x10036C99`), which is none of the three phases below, so the rest of
    // a twenty-missile cycle dies with the launcher. `destroyed` is that `-1`
    // here, and refusing the trigger alone would let the cycle play out.
    if slot.destroyed {
        slot.projectiles_remaining = 0;
        return outcome;
    }
    if !trigger {
        slot.armed = true;
    }

    match slot.phase {
        SlotPhase::Ready => {
            if trigger && slot.armed {
                open_cycle(slot, missile_lock, aim_point);
                slot.armed = false;
            }
        }
        SlotPhase::Recycling => {
            if absolute_ticks - slot.recycle_started >= slot.mount.class.recycle_ticks {
                // Ready again. A held trigger re-enters firing immediately on a
                // repeating weapon; otherwise the slot waits, ready but
                // inactive, until the trigger is released and pressed again.
                //
                // The transition consumes this update: the cadence does not
                // begin counting until the next one, which is what makes the
                // full period exactly recycle plus cadence rather than one tick
                // short of it.
                if trigger && slot.mount.class.repeats_on_hold {
                    open_cycle(slot, missile_lock, aim_point);
                } else {
                    slot.phase = SlotPhase::Ready;
                }
                return outcome;
            }
        }
        SlotPhase::Firing => {}
    }

    if slot.phase == SlotPhase::Firing {
        // **Each shot takes the point cast on its own tick**, where one was:
        // the original aims every projectile as it is created
        // (`0x1006C940`), so a cycle's point is refreshed rather than kept
        // from the trigger's tick.
        if aim_point.is_some() {
            slot.latched_aim_point = aim_point;
        }
        slot.accumulator += delta_ticks as i32;
        // The cadence loop can emit several projectiles in one update and
        // preserves the overshoot.
        while slot.accumulator >= slot.mount.class.cadence_ticks && slot.projectiles_remaining > 0 {
            // **An empty bin cancels the cycle, it does not skip a projectile.**
            // The original's firing callback returns zero and the loop breaks out
            // of the whole cycle, which is why a dry launcher goes quiet rather
            // than stuttering. One round per projectile.
            if !supply.spend() {
                outcome.cancelled_for_ammunition = true;
                slot.projectiles_remaining = 0;
                break;
            }
            slot.projectiles_remaining -= 1;
            slot.accumulator -= slot.mount.class.cadence_ticks;
            outcome.shots += 1;
            outcome.heat += slot.mount.class.heat_per_shot;
        }
        if slot.projectiles_remaining <= 0 {
            slot.phase = SlotPhase::Recycling;
            slot.recycle_started = absolute_ticks;
            outcome.cycle_completed = true;
        }
    }

    outcome
}

/// **How a mounted weapon class is paced** (wave 5, `RULE` version 81; the
/// owner's departure for Enhanced). A rule above the recovery: the catalog's
/// records are never edited, and [`paced`] derives the class a mount takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponPace {
    /// The records as recovered, every class untouched. Classic, and every
    /// recording made before `RULE` version 81.
    Recovered,
    /// The owner's: Gauss rifles and PPCs fly three times as fast over a
    /// third of the lifetime (the same reach), and an autocannon's whole
    /// firing cycle is MechWarrior 5's tier-1 cooldown for its calibre.
    /// Enhanced's column at `RULE` 81 to 95, and the balance pass's control.
    Retimed,
    /// **The owner's balance pass** (`RULE` 96, ADR 0176; Enhanced's column
    /// at 96 to 102, and the range pass's control): everything
    /// [`Self::Retimed`] does, then each record's row of [`REBALANCED`],
    /// keyed by catalog index.
    Rebalanced,
    /// **The owner's range pass** (`RULE` 103, ADR 0205; item 14 as he
    /// answered it; Enhanced's column from 103): everything
    /// [`Self::Rebalanced`] does, then each record's row of [`RANGED`],
    /// keyed by catalog index.
    Ranged,
}

impl WeaponPace {
    /// Whether the balance pass's rows ([`REBALANCED`]) are laid, so its
    /// inert Gauss bins hold: [`Self::Rebalanced`], and [`Self::Ranged`]
    /// over it.
    #[must_use]
    pub const fn lays_the_balance_pass(self) -> bool {
        matches!(self, Self::Rebalanced | Self::Ranged)
    }
}

/// **One record's change under [`WeaponPace::Rebalanced`]** (ADR 0176),
/// laid over the class [`WeaponPace::Retimed`] derives. A field left `None`
/// (or `false`) keeps the retimed value. Keyed by catalog index, with the
/// record's name beside it (a test holds the two together), so a row never
/// depends on a value another row changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rebalance {
    /// The catalog record ([`crate::weapon_catalog::CATALOG`]'s index).
    pub index: u32,
    /// The record's identifier, as the catalog spells it.
    pub name: &'static str,
    /// The damage of one round, beam or missile.
    pub damage: Option<f32>,
    /// The firing cycle in ticks, **first round to first round**
    /// ([`WeaponClass::period_ticks`]: the recycle plus one cadence a
    /// projectile); the recycle takes the cycle less the salvo's cadences,
    /// so the salvo's ripple and its count stay the retimed ones.
    pub cycle_ticks: Option<i32>,
    /// The firing heat of one shot.
    pub heat_per_shot: Option<f32>,
    /// The range the class is offered at becomes its reach,
    /// `projectile_speed * lifetime_ticks` of the retimed class.
    pub range_to_reach: bool,
    /// A critical hit on the record's ammunition bin empties it and does
    /// nothing else: no damage, no explosion, no destruction (the cue and
    /// the message stay).
    pub inert_ammunition: bool,
}

/// A row that changes nothing yet; each row of [`REBALANCED`] sets what it
/// changes over it.
const fn row(index: u32, name: &'static str) -> Rebalance {
    Rebalance {
        index,
        name,
        damage: None,
        cycle_ticks: None,
        heat_per_shot: None,
        range_to_reach: false,
        inert_ammunition: false,
    }
}

/// A rebalanced autocannon (`docs/BALANCE_PROPOSAL_BALLISTICS.md`): its
/// round's damage raised until its sustained damage a second per ton of gun
/// matches the AC/5's 0.42, its retimed cycle kept.
const fn cannon(index: u32, name: &'static str, damage: f32) -> Rebalance {
    Rebalance {
        damage: Some(damage),
        ..row(index, name)
    }
}

/// A rebalanced Gauss rifle (`docs/BALANCE_PROPOSAL_BALLISTICS.md`):
/// offered only as far as its slug flies, and its ammunition inert; its
/// damage and retimed cycle kept.
const fn gauss(index: u32, name: &'static str) -> Rebalance {
    Rebalance {
        range_to_reach: true,
        inert_ammunition: true,
        ..row(index, name)
    }
}

/// MechWarrior 5's tier-1 cycles at 181 ticks a second, first round to
/// first round (`docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`): an LRM's 4.0 s,
/// an SRM 4's or 6's 3.4 s (the Clan Streak SRM 4 and 6 take it, MW5
/// listing none), an SRM 2's 2.8 s and a Streak SRM 2's 2.4 s.
const LRM_CYCLE: i32 = 724;
const SRM_CYCLE: i32 = 615;
const SRM2_CYCLE: i32 = 507;
const STREAK2_CYCLE: i32 = 434;
/// The machine gun's cycle, 0.33 s, and its round's damage.
const MACHINE_GUN_CYCLE: i32 = 60;
const MACHINE_GUN_DAMAGE: f32 = 0.5;
/// The pulse lasers' cycles: MechWarrior 5's tier-1 ratio to the standard
/// laser of the size (small 1.25, medium 1.54, large 1.51) on this game's
/// standard laser; 1.17, 1.29 and 1.39 s.
const SMALL_PULSE_CYCLE: i32 = 211;
const MEDIUM_PULSE_CYCLE: i32 = 234;
const LARGE_PULSE_CYCLE: i32 = 251;

/// A rebalanced missile launcher (the other weapons proposal, *Missiles*):
/// its cycle MechWarrior 5's tier-1 cooldown for its size, its missiles'
/// count, ripple and damage kept.
const fn launcher(index: u32, name: &'static str, cycle: i32) -> Rebalance {
    Rebalance {
        cycle_ticks: Some(cycle),
        ..row(index, name)
    }
}

/// A rebalanced LRM: an LRM's 4.0 s cycle, and tabletop's firing heat a
/// salvo spread over its missiles (2, 4, 5 and 6 for the LRM 5, 10, 15
/// and 20), where the records carry none.
const fn lrm(index: u32, name: &'static str, heat_a_missile: f32) -> Rebalance {
    Rebalance {
        heat_per_shot: Some(heat_a_missile),
        ..launcher(index, name, LRM_CYCLE)
    }
}

/// A rebalanced machine gun: half a point a round on a 0.33 s cycle.
const fn machine_gun(index: u32, name: &'static str) -> Rebalance {
    Rebalance {
        damage: Some(MACHINE_GUN_DAMAGE),
        cycle_ticks: Some(MACHINE_GUN_CYCLE),
        ..row(index, name)
    }
}

/// A rebalanced pulse laser: its two pulses, cadence, damage and heat
/// kept, its cycle the size's.
const fn pulse(index: u32, name: &'static str, cycle: i32) -> Rebalance {
    launcher(index, name, cycle)
}

/// A rebalanced PPC: its bolt's damage raised, its retimed cycle, speed,
/// heat and the heat it puts into the target kept.
const fn ppc(index: u32, name: &'static str, damage: f32) -> Rebalance {
    Rebalance {
        damage: Some(damage),
        ..row(index, name)
    }
}

/// **The balance pass's table** (`RULE` 96, ADR 0176), one row a changed
/// record, keyed by catalog index with its name beside it.
///
/// **The ballistics** (`docs/BALANCE_PROPOSAL_BALLISTICS.md`, the owner's
/// approval of 2026-11-06): every AC/10 (standard, Ultra and LB-X, Inner
/// Sphere and Clan) at 15 a round and every AC/20 at 28, their retimed
/// cycles of 3.00 and 4.80 s kept; the AC/2s and AC/5s keep MechWarrior 5's
/// 2 and 5 and take no row. The two Gauss rifles are offered to their reach
/// (96,750 units, 967 m, where the records offer 182,000) and their
/// ammunition is inert.
///
/// **The other weapons** (`docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`, the
/// owner's approval of 2026-11-06): every LRM, SRM and Streak at
/// MechWarrior 5's tier-1 cycle for its size (each salvo's ripple kept),
/// the LRMs with tabletop's heat a salvo; both machine guns at 0.5 a round
/// every 0.33 s; the six pulse lasers at MechWarrior 5's ratio to the
/// standard laser; the PPC and ER PPC at 15 a bolt and the Clan ER PPC at
/// 22.5. The infernos, the standard and ER lasers, Arrow IV, the torpedo,
/// the flamer, NARC and AMS take no row.
pub const REBALANCED: &[Rebalance] = &[
    // The ballistics: the AC/10s.
    cannon(47, "AC10", 15.0),
    cannon(50, "LBAC10", 15.0),
    cannon(14, "cLBAC10", 15.0),
    cannon(18, "cuAC10", 15.0),
    // The ballistics: the AC/20s.
    cannon(48, "AC20", 28.0),
    cannon(15, "cLBAC20", 28.0),
    cannon(19, "cuAC20", 28.0),
    // The ballistics: the Gauss rifles.
    gauss(44, "GAUSS"),
    gauss(11, "cGAUSS"),
    // The other weapons: the LRMs, 4.0 s and heat 6, 5, 4 and 2 a salvo.
    lrm(35, "LRM20", 6.0 / 20.0),
    lrm(36, "LRM15", 5.0 / 15.0),
    lrm(37, "LRM10", 4.0 / 10.0),
    lrm(38, "LRM5", 2.0 / 5.0),
    lrm(0, "cLRM20", 6.0 / 20.0),
    lrm(1, "cLRM15", 5.0 / 15.0),
    lrm(2, "cLRM10", 4.0 / 10.0),
    lrm(3, "cLRM5", 2.0 / 5.0),
    // The other weapons: the SRMs and Streaks.
    launcher(39, "SRM6", SRM_CYCLE),
    launcher(40, "SRM4", SRM_CYCLE),
    launcher(41, "SRM2", SRM2_CYCLE),
    launcher(4, "cSRM6", SRM_CYCLE),
    launcher(5, "cSRM4", SRM_CYCLE),
    launcher(6, "cSRM2", SRM2_CYCLE),
    launcher(42, "SSRM2", STREAK2_CYCLE),
    launcher(9, "cSSRM2", STREAK2_CYCLE),
    launcher(8, "cSSRM4", SRM_CYCLE),
    launcher(7, "cSSRM6", SRM_CYCLE),
    // The other weapons: the machine guns.
    machine_gun(43, "MGun"),
    machine_gun(10, "cMGun"),
    // The other weapons: the pulse lasers.
    pulse(59, "MPLAS", MEDIUM_PULSE_CYCLE),
    pulse(26, "cMPLAS", MEDIUM_PULSE_CYCLE),
    pulse(60, "SPLAS", SMALL_PULSE_CYCLE),
    pulse(27, "cSPLAS", SMALL_PULSE_CYCLE),
    pulse(58, "LPLAS", LARGE_PULSE_CYCLE),
    pulse(25, "cLPLAS", LARGE_PULSE_CYCLE),
    // The other weapons: the PPCs.
    ppc(53, "PPC", 15.0),
    ppc(52, "erPPC", 15.0),
    ppc(21, "cerPPC", 22.5),
];

/// The record's row of [`REBALANCED`], if it has one.
#[must_use]
pub fn rebalance(index: u32) -> Option<&'static Rebalance> {
    REBALANCED.iter().find(|row| row.index == index)
}

/// **One record's change under [`WeaponPace::Ranged`]** (ADR 0205), laid
/// over the class [`WeaponPace::Rebalanced`] derives. A field left `None`
/// (or `false`) keeps the rebalanced value. Keyed by catalog index, with
/// the record's name beside it, as [`Rebalance`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranging {
    /// The catalog record ([`crate::weapon_catalog::CATALOG`]'s index).
    pub index: u32,
    /// The record's identifier, as the catalog spells it.
    pub name: &'static str,
    /// The balance pass's cycle is dropped: the recycle and cadence go
    /// back to the retimed class's, which for a missile launcher is the
    /// record's (the original's cycle, first round to first round).
    pub record_cycle: bool,
    /// The balance pass's damage is dropped: one round's damage goes back
    /// to the retimed class's, the record's.
    pub record_damage: bool,
    /// The firing heat of a whole cycle, spread evenly over its
    /// projectiles (each shot's heat is this over their count).
    pub salvo_heat: Option<f32>,
    /// The ticks between a salvo's projectiles (the ripple), laid last; the
    /// recycle takes the difference, so the cycle first round to first
    /// round ([`WeaponClass::period_ticks`]) stays what the fields above
    /// left it.
    pub cadence_ticks: Option<i32>,
}

/// A row that changes nothing yet; each row of [`RANGED`] sets what it
/// changes over it.
const fn ranging(index: u32, name: &'static str) -> Ranging {
    Ranging {
        index,
        name,
        record_cycle: false,
        record_damage: false,
        salvo_heat: None,
        cadence_ticks: None,
    }
}

/// The LRM 20's ripple, the ticks between its missiles: the record's 11
/// (0.06 s), which the LRM 15 and 10 take under L-B.
const LRM20_RIPPLE: i32 = 11;

/// An LRM under L-B: the original's cycle (the record's), the balance
/// pass's tabletop heat a salvo kept.
const fn ranged_lrm(index: u32, name: &'static str) -> Ranging {
    Ranging {
        record_cycle: true,
        ..ranging(index, name)
    }
}

/// An LRM 15 or 10 under L-B: the original's cycle, and its missiles
/// rippled as the LRM 20's, so a salvo places the bursts of one LRM 20's.
const fn rippled_lrm(index: u32, name: &'static str) -> Ranging {
    Ranging {
        cadence_ticks: Some(LRM20_RIPPLE),
        ..ranged_lrm(index, name)
    }
}

/// An SRM or Streak under S-A: the original's cycle (the record's), and
/// tabletop's firing heat a salvo.
const fn ranged_srm(index: u32, name: &'static str, salvo_heat: f32) -> Ranging {
    Ranging {
        record_cycle: true,
        salvo_heat: Some(salvo_heat),
        ..ranging(index, name)
    }
}

/// A PPC under P-B: the recovered bolt (the record's), its retimed speed,
/// lifetime and cycle, its heat and the heat it puts into the target kept.
const fn ranged_ppc(index: u32, name: &'static str) -> Ranging {
    Ranging {
        record_damage: true,
        ..ranging(index, name)
    }
}

/// **The range pass's table** (`RULE` 103, ADR 0205), one row a changed
/// record, keyed by catalog index with its name beside it: the owner's
/// answers to `docs/BALANCE_PROPOSAL_RANGE.md` (checklist 22, `2f6f540f`).
///
/// - **L-B**, the LRMs: every LRM back on the original's cycle (15.22,
///   13.82, 12.49 and 9.24 s for the LRM 20, 15, 10 and 5), the balance
///   pass's heat kept (6, 5, 4 and 2 a salvo); the LRM 15s and 10s rippled
///   at the LRM 20's 11 ticks, the recycle taking the difference. The LRM
///   5 is kept with the rest, on its original 9.24 s (his answer to the
///   proposal's sixth question).
/// - **S-A**, the SRMs and Streaks: the original's cycle (9.99, 7.99 and
///   6.50 s for the SRM 6, 4 and 2; 8.50 s for both Streak 2s, 8.99 and
///   7.49 for the Clan Streak 4 and 6) and tabletop's heat a salvo (4, 3
///   and 2; the Streaks the same). The Clan SRMs' records are the Inner
///   Sphere's to the field, so their rows are too.
/// - **P-B**, the PPCs: the recovered bolt, 10 for the PPC and ER PPC and
///   15 for the Clan ER PPC.
///
/// **G-A** (the AC/20 at 4.80 s, the LB-X AC/10 at 3.00 s) is the balance
/// pass's as built and takes no row. Reach (his R-B) is its own item: no
/// row changes a speed, a lifetime or an offered range.
pub const RANGED: &[Ranging] = &[
    // L-B: the LRMs on the original's cycles, the 15s and 10s rippled.
    ranged_lrm(35, "LRM20"),
    rippled_lrm(36, "LRM15"),
    rippled_lrm(37, "LRM10"),
    ranged_lrm(38, "LRM5"),
    ranged_lrm(0, "cLRM20"),
    rippled_lrm(1, "cLRM15"),
    rippled_lrm(2, "cLRM10"),
    ranged_lrm(3, "cLRM5"),
    // S-A: the SRMs and Streaks on the original's cycles, tabletop's heat.
    ranged_srm(39, "SRM6", 4.0),
    ranged_srm(40, "SRM4", 3.0),
    ranged_srm(41, "SRM2", 2.0),
    ranged_srm(4, "cSRM6", 4.0),
    ranged_srm(5, "cSRM4", 3.0),
    ranged_srm(6, "cSRM2", 2.0),
    ranged_srm(42, "SSRM2", 2.0),
    ranged_srm(9, "cSSRM2", 2.0),
    ranged_srm(8, "cSSRM4", 3.0),
    ranged_srm(7, "cSSRM6", 4.0),
    // P-B: the PPCs at the recovered bolt.
    ranged_ppc(53, "PPC"),
    ranged_ppc(52, "erPPC"),
    ranged_ppc(21, "cerPPC"),
];

/// The record's row of [`RANGED`], if it has one.
#[must_use]
pub fn range_row(index: u32) -> Option<&'static Ranging> {
    RANGED.iter().find(|row| row.index == index)
}

/// The speed factor of a retimed Gauss rifle or PPC; its lifetime divides by
/// the same, so speed times lifetime (the reach) stays as recovered.
pub const RETIMED_SPEED_FACTOR: i32 = 3;

/// An autocannon's retimed full cycle (`recycle_ticks + cadence_ticks`) by
/// the damage of one round: MechWarrior 5's tier-1 cooldowns of 0.6, 1.5, 3.0
/// and 4.8 s at 181 ticks a second.
pub const RETIMED_AUTOCANNON_CYCLES: [(f32, i32); 4] =
    [(2.0, 109), (5.0, 272), (10.0, 543), (20.0, 869)];

/// The `weapon_type` of a ballistic record (autocannon and machine gun).
const BALLISTIC_TYPE: i32 = 5;
/// The `weapon_type` of a PPC.
const PPC_TYPE: i32 = 6;
/// The `weapon_type` of a Gauss rifle.
const GAUSS_TYPE: i32 = 7;
/// The impact effect an autocannon's round has; the machine guns and the
/// anti-missile systems, also ballistic, have 5.
const AUTOCANNON_IMPACT: i32 = 11;

/// **The class a mount takes under `pace`.** `Recovered` returns it as it
/// is. `Retimed` changes three families and leaves the rest: a Gauss rifle
/// or PPC (`weapon_type` 7 or 6) takes three times the speed and a third of
/// the lifetime, rounded to the nearest tick; an autocannon (`weapon_type`
/// 5 with impact effect 11) takes a recycle that makes its full cycle the
/// target for its round's damage, keeping its own cadence. `Rebalanced`
/// retimes, then lays the record's row of [`REBALANCED`] over the result,
/// found by `catalog_index` (a class built by hand, `None`, takes no row).
/// `Ranged` is `Rebalanced`, then the record's row of [`RANGED`] over that.
///
/// **Apply it once, to a recovered class**: the retiming's autocannon cycle
/// is matched on the recovered damage, and a second application would
/// retime a Gauss rifle again.
#[must_use]
pub fn paced(class: WeaponClass, catalog_index: Option<u32>, pace: WeaponPace) -> WeaponClass {
    match pace {
        WeaponPace::Recovered => class,
        WeaponPace::Retimed => retimed(class),
        WeaponPace::Rebalanced => {
            let retimed = retimed(class);
            match catalog_index.and_then(rebalance) {
                Some(row) => rebalanced(retimed, row),
                None => retimed,
            }
        }
        WeaponPace::Ranged => {
            let retimed = retimed(class);
            let balanced = match catalog_index.and_then(rebalance) {
                Some(row) => rebalanced(retimed, row),
                None => retimed,
            };
            match catalog_index.and_then(range_row) {
                Some(row) => ranged(retimed, balanced, row),
                None => balanced,
            }
        }
    }
}

/// A rebalanced class `balanced` with `row` laid over it, `retimed` the
/// class the balance pass was laid over (what a dropped field goes back
/// to). The cycle and damage first, the heat, then the ripple.
fn ranged(retimed: WeaponClass, balanced: WeaponClass, row: &Ranging) -> WeaponClass {
    let mut class = balanced;
    if row.record_cycle {
        class.recycle_ticks = retimed.recycle_ticks;
        class.cadence_ticks = retimed.cadence_ticks;
    }
    if row.record_damage {
        class.damage_per_projectile = retimed.damage_per_projectile;
    }
    if let Some(heat) = row.salvo_heat {
        class.heat_per_shot = heat / class.projectiles_per_cycle.max(1) as f32;
    }
    if let Some(cadence) = row.cadence_ticks {
        let period = class.period_ticks();
        class.cadence_ticks = cadence;
        class.recycle_ticks = period - class.projectiles_per_cycle.max(1) * cadence;
    }
    class
}

/// A retimed class with `row` laid over it.
fn rebalanced(class: WeaponClass, row: &Rebalance) -> WeaponClass {
    let mut class = class;
    if let Some(damage) = row.damage {
        class.damage_per_projectile = damage;
    }
    if let Some(cycle) = row.cycle_ticks {
        class.recycle_ticks = cycle - class.projectiles_per_cycle.max(1) * class.cadence_ticks;
    }
    if let Some(heat) = row.heat_per_shot {
        class.heat_per_shot = heat;
    }
    if row.range_to_reach {
        class.maximum_range_units = class.range_units();
    }
    class
}

/// `Retimed`'s change to a recovered class; see [`paced`].
fn retimed(class: WeaponClass) -> WeaponClass {
    match class.weapon_type {
        GAUSS_TYPE | PPC_TYPE => WeaponClass {
            projectile_speed: class.projectile_speed * RETIMED_SPEED_FACTOR as f32,
            lifetime_ticks: (class.lifetime_ticks as f32 / RETIMED_SPEED_FACTOR as f32).round()
                as i32,
            ..class
        },
        BALLISTIC_TYPE if class.impact_effect == AUTOCANNON_IMPACT => {
            match RETIMED_AUTOCANNON_CYCLES
                .iter()
                .find(|(damage, _)| *damage == class.damage_per_projectile)
            {
                Some((_, cycle)) => WeaponClass {
                    recycle_ticks: cycle - class.cadence_ticks,
                    ..class
                },
                None => class,
            }
        }
        _ => class,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three weapons whose measured separations confirmed the recycle
    /// field, reduced to the fields that matter here.
    fn laser(recycle: i32, cadence: i32, heat: f32) -> WeaponClass {
        WeaponClass {
            recycle_ticks: recycle,
            cadence_ticks: cadence,
            projectiles_per_cycle: 1,
            heat_per_shot: heat,
            target_heat_payload: 0.0,
            damage_per_projectile: 8.0,
            lifetime_ticks: 1_000,
            // The laser family's recovered speed, shared by all nine of them.
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: f32::MAX,
            falls_under_gravity: false,
            guided: false,
            ammunition_per_ton: -1,
            player_selectable: true,
            repeats_on_hold: true,
            // A fixture weapon is silent: the recovered rule is that a
            // non-positive resource means the firing path plays nothing.
            sound_resource: 0,
            sound_once_per_cycle: true,
            // A fixture spawns no effect; -1 is what NARC authors.
            impact_effect: -1,
            muzzle_effects: [-1, -1],
            weapon_type: 0,
        }
    }

    #[test]
    fn the_cycle_is_the_two_phases_summed() {
        assert_eq!(laser(72, 60, 1.0).cycle_ticks(), 132);
        assert_eq!(laser(90, 60, 2.5).cycle_ticks(), 150);
        assert_eq!(laser(108, 60, 6.0).cycle_ticks(), 168);
    }

    /// The difference test that confirmed the recycle field: three weapons
    /// sharing a cadence differ only through it.
    #[test]
    fn weapons_sharing_a_cadence_differ_only_through_the_recycle_field() {
        let small = laser(72, 60, 1.0).cycle_ticks();
        let medium = laser(90, 60, 2.5).cycle_ticks();
        let large = laser(108, 60, 6.0).cycle_ticks();
        assert_eq!(medium - small, 18);
        assert_eq!(large - medium, 18);
    }

    /// A held trigger repeats on the full cycle, which is the only thing that
    /// measures the engine rather than the operator.
    #[test]
    fn a_held_trigger_repeats_on_the_full_cycle() {
        let class = laser(108, 60, 6.0);
        let mut slot = WeaponSlot::new(WeaponMount::ungrouped(class));
        let mut shot_ticks = Vec::new();
        for tick in 0..1_000 {
            let outcome = update_slot(
                &mut slot,
                true,
                tick,
                1,
                &mut crate::ammunition::Supply::NotRequired,
                None,
                None,
            );
            if outcome.shots > 0 {
                shot_ticks.push(tick);
            }
        }
        assert!(shot_ticks.len() > 4, "{shot_ticks:?}");
        let gaps: Vec<i32> = shot_ticks.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(
            gaps.iter().all(|&g| g == class.cycle_ticks()),
            "gaps {gaps:?} should all be {}",
            class.cycle_ticks()
        );
    }

    /// A launcher that does not repeat fires once and then waits, however long
    /// the trigger is held. Clicking one measures the operator, not the engine.
    #[test]
    fn a_non_repeating_launcher_fires_once_per_press() {
        let mut slot = WeaponSlot::new(WeaponMount::ungrouped(WeaponClass {
            repeats_on_hold: false,
            // A fixture weapon is silent: the recovered rule is that a
            // non-positive resource means the firing path plays nothing.
            sound_resource: 0,
            sound_once_per_cycle: true,
            // A fixture spawns no effect; -1 is what NARC authors.
            impact_effect: -1,
            muzzle_effects: [-1, -1],
            weapon_type: 0,
            ..laser(100, 10, 1.0)
        }));
        let mut shots = 0;
        for tick in 0..2_000 {
            shots += update_slot(
                &mut slot,
                true,
                tick,
                1,
                &mut crate::ammunition::Supply::NotRequired,
                None,
                None,
            )
            .shots;
        }
        assert_eq!(shots, 1, "a held trigger repeated a launcher");
    }

    /// The loop emits several projectiles inside one update and preserves the
    /// overshoot. A one-shot-per-frame implementation changes burst duration,
    /// heat and ammunition use.
    ///
    /// The reconstructed per-shot remainders must be exactly what the loop
    /// passed through, because a projectile's lifetime is adjusted by them. The
    /// last one is the slot's final accumulator; each earlier one is a further
    /// cadence past the threshold (was
    /// `each_shot_of_an_update_reports_the_remainder_it_was_emitted_at`, the
    /// same update).
    #[test]
    fn one_update_can_emit_several_projectiles_and_keeps_the_remainder() {
        let mut slot = WeaponSlot::new(WeaponMount::ungrouped(WeaponClass {
            projectiles_per_cycle: 20,
            cadence_ticks: 11,
            ..laser(2_534, 11, 0.0)
        }));
        let outcome = update_slot(
            &mut slot,
            true,
            0,
            100,
            &mut crate::ammunition::Supply::NotRequired,
            None,
            None,
        );
        assert_eq!(outcome.shots, 9, "expected floor(100 / 11) projectiles");
        assert_eq!(slot.accumulator, 100 - 9 * 11);
        let remainders: Vec<i32> = outcome
            .shot_remainders(slot.accumulator, slot.mount.class.cadence_ticks)
            .collect();
        assert_eq!(
            remainders.len(),
            outcome.shots as usize,
            "each_shot_of_an_update_reports_the_remainder_it_was_emitted_at"
        );
        assert_eq!(
            *remainders.last().unwrap(),
            slot.accumulator,
            "each_shot_of_an_update_reports_the_remainder_it_was_emitted_at"
        );
        assert_eq!(
            remainders,
            vec![89, 78, 67, 56, 45, 34, 23, 12, 1],
            "each_shot_of_an_update_reports_the_remainder_it_was_emitted_at"
        );
    }

    /// **A critical hit part-way through a cycle ends the cycle**: no further
    /// projectile, heat or round comes out of a launcher that is gone.
    #[test]
    fn a_weapon_destroyed_mid_cycle_emits_nothing_more() {
        let mut slot = WeaponSlot::new(WeaponMount::ungrouped(WeaponClass {
            projectiles_per_cycle: 20,
            cadence_ticks: 11,
            ..laser(2_534, 11, 1.0)
        }));
        let supply = &mut crate::ammunition::Supply::NotRequired;
        let first = update_slot(&mut slot, true, 0, 33, supply, None, None);
        assert_eq!(first.shots, 3);
        assert_eq!(slot.projectiles_remaining, 17);

        slot.destroyed = true;
        let after = update_slot(&mut slot, false, 33, 100, supply, None, None);
        assert_eq!(after.shots, 0);
        assert_eq!(after.heat, 0.0);
        assert_eq!(slot.projectiles_remaining, 0);
    }

    /// An update that emitted nothing reports no remainders, so a caller can
    /// drive the spawn loop off this alone.
    #[test]
    fn an_update_that_fired_nothing_reports_no_remainders() {
        let mut slot = WeaponSlot::new(WeaponMount::ungrouped(laser(100, 60, 1.0)));
        let outcome = update_slot(
            &mut slot,
            true,
            0,
            1,
            &mut crate::ammunition::Supply::NotRequired,
            None,
            None,
        );
        assert_eq!(outcome.shots, 0);
        assert_eq!(outcome.shot_remainders(slot.accumulator, 60).count(), 0);
    }

    #[test]
    fn heat_accrues_once_per_projectile() {
        let mut slot = WeaponSlot::new(WeaponMount::ungrouped(WeaponClass {
            projectiles_per_cycle: 4,
            heat_per_shot: 2.5,
            target_heat_payload: 0.0,
            ..laser(500, 10, 2.5)
        }));
        let outcome = update_slot(
            &mut slot,
            true,
            0,
            100,
            &mut crate::ammunition::Supply::NotRequired,
            None,
            None,
        );
        assert_eq!(outcome.shots, 4);
        assert_eq!(outcome.heat, 10.0);
        assert!(outcome.cycle_completed);
    }

    #[test]
    fn releasing_the_trigger_leaves_the_slot_ready_rather_than_firing() {
        let class = laser(20, 10, 1.0);
        let mut slot = WeaponSlot::new(WeaponMount::ungrouped(class));
        for tick in 0..40 {
            update_slot(
                &mut slot,
                tick < 5,
                tick,
                1,
                &mut crate::ammunition::Supply::NotRequired,
                None,
                None,
            );
        }
        assert_eq!(slot.phase, SlotPhase::Ready);
    }

    /// **A weapon family shares one speed and differs by lifetime**, and that is
    /// how the catalog encodes range. These are the three energy weapons whose
    /// recycle separations were measured against a running game, with their own
    /// recovered speed and lifetimes — so the ranges below are the archive's,
    /// not this test's.
    ///
    /// It is the structural check that confirms the speed reading: if `+0x3C`
    /// were some other quantity there would be no reason for all three to hold
    /// 280 while their lifetimes ran 90, 181 and 362.
    #[test]
    fn range_is_speed_times_lifetime_and_a_family_differs_only_in_lifetime() {
        let energy = |lifetime| WeaponClass {
            lifetime_ticks: lifetime,
            ..laser(108, 60, 6.0)
        };
        assert_eq!(energy(90).projectile_speed, 280.0, "cerSLAS");
        assert_eq!(energy(181).projectile_speed, 280.0, "cerMLAS");
        assert_eq!(energy(362).projectile_speed, 280.0, "cerLLAS");

        assert_eq!(energy(90).range_units(), 25_200.0);
        assert_eq!(energy(181).range_units(), 50_680.0);
        assert_eq!(energy(362).range_units(), 101_360.0);

        // Doubling the lifetime doubles the range, which is the whole of the
        // relationship and the reason neither factor is a free choice.
        assert_eq!(energy(362).range_units(), energy(181).range_units() * 2.0);
    }

    /// The direction is normalised before it is scaled, so an aim vector that is
    /// not a unit vector cannot change the projectile's speed.
    #[test]
    fn launch_velocity_normalises_its_direction() {
        let class = laser(108, 60, 6.0);
        let long = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 17.0,
        };
        let velocity = class.launch_velocity(long);
        assert!((velocity.z - 280.0).abs() < 1e-3, "{velocity:?}");
        assert_eq!(velocity.x, 0.0);

        let speed = |v: Vector3| (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
        let diagonal = class.launch_velocity(Vector3 {
            x: 3.0,
            y: 0.0,
            z: 4.0,
        });
        assert!((speed(diagonal) - 280.0).abs() < 1e-3, "{diagonal:?}");

        // No bearing to fire along, so no velocity — and not a NaN.
        let none = class.launch_velocity(Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        });
        assert_eq!(speed(none), 0.0);
    }

    /// **Acceleration is vertical or nothing.** The creator writes the
    /// horizontal pair as literal zeroes, so no map makes a projectile curve
    /// sideways, and only the ten records carrying the flag fall at all.
    #[test]
    fn only_a_weapon_with_the_fall_flag_accelerates_and_only_downward() {
        let gravity = ClassicGravity::MULTIPLIER_ONE;
        let flat = laser(108, 60, 6.0);
        assert_eq!(
            flat.launch_acceleration(gravity),
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0
            },
            "a laser flies flat"
        );

        let falling = WeaponClass {
            falls_under_gravity: true,
            guided: false,
            ammunition_per_ton: -1,
            player_selectable: true,
            ..flat
        };
        let acceleration = falling.launch_acceleration(gravity);
        assert_eq!(acceleration.x, 0.0);
        assert_eq!(acceleration.z, 0.0);
        assert!(acceleration.y < 0.0, "downward");
        assert_eq!(acceleration.y, gravity.signed());

        // Per-map, not constant: a lighter world drops a machine-gun round more
        // slowly, and the record's flag is unchanged by it.
        let light = ClassicGravity::from_authored(52_428);
        assert!(falling.launch_acceleration(light).y > acceleration.y);
        assert_eq!(flat.launch_acceleration(light).y, 0.0);
    }

    /// Three slots, so an alpha strike has something to be selective about.
    fn three_slots() -> Vec<WeaponSlot> {
        (0..3)
            .map(|_| WeaponSlot::new(WeaponMount::ungrouped(laser(108, 1, 4.0))))
            .collect()
    }

    /// **The alpha strike opens a cycle on every ready weapon**, which is the
    /// whole of `0x1006D615`.
    #[test]
    fn an_alpha_strike_opens_a_cycle_on_every_ready_weapon() {
        let mut slots = three_slots();
        assert_eq!(alpha_strike(&mut slots, None, None), 3);
        for slot in &slots {
            assert_eq!(slot.phase, SlotPhase::Firing);
            assert_eq!(
                slot.projectiles_remaining,
                slot.mount.class.projectiles_per_cycle
            );
            assert_eq!(slot.accumulator, 0);
        }
    }

    /// **And on nothing else.** A weapon already firing, one recycling and one
    /// a critical hit destroyed are all left where they are: the phase is the
    /// only gate the routine has, and a destroyed slot carries `-1` in the
    /// field it reads.
    #[test]
    fn an_alpha_strike_passes_over_a_weapon_that_is_not_ready() {
        let mut slots = three_slots();
        slots[0].phase = SlotPhase::Recycling;
        slots[1].destroyed = true;
        slots[2].phase = SlotPhase::Firing;
        slots[2].projectiles_remaining = 1;
        assert_eq!(alpha_strike(&mut slots, None, None), 0);
        assert_eq!(slots[0].phase, SlotPhase::Recycling);
        assert!(slots[1].destroyed);
        assert_eq!(
            slots[2].projectiles_remaining, 1,
            "a cycle already running is not restarted under it"
        );
    }

    /// **It asks nothing about heat, range or ammunition**, where every other
    /// firing path in the module asks at least one of them. Nothing here can
    /// even express those questions, and that is the point: the routine takes
    /// no distance, no heat and no bin.
    ///
    /// The check that this is not vacuous is the signature — a caller cannot
    /// pass a heat or a range to it — so what is pinned is that a Mech whose
    /// heat is already past any tolerance still fires everything.
    #[test]
    fn an_alpha_strike_fires_a_red_hot_mech() {
        let mut slots = three_slots();
        // The hottest a weapon record's tolerance ever reaches is 65, and the
        // shutdown threshold is above it; this is past both.
        let opened = alpha_strike(&mut slots, None, None);
        assert_eq!(opened, 3, "no heat is consulted, because none is passed");
    }

    /// A guided weapon latches the lock and a direct-fire one does not, on the
    /// same rule every other cycle opening follows.
    #[test]
    fn an_alpha_strike_latches_a_lock_for_a_guided_weapon_only() {
        let mut slots = three_slots();
        slots[1].mount.class.guided = true;
        alpha_strike(&mut slots, Some(0x0207), None);
        assert_eq!(slots[0].latched_target, None);
        assert_eq!(slots[1].latched_target, Some(0x0207));
        assert_eq!(slots[2].latched_target, None);
    }

    /// **Every catalog record under `Retimed`**: Gauss and PPC at three times
    /// the speed over a third of the lifetime with the reach kept, each
    /// autocannon (plain, Ultra, LB-X, both builds) at its calibre's cycle
    /// with its own cadence, and nothing else changed; `Recovered` changes
    /// nothing. A record that fits no rule is caught as unchanged.
    #[test]
    fn retiming_changes_only_gauss_ppcs_and_autocannons() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at};
        let (mut gauss, mut ppcs, mut cannons) = (0, 0, 0);
        for index in 0..CATALOG_LEN as u32 {
            let entry = entry_at(index).expect("a record");
            let class = entry.class;
            assert_eq!(
                paced(class, Some(index), WeaponPace::Recovered),
                class,
                "{}",
                entry.name
            );
            let retimed = paced(class, Some(index), WeaponPace::Retimed);
            match (class.weapon_type, class.impact_effect) {
                (7 | 6, _) => {
                    if class.weapon_type == 7 {
                        gauss += 1;
                    } else {
                        ppcs += 1;
                    }
                    assert_eq!(
                        retimed.projectile_speed,
                        class.projectile_speed * 3.0,
                        "{}",
                        entry.name
                    );
                    assert_eq!(
                        retimed.lifetime_ticks,
                        (class.lifetime_ticks as f32 / 3.0).round() as i32,
                        "{}",
                        entry.name
                    );
                    // The reach stays, to the rounding of a third of a tick
                    // at the new speed.
                    assert!(
                        (retimed.range_units() - class.range_units()).abs()
                            <= retimed.projectile_speed / 2.0,
                        "{}",
                        entry.name
                    );
                    assert_eq!(
                        WeaponClass {
                            projectile_speed: class.projectile_speed,
                            lifetime_ticks: class.lifetime_ticks,
                            ..retimed
                        },
                        class,
                        "{} changes only speed and lifetime",
                        entry.name
                    );
                }
                (5, 11) => {
                    cannons += 1;
                    let target = match class.damage_per_projectile as i32 {
                        2 => 109,
                        5 => 272,
                        10 => 543,
                        20 => 869,
                        other => panic!("{} holds damage {other}", entry.name),
                    };
                    assert_eq!(retimed.cycle_ticks(), target, "{}", entry.name);
                    assert_eq!(retimed.cadence_ticks, class.cadence_ticks, "{}", entry.name);
                    assert_eq!(
                        WeaponClass {
                            recycle_ticks: class.recycle_ticks,
                            ..retimed
                        },
                        class,
                        "{} changes only its recycle",
                        entry.name
                    );
                }
                _ => assert_eq!(retimed, class, "{} is unchanged", entry.name),
            }
        }
        // Gauss: GAUSS and cGAUSS; PPC: PPC, erPPC and cerPPC.
        assert_eq!((gauss, ppcs), (2, 3));
        assert!(
            cannons >= 12,
            "plain, Ultra and LB-X of both builds: {cannons}"
        );
    }

    /// The named classes of the rule, by record: the machine guns and AMS
    /// (ballistic with impact 5), the lasers and the missiles stay as
    /// recovered.
    #[test]
    fn retiming_names_its_classes() {
        use crate::weapon_catalog::{entry_at, index_of};
        let class = |name: &str| entry_at(index_of(name).expect(name)).expect(name).class;
        for name in ["GAUSS", "cGAUSS", "PPC", "erPPC", "cerPPC"] {
            let c = class(name);
            let r = paced(c, index_of(name), WeaponPace::Retimed);
            assert_eq!(r.projectile_speed, c.projectile_speed * 3.0, "{name}");
            assert_eq!(r.maximum_range_units, c.maximum_range_units, "{name}");
        }
        for (name, cycle) in [("AC2", 109), ("AC5", 272), ("AC10", 543), ("AC20", 869)] {
            assert_eq!(
                paced(class(name), index_of(name), WeaponPace::Retimed).cycle_ticks(),
                cycle,
                "{name}"
            );
        }
        for name in [
            "MGun", "cMGun", "AMS", "cAMS", "MLAS", "cerLLAS", "LRM20", "SRM6",
        ] {
            if let Some(index) = index_of(name) {
                let c = entry_at(index).unwrap().class;
                assert_eq!(paced(c, Some(index), WeaponPace::Retimed), c, "{name}");
            }
        }
    }

    /// **Every autocannon record under the balance pass**
    /// (`docs/BALANCE_PROPOSAL_BALLISTICS.md`'s *Every autocannon record*):
    /// its round's damage by the table, its cycle the retimed one by its
    /// recovered calibre, and nothing else changed from `Retimed`; the 14
    /// records are every ballistic class with impact 11 that is not a Gauss
    /// rifle.
    #[test]
    fn the_balance_pass_sets_each_autocannons_round() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at, index_of};
        let table: [(&str, u32, i32, f32); 14] = [
            ("AC2", 45, 109, 2.0),
            ("AC5", 46, 272, 5.0),
            ("AC10", 47, 543, 15.0),
            ("AC20", 48, 869, 28.0),
            ("uAC5", 49, 272, 5.0),
            ("LBAC10", 50, 543, 15.0),
            ("cLBAC2", 12, 109, 2.0),
            ("cLBAC5", 13, 272, 5.0),
            ("cLBAC10", 14, 543, 15.0),
            ("cLBAC20", 15, 869, 28.0),
            ("cuAC2", 16, 109, 2.0),
            ("cuAC5", 17, 272, 5.0),
            ("cuAC10", 18, 543, 15.0),
            ("cuAC20", 19, 869, 28.0),
        ];
        for (name, index, cycle, damage) in table {
            assert_eq!(index_of(name), Some(index), "{name}");
            let class = entry_at(index).unwrap().class;
            let retimed = paced(class, Some(index), WeaponPace::Retimed);
            let rebalanced = paced(class, Some(index), WeaponPace::Rebalanced);
            assert_eq!(rebalanced.cycle_ticks(), cycle, "{name}");
            assert_eq!(rebalanced.damage_per_projectile, damage, "{name}");
            assert_eq!(
                WeaponClass {
                    damage_per_projectile: retimed.damage_per_projectile,
                    ..rebalanced
                },
                retimed,
                "{name} changes only its damage"
            );
            // Retimed keeps the recovered damage: the control.
            assert_eq!(
                retimed.damage_per_projectile, class.damage_per_projectile,
                "{name}"
            );
        }
        let cannons = (0..CATALOG_LEN as u32)
            .filter(|&i| {
                let c = entry_at(i).unwrap().class;
                c.impact_effect == AUTOCANNON_IMPACT && c.weapon_type != GAUSS_TYPE
            })
            .count();
        assert_eq!(cannons, table.len(), "every autocannon is in the table");
    }

    /// **The Gauss rifles under the balance pass**: offered to their reach,
    /// the retimed class's speed times lifetime (450 x 215 = 96,750 units),
    /// where the records and the retiming offer 182,000; damage, cycle,
    /// speed and lifetime the retimed ones; their ammunition inert in the
    /// table and nothing else's.
    #[test]
    fn the_balance_pass_offers_the_gauss_to_its_reach() {
        use crate::weapon_catalog::{entry_at, index_of};
        for name in ["GAUSS", "cGAUSS"] {
            let index = index_of(name).unwrap();
            let class = entry_at(index).unwrap().class;
            let retimed = paced(class, Some(index), WeaponPace::Retimed);
            let rebalanced = paced(class, Some(index), WeaponPace::Rebalanced);
            assert_eq!(class.maximum_range_units, 182_000.0, "{name}");
            assert_eq!(retimed.maximum_range_units, 182_000.0, "{name}");
            assert_eq!(rebalanced.maximum_range_units, 96_750.0, "{name}");
            assert_eq!(
                rebalanced.maximum_range_units,
                rebalanced.range_units(),
                "{name}"
            );
            assert!(rebalanced.offers_at(96_000.0), "{name} at 960 m");
            assert!(!rebalanced.offers_at(97_000.0), "{name} at 970 m");
            assert!(retimed.offers_at(97_000.0), "{name} retimed at 970 m");
            assert_eq!(
                WeaponClass {
                    maximum_range_units: retimed.maximum_range_units,
                    ..rebalanced
                },
                retimed,
                "{name} changes only its offered range"
            );
            assert!(rebalance(index).unwrap().inert_ammunition, "{name}");
        }
        let inert: Vec<_> = REBALANCED
            .iter()
            .filter(|row| row.inert_ammunition)
            .map(|row| row.name)
            .collect();
        assert_eq!(inert, ["GAUSS", "cGAUSS"]);
    }

    /// **`Rebalanced` is `Retimed` with the table's rows laid over it**
    /// (`RULE` 96, ADR 0176): a record with no row, and a class built by
    /// hand (no index), take exactly the retimed class; each row's name is
    /// its index's record, and no record has two rows.
    #[test]
    fn rebalanced_is_retimed_with_its_rows() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at};
        for index in 0..CATALOG_LEN as u32 {
            let class = entry_at(index).expect("a record").class;
            let retimed = paced(class, Some(index), WeaponPace::Retimed);
            assert_eq!(paced(class, None, WeaponPace::Rebalanced), retimed);
            if rebalance(index).is_none() {
                assert_eq!(paced(class, Some(index), WeaponPace::Rebalanced), retimed);
            }
        }
        for (at, row) in REBALANCED.iter().enumerate() {
            let entry = entry_at(row.index).expect("a record");
            assert_eq!(entry.name, row.name, "row {at}'s index names its record");
            assert!(
                REBALANCED[at + 1..]
                    .iter()
                    .all(|other| other.index != row.index),
                "{} has one row",
                row.name
            );
        }
    }

    /// The record's recovered, retimed and rebalanced classes, by name.
    fn three_paces(name: &str, index: u32) -> [WeaponClass; 3] {
        use crate::weapon_catalog::{entry_at, index_of};
        assert_eq!(index_of(name), Some(index), "{name}");
        let class = entry_at(index).unwrap().class;
        [
            WeaponPace::Recovered,
            WeaponPace::Retimed,
            WeaponPace::Rebalanced,
        ]
        .map(|pace| paced(class, Some(index), pace))
    }

    /// **Every missile launcher under the balance pass**
    /// (`docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`, *Missiles*): its recycle
    /// the proposal's, so first round to first round is MechWarrior 5's
    /// tier-1 cycle; an LRM's heat a salvo tabletop's; nothing else changed
    /// from `Retimed`, which keeps the records. The 18 are every record
    /// with a missile's impact (3), the infernos (impact 10) left out.
    #[test]
    fn the_balance_pass_retimes_each_missile_launcher() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at};
        // Name, index, recycle today, recycle proposed, cycle, heat a salvo.
        let table: [(&str, u32, i32, i32, i32, f32); 18] = [
            ("LRM20", 35, 2534, 504, 724, 6.0),
            ("LRM15", 36, 2172, 394, 724, 5.0),
            ("LRM10", 37, 1810, 274, 724, 4.0),
            ("LRM5", 38, 1448, 499, 724, 2.0),
            ("cLRM20", 0, 2534, 504, 724, 6.0),
            ("cLRM15", 1, 2172, 394, 724, 5.0),
            ("cLRM10", 2, 1810, 274, 724, 4.0),
            ("cLRM5", 3, 1448, 499, 724, 2.0),
            ("SRM6", 39, 1448, 255, 615, 6.0),
            ("SRM4", 40, 1267, 435, 615, 4.0),
            ("SRM2", 41, 1086, 417, 507, 4.0),
            ("cSRM6", 4, 1448, 255, 615, 6.0),
            ("cSRM4", 5, 1267, 435, 615, 4.0),
            ("cSRM2", 6, 1086, 417, 507, 4.0),
            ("SSRM2", 42, 1448, 344, 434, 4.0),
            ("cSSRM2", 9, 1448, 344, 434, 4.0),
            ("cSSRM4", 8, 1448, 435, 615, 4.0),
            ("cSSRM6", 7, 1086, 345, 615, 6.0),
        ];
        for (name, index, today, recycle, cycle, salvo_heat) in table {
            let [recovered, retimed, rebalanced] = three_paces(name, index);
            assert_eq!(retimed, recovered, "{name}: Retimed keeps the record");
            assert_eq!(recovered.recycle_ticks, today, "{name}");
            assert_eq!(rebalanced.recycle_ticks, recycle, "{name}");
            assert_eq!(rebalanced.period_ticks(), cycle, "{name}");
            let salvo = rebalanced.heat_per_shot * rebalanced.projectiles_per_cycle as f32;
            assert!((salvo - salvo_heat).abs() < 1e-4, "{name}: {salvo}");
            let lrm = name.contains("LRM");
            // The LRMs carried no heat; every other launcher keeps its own.
            assert_eq!(recovered.heat_per_shot == 0.0, lrm, "{name}");
            assert_eq!(
                WeaponClass {
                    recycle_ticks: retimed.recycle_ticks,
                    heat_per_shot: retimed.heat_per_shot,
                    ..rebalanced
                },
                retimed,
                "{name} changes only its recycle and heat"
            );
        }
        let launchers = (0..CATALOG_LEN as u32)
            .filter(|&i| entry_at(i).unwrap().class.impact_effect == 3)
            .count();
        assert_eq!(launchers, table.len(), "every launcher is in the table");
    }

    /// **The machine guns under the balance pass** (*Machine guns*): half a
    /// point a round on a 60-tick cycle (recycle 11 to 49, cadence 11), 1.51
    /// a second where the records do 8.23; nothing else changed. The two
    /// are every ballistic record with impact 5 that does damage (AMS does
    /// none).
    #[test]
    fn the_balance_pass_slows_the_machine_guns() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at};
        let table = [("MGun", 43), ("cMGun", 10)];
        for (name, index) in table {
            let [recovered, retimed, rebalanced] = three_paces(name, index);
            assert_eq!(retimed, recovered, "{name}");
            assert_eq!((recovered.recycle_ticks, recovered.cadence_ticks), (11, 11));
            assert_eq!(recovered.damage_per_projectile, 1.0, "{name}");
            assert_eq!(rebalanced.recycle_ticks, 49, "{name}");
            assert_eq!(rebalanced.period_ticks(), 60, "{name}");
            assert_eq!(rebalanced.damage_per_projectile, 0.5, "{name}");
            let per_second =
                rebalanced.damage_per_projectile * 181.0 / rebalanced.period_ticks() as f32;
            assert!((per_second - 1.51).abs() < 0.01, "{name}: {per_second}");
            assert_eq!(
                WeaponClass {
                    recycle_ticks: retimed.recycle_ticks,
                    damage_per_projectile: retimed.damage_per_projectile,
                    ..rebalanced
                },
                retimed,
                "{name} changes only its recycle and damage"
            );
        }
        let guns = (0..CATALOG_LEN as u32)
            .filter(|&i| {
                let c = entry_at(i).unwrap().class;
                c.weapon_type == BALLISTIC_TYPE
                    && c.impact_effect == 5
                    && c.damage_per_projectile > 0.0
            })
            .count();
        assert_eq!(guns, table.len());
    }

    /// **The pulse lasers under the balance pass** (*Pulse lasers*): the
    /// proposal's recycle, so a cycle of 1.17, 1.29 and 1.39 s; their two
    /// pulses, cadence, damage and heat kept. The six are every laser (type
    /// 0 to 2) that fires two pulses a cycle.
    #[test]
    fn the_balance_pass_paces_each_pulse_laser() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at};
        // Name, index, recycle today, recycle proposed, cycle.
        let table: [(&str, u32, i32, i32, i32); 6] = [
            ("MPLAS", 59, 36, 212, 234),
            ("cMPLAS", 26, 36, 212, 234),
            ("SPLAS", 60, 18, 189, 211),
            ("cSPLAS", 27, 18, 189, 211),
            ("LPLAS", 58, 45, 131, 251),
            ("cLPLAS", 25, 45, 131, 251),
        ];
        for (name, index, today, recycle, cycle) in table {
            let [recovered, retimed, rebalanced] = three_paces(name, index);
            assert_eq!(retimed, recovered, "{name}");
            assert_eq!(recovered.projectiles_per_cycle, 2, "{name}");
            assert_eq!(recovered.recycle_ticks, today, "{name}");
            assert_eq!(rebalanced.recycle_ticks, recycle, "{name}");
            assert_eq!(rebalanced.period_ticks(), cycle, "{name}");
            assert_eq!(
                WeaponClass {
                    recycle_ticks: retimed.recycle_ticks,
                    ..rebalanced
                },
                retimed,
                "{name} changes only its recycle"
            );
        }
        let pulses = (0..CATALOG_LEN as u32)
            .filter(|&i| {
                let c = entry_at(i).unwrap().class;
                (0..=2).contains(&c.weapon_type) && c.projectiles_per_cycle == 2
            })
            .count();
        assert_eq!(pulses, table.len());
    }

    /// **The PPCs under the balance pass** (*PPCs*): the PPC and ER PPC at
    /// 15 a bolt, the Clan ER PPC at 22.5; the retimed bolt's speed and
    /// lifetime, the cycle, the heat and the heat put into the target kept.
    #[test]
    fn the_balance_pass_raises_each_ppcs_bolt() {
        for (name, index, today, damage) in [
            ("PPC", 53, 10.0, 15.0),
            ("erPPC", 52, 10.0, 15.0),
            ("cerPPC", 21, 15.0, 22.5),
        ] {
            let [recovered, retimed, rebalanced] = three_paces(name, index);
            assert_eq!(recovered.damage_per_projectile, today, "{name}");
            assert_eq!(retimed.damage_per_projectile, today, "{name}");
            assert_eq!(rebalanced.damage_per_projectile, damage, "{name}");
            assert_eq!(rebalanced.period_ticks(), 474, "{name}: 2.62 s");
            assert_eq!(
                WeaponClass {
                    damage_per_projectile: retimed.damage_per_projectile,
                    ..rebalanced
                },
                retimed,
                "{name} changes only its damage"
            );
        }
    }

    /// **The table holds the two proposals' records and no other**: the 9
    /// ballistics and the other weapons' 29, so every record named in
    /// neither (the standard and ER lasers, the infernos, Arrow IV, the
    /// torpedo, the flamer, NARC, AMS, the AC/2s and AC/5s) is the retimed
    /// class under the balance pass (`rebalanced_is_retimed_with_its_rows`).
    #[test]
    fn the_balance_pass_names_its_records() {
        let mut names: Vec<_> = REBALANCED.iter().map(|row| row.name).collect();
        names.sort_unstable();
        let mut expected = vec![
            "AC10", "LBAC10", "cLBAC10", "cuAC10", "AC20", "cLBAC20", "cuAC20", "GAUSS", "cGAUSS",
            "LRM20", "LRM15", "LRM10", "LRM5", "cLRM20", "cLRM15", "cLRM10", "cLRM5", "SRM6",
            "SRM4", "SRM2", "cSRM6", "cSRM4", "cSRM2", "SSRM2", "cSSRM2", "cSSRM4", "cSSRM6",
            "MGun", "cMGun", "MPLAS", "cMPLAS", "SPLAS", "cSPLAS", "LPLAS", "cLPLAS", "PPC",
            "erPPC", "cerPPC",
        ];
        expected.sort_unstable();
        assert_eq!(names, expected);
    }

    /// **Every rebalanced record fires on its cycle in the firing loop**:
    /// `update_slot` driven as a pilot drives it (the trigger held, and let
    /// go for one update after each cycle so a weapon that does not repeat
    /// on a held trigger takes the next press), the gaps between each
    /// cycle's first rounds are the row's cycle, and the heat is the
    /// rebalanced heat a shot for every shot. A salvo's twenty
    /// missiles do not make its cycle longer than the row says.
    #[test]
    fn every_rebalanced_record_fires_on_its_cycle() {
        use crate::weapon_catalog::entry_at;
        for row in REBALANCED {
            let class = paced(
                entry_at(row.index).unwrap().class,
                Some(row.index),
                WeaponPace::Rebalanced,
            );
            let mut slot = WeaponSlot::new(WeaponMount::ungrouped(class));
            let mut firsts = Vec::new();
            let mut shots = 0;
            let mut heat = 0.0;
            let mut release = false;
            for tick in 0..20 * class.period_ticks() + 1_000 {
                let outcome = update_slot(
                    &mut slot,
                    !release,
                    tick,
                    1,
                    &mut crate::ammunition::Supply::NotRequired,
                    None,
                    None,
                );
                for _ in 0..outcome.shots {
                    if shots % class.projectiles_per_cycle.max(1) == 0 {
                        firsts.push(tick);
                    }
                    shots += 1;
                }
                heat += outcome.heat;
                release = outcome.cycle_completed;
            }
            assert!(firsts.len() >= 10, "{}: {firsts:?}", row.name);
            let gaps: Vec<i32> = firsts.windows(2).map(|w| w[1] - w[0]).collect();
            if let Some(cycle) = row.cycle_ticks {
                assert!(
                    gaps.iter().all(|&gap| gap == cycle),
                    "{}: gaps {gaps:?}, the row's cycle {cycle}",
                    row.name
                );
            }
            assert!(
                gaps.iter().all(|&gap| gap == class.period_ticks()),
                "{}: gaps {gaps:?}",
                row.name
            );
            assert!(
                (heat - class.heat_per_shot * shots as f32).abs() < 1e-2,
                "{}: {heat} over {shots} shots",
                row.name
            );
        }
    }

    /// The record's rebalanced and ranged classes, by name.
    fn balanced_and_ranged(name: &str, index: u32) -> [WeaponClass; 2] {
        use crate::weapon_catalog::{entry_at, index_of};
        assert_eq!(index_of(name), Some(index), "{name}");
        let class = entry_at(index).unwrap().class;
        [WeaponPace::Rebalanced, WeaponPace::Ranged].map(|pace| paced(class, Some(index), pace))
    }

    /// **`Ranged` is `Rebalanced` with the range pass's rows laid over it**
    /// (`RULE` 103, ADR 0205): a record with no row, and a class built by
    /// hand (no index), take exactly the rebalanced class; each row's name
    /// is its index's record, and no record has two rows.
    #[test]
    fn ranged_is_rebalanced_with_its_rows() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at};
        for index in 0..CATALOG_LEN as u32 {
            let class = entry_at(index).expect("a record").class;
            let rebalanced = paced(class, Some(index), WeaponPace::Rebalanced);
            assert_eq!(
                paced(class, None, WeaponPace::Ranged),
                paced(class, None, WeaponPace::Rebalanced)
            );
            if range_row(index).is_none() {
                assert_eq!(paced(class, Some(index), WeaponPace::Ranged), rebalanced);
            }
        }
        for (at, row) in RANGED.iter().enumerate() {
            let entry = entry_at(row.index).expect("a record");
            assert_eq!(entry.name, row.name, "row {at}'s index names its record");
            assert!(
                RANGED[at + 1..]
                    .iter()
                    .all(|other| other.index != row.index),
                "{} has one row",
                row.name
            );
        }
        assert!(!WeaponPace::Recovered.lays_the_balance_pass());
        assert!(!WeaponPace::Retimed.lays_the_balance_pass());
        assert!(WeaponPace::Rebalanced.lays_the_balance_pass());
        assert!(WeaponPace::Ranged.lays_the_balance_pass());
    }

    /// **L-B, every LRM under the range pass**: first round to first round
    /// the original's cycle (the record's), the balance pass's heat a salvo
    /// kept; the LRM 15s and 10s rippled at the LRM 20's 11 ticks, the
    /// recycle taking the difference (2,337 and 2,150); the count, damage,
    /// speed and life the record's. Nothing else changed from `Rebalanced`.
    #[test]
    fn the_range_pass_puts_each_lrm_on_the_originals_cycle() {
        // Name, index, cycle (the record's), cadence, recycle, heat a salvo.
        let table: [(&str, u32, i32, i32, i32, f32); 8] = [
            ("LRM20", 35, 2754, 11, 2534, 6.0),
            ("LRM15", 36, 2502, 11, 2337, 5.0),
            ("LRM10", 37, 2260, 11, 2150, 4.0),
            ("LRM5", 38, 1673, 45, 1448, 2.0),
            ("cLRM20", 0, 2754, 11, 2534, 6.0),
            ("cLRM15", 1, 2502, 11, 2337, 5.0),
            ("cLRM10", 2, 2260, 11, 2150, 4.0),
            ("cLRM5", 3, 1673, 45, 1448, 2.0),
        ];
        for (name, index, cycle, cadence, recycle, salvo_heat) in table {
            let recovered = paced(
                crate::weapon_catalog::entry_at(index).unwrap().class,
                Some(index),
                WeaponPace::Recovered,
            );
            let [rebalanced, ranged] = balanced_and_ranged(name, index);
            assert_eq!(
                recovered.period_ticks(),
                cycle,
                "{name}: the record's cycle"
            );
            assert_eq!(ranged.period_ticks(), cycle, "{name}");
            assert_eq!(ranged.cadence_ticks, cadence, "{name}");
            assert_eq!(ranged.recycle_ticks, recycle, "{name}");
            let salvo = ranged.heat_per_shot * ranged.projectiles_per_cycle as f32;
            assert!((salvo - salvo_heat).abs() < 1e-4, "{name}: {salvo}");
            assert_eq!(ranged.heat_per_shot, rebalanced.heat_per_shot, "{name}");
            assert_eq!(
                WeaponClass {
                    recycle_ticks: rebalanced.recycle_ticks,
                    cadence_ticks: rebalanced.cadence_ticks,
                    ..ranged
                },
                rebalanced,
                "{name} changes only its recycle and cadence"
            );
            assert_eq!(
                WeaponClass {
                    heat_per_shot: recovered.heat_per_shot,
                    recycle_ticks: recovered.recycle_ticks,
                    cadence_ticks: recovered.cadence_ticks,
                    ..ranged
                },
                recovered,
                "{name} is the record but for its heat and ripple"
            );
        }
    }

    /// **S-A, every SRM and Streak under the range pass**: the original's
    /// cycle (the record's) and tabletop's heat a salvo (4, 3 and 2 for the
    /// six-, four- and two-packs; the records carry 6, 4 and 4); the record
    /// in every other field. The ten are every launcher with a missile's
    /// impact that is not an LRM.
    #[test]
    fn the_range_pass_puts_each_srm_on_the_originals_cycle_at_tabletops_heat() {
        use crate::weapon_catalog::{CATALOG_LEN, entry_at};
        // Name, index, cycle (the record's), heat a salvo.
        let table: [(&str, u32, i32, f32); 10] = [
            ("SRM6", 39, 1808, 4.0),
            ("SRM4", 40, 1447, 3.0),
            ("SRM2", 41, 1176, 2.0),
            ("cSRM6", 4, 1808, 4.0),
            ("cSRM4", 5, 1447, 3.0),
            ("cSRM2", 6, 1176, 2.0),
            ("SSRM2", 42, 1538, 2.0),
            ("cSSRM2", 9, 1538, 2.0),
            ("cSSRM4", 8, 1628, 3.0),
            ("cSSRM6", 7, 1356, 4.0),
        ];
        for (name, index, cycle, salvo_heat) in table {
            let recovered = entry_at(index).unwrap().class;
            let [_, ranged] = balanced_and_ranged(name, index);
            assert_eq!(
                recovered.period_ticks(),
                cycle,
                "{name}: the record's cycle"
            );
            assert_eq!(ranged.period_ticks(), cycle, "{name}");
            let salvo = ranged.heat_per_shot * ranged.projectiles_per_cycle as f32;
            assert!((salvo - salvo_heat).abs() < 1e-4, "{name}: {salvo}");
            let recorded = recovered.heat_per_shot * recovered.projectiles_per_cycle as f32;
            assert!(
                salvo < recorded,
                "{name}: cooler than the record's {recorded}"
            );
            assert_eq!(
                WeaponClass {
                    heat_per_shot: recovered.heat_per_shot,
                    ..ranged
                },
                recovered,
                "{name} is the record but for its heat"
            );
        }
        let others = (0..CATALOG_LEN as u32)
            .filter(|&i| {
                let entry = entry_at(i).unwrap();
                entry.class.impact_effect == 3 && !entry.name.contains("LRM")
            })
            .count();
        assert_eq!(others, table.len(), "every SRM and Streak is in the table");
    }

    /// **P-B, the PPCs under the range pass**: the recovered bolt (10, and
    /// the Clan ER PPC's 15), so each is its retimed class again: the
    /// retiming's speed and lifetime, the record's cycle and heats.
    #[test]
    fn the_range_pass_puts_each_ppc_back_on_the_recovered_bolt() {
        for (name, index, bolt) in [("PPC", 53, 10.0), ("erPPC", 52, 10.0), ("cerPPC", 21, 15.0)] {
            let [rebalanced, ranged] = balanced_and_ranged(name, index);
            let class = crate::weapon_catalog::entry_at(index).unwrap().class;
            let retimed = paced(class, Some(index), WeaponPace::Retimed);
            assert_eq!(
                class.damage_per_projectile, bolt,
                "{name}: the record's bolt"
            );
            assert_eq!(ranged.damage_per_projectile, bolt, "{name}");
            assert!(rebalanced.damage_per_projectile > bolt, "{name}");
            assert_eq!(ranged, retimed, "{name} is its retimed class");
        }
    }

    /// **The range pass's table holds the owner's chosen records and no
    /// other**: the 8 LRMs (L-B), the 10 SRMs and Streaks (S-A) and the 3
    /// PPCs (P-B). **G-A** takes no row: the AC/20s keep the balance pass's
    /// 28 every 4.80 s and the LB-X AC/10s its 15 every 3.00 s.
    #[test]
    fn the_range_pass_names_its_records() {
        let mut names: Vec<_> = RANGED.iter().map(|row| row.name).collect();
        names.sort_unstable();
        let mut expected = vec![
            "LRM20", "LRM15", "LRM10", "LRM5", "cLRM20", "cLRM15", "cLRM10", "cLRM5", "SRM6",
            "SRM4", "SRM2", "cSRM6", "cSRM4", "cSRM2", "SSRM2", "cSSRM2", "cSSRM4", "cSSRM6",
            "PPC", "erPPC", "cerPPC",
        ];
        expected.sort_unstable();
        assert_eq!(names, expected);
        for (name, index, cycle, damage) in [
            ("AC20", 48, 869, 28.0),
            ("cLBAC20", 15, 869, 28.0),
            ("LBAC10", 50, 543, 15.0),
            ("cLBAC10", 14, 543, 15.0),
        ] {
            let [rebalanced, ranged] = balanced_and_ranged(name, index);
            assert_eq!(ranged, rebalanced, "{name}: G-A, as built");
            assert_eq!(ranged.period_ticks(), cycle, "{name}");
            assert_eq!(ranged.damage_per_projectile, damage, "{name}");
        }
        // No row touches the reach (R-B is its own item).
        for row in RANGED {
            let [rebalanced, ranged] = balanced_and_ranged(row.name, row.index);
            assert_eq!(ranged.projectile_speed, rebalanced.projectile_speed);
            assert_eq!(ranged.lifetime_ticks, rebalanced.lifetime_ticks);
            assert_eq!(ranged.maximum_range_units, rebalanced.maximum_range_units);
            assert_eq!(ranged.minimum_range_units, rebalanced.minimum_range_units);
        }
    }

    /// **Every ranged record fires on its cycle in the firing loop**, driven
    /// as [`every_rebalanced_record_fires_on_its_cycle`] drives it: the gaps
    /// between cycles' first rounds are the record's cycle, a salvo's
    /// rounds leave its cadence apart (an LRM 15's fifteen within 154
    /// ticks, 0.85 s, where the record's take 308), and the heat is the
    /// ranged heat a shot for every shot.
    #[test]
    fn every_ranged_record_fires_on_its_cycle() {
        use crate::weapon_catalog::entry_at;
        for row in RANGED {
            let record = entry_at(row.index).unwrap().class;
            let class = paced(record, Some(row.index), WeaponPace::Ranged);
            let mut slot = WeaponSlot::new(WeaponMount::ungrouped(class));
            let mut ticks = Vec::new();
            let mut heat = 0.0;
            let mut release = false;
            for tick in 0..12 * class.period_ticks() + 1_000 {
                let outcome = update_slot(
                    &mut slot,
                    !release,
                    tick,
                    1,
                    &mut crate::ammunition::Supply::NotRequired,
                    None,
                    None,
                );
                for _ in 0..outcome.shots {
                    ticks.push(tick);
                }
                heat += outcome.heat;
                release = outcome.cycle_completed;
            }
            let count = class.projectiles_per_cycle.max(1) as usize;
            let salvos: Vec<&[i32]> = ticks.chunks_exact(count).collect();
            assert!(salvos.len() >= 10, "{}: {ticks:?}", row.name);
            let gaps: Vec<i32> = salvos.windows(2).map(|w| w[1][0] - w[0][0]).collect();
            assert!(
                gaps.iter().all(|&gap| gap == record.period_ticks()),
                "{}: gaps {gaps:?}, the record's cycle {}",
                row.name,
                record.period_ticks()
            );
            for salvo in &salvos {
                let spacing: Vec<i32> = salvo.windows(2).map(|w| w[1] - w[0]).collect();
                assert!(
                    spacing.iter().all(|&s| s == class.cadence_ticks),
                    "{}: rounds {spacing:?} apart, cadence {}",
                    row.name,
                    class.cadence_ticks
                );
            }
            assert!(
                (heat - class.heat_per_shot * ticks.len() as f32).abs() < 1e-2,
                "{}: {heat} over {} shots",
                row.name,
                ticks.len()
            );
        }
    }
}

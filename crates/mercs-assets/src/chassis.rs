//! Building a runtime chassis from an archive `MEK` configuration.
//!
//! This is the boundary ADR 0006 protects: **archive decoding happens here, and
//! `mercs-sim` receives plain data.** The simulation never learns what a `MEK`
//! record is.
//!
//! The weapon catalog is a separate input because it is **compiled into the
//! simulation module rather than stored in the archive** — no writer or
//! load-time override was ever found, so it is a compiled catalog and a caller
//! supplies it.

use mercs_formats::bwd;
use mercs_formats::mek::MekConfig;
use mercs_formats::mgeo::{self, MgeoRecord};
use mercs_sim::damage::SectionDurability;
use mercs_sim::mech::{ChassisSpec, SECTION_COUNT};
use mercs_sim::mek_join::{self, MekJoin};
use std::collections::BTreeMap;

use mercs_sim::ammunition::{self, Bin};
use mercs_sim::weapons::{WeaponClass, WeaponMount};

/// Index of the `MGEO` field carrying the torso-pan limit, in degrees.
///
/// `mgeo.md` decodes the record positionally and records that this field has no
/// recovered unit; the unit comes from the control specification, which reads
/// the same field as the symmetric torso-pan clamp. The corpus agrees: its six
/// distinct values are 0, 15, 45, 90, 361 and 720, which are degrees and not
/// anything else.
pub const TORSO_PAN_LIMIT_FIELD: usize = 5;

/// Index of the `MGEO` field carrying the collision radius, in world units.
///
/// **The whole record is this object's tunable block, and the block names the
/// field.** The debug console at `0x1007222E` registers seven consecutive
/// pointers into the live movement object — `+0xE00`, `+0xE04`, `+0xE08`,
/// `+0xE0C`, `+0xE10`, `+0xE14` and `+0xE1C` — which is one pointer per `MGEO`
/// field in order. Field 5 lands on `+0xE14`, which is independently known to be
/// the torso-pan limit, so the run is anchored at both ends and field 6 is
/// `+0xE1C`.
///
/// `+0xE1C` is what the actor-versus-actor sweep at `0x10034973` sums with the
/// other actor's to get the separation distance, and what `0x1006493B` offsets a
/// lateral point by. It is a radius.
///
/// The corpus agrees, and this is the part that could not have come out
/// coincidentally: for a Mech the field tracks that chassis's own symmetric
/// extent in field 0, a little under it — `ATLAS` 818 and 810, `ASSASSIN` 522
/// and 510, `AWESOME` 740 and 730, `ANIHILAT` 760 and 750. It is the authored
/// radius rounded down to something round.
pub const COLLISION_RADIUS_FIELD: usize = 6;

/// Index of the `MGEO` field the swept collision query uses when an actor is
/// moving **vertically**, in the same world units as the collision radius.
///
/// The swept query at `0x10034470` lengthens an actor's path by its own size
/// before testing it, and blends the two extents by how vertical the travel is:
///
/// ```text
/// extension = field_0 * |direction.y| + field_6 * (1 - |direction.y|)
/// ```
///
/// So field 6 is the extent used moving flat and this one is the extent used
/// moving straight up or down. Read off `+0xE00`, the first pointer of the same
/// seven-pointer console run that pins [`COLLISION_RADIUS_FIELD`].
///
/// **Named by its role and not beyond it.** Field 2 is the exact negation of
/// field 0 in every shipped record, so the pair is a symmetric range, and for a
/// Mech field 0 sits within a few units of field 6 — `ATLAS` 818 against 810.
/// For an aircraft they diverge wildly, `AEROMESA` authoring 35,000 against 750,
/// which no reading of "half-height" makes comfortable. What the binary supports
/// is the sentence above; calling it a height would be inference.
pub const VERTICAL_EXTENT_FIELD: usize = 0;

/// Look up a weapon class by the index a `MEK` equipment code decomposes to.
///
/// The class half of an equipment code indexes the 66-entry compiled catalog
/// directly, confirmed both by the constructor and by representative loadouts.
pub trait WeaponCatalog {
    fn class(&self, index: u32) -> Option<WeaponClass>;
}

impl<F> WeaponCatalog for F
where
    F: Fn(u32) -> Option<WeaponClass>,
{
    fn class(&self, index: u32) -> Option<WeaponClass> {
        self(index)
    }
}

/// Look up an `MGEO` model definition by the name an `MGDF` chunk holds.
///
/// The lookup must fold case: `MGDF` authors lower case and `MGEO` symbols are
/// upper case, in every one of the 125 shipped pairs. The record readers return
/// names as stored, so the fold belongs here.
pub trait ModelDefinitions {
    fn record(&self, name: &str) -> Option<MgeoRecord>;
}

impl<F> ModelDefinitions for F
where
    F: Fn(&str) -> Option<MgeoRecord>,
{
    fn record(&self, name: &str) -> Option<MgeoRecord> {
        self(name)
    }
}

/// The chassis facts that live in the chassis `BWD` rather than in the `MEK`
/// configuration.
///
/// Both select behaviour the configuration cannot: the actor class chooses the
/// yaw envelope and the movement callbacks, and the torso-pan limit is the
/// symmetric clamp on the torso-pan target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChassisActorData {
    pub actor_class: i32,
    pub torso_pan_limit_degrees: f32,
    /// The radius the collision sweep measures this chassis by, in world units.
    ///
    /// Authored per chassis rather than derived from the model, which is why it
    /// is read here beside the class and the torso limit rather than measured
    /// off the geometry. See [`COLLISION_RADIUS_FIELD`].
    pub collision_radius: f32,
    /// The extent the swept collision query uses for vertical travel.
    ///
    /// See [`VERTICAL_EXTENT_FIELD`]. Paired with `collision_radius` rather than
    /// alone, because the query never uses either on its own — it blends them.
    pub vertical_extent: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChassisError {
    /// The configuration does not carry all eight body locations.
    SectionCount(usize),
    /// The chassis `BWD` could not be walked at all.
    UnreadableBwd(bwd::BwdError),
    /// No `GP\0\0` chunk, so the actor class is unknown. Defaulting it would
    /// pick a movement callback family at random.
    MissingActorClass,
    /// No `MGDF` chunk, so nothing names the model definition.
    MissingModelDefinition,
    /// The `MGDF` name resolved to nothing, or to a record that would not parse.
    UnresolvedModelDefinition(String),
}

impl std::fmt::Display for ChassisError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChassisError::SectionCount(found) => {
                write!(f, "expected {SECTION_COUNT} body locations, found {found}")
            }
            ChassisError::UnreadableBwd(error) => write!(f, "chassis BWD is unreadable: {error}"),
            ChassisError::MissingActorClass => write!(f, "chassis BWD carries no GP record"),
            ChassisError::MissingModelDefinition => {
                write!(f, "chassis BWD carries no MGDF record")
            }
            ChassisError::UnresolvedModelDefinition(name) => {
                write!(f, "MGDF names {name:?}, which resolved to no MGEO record")
            }
        }
    }
}

impl std::error::Error for ChassisError {}

/// What was dropped while building, so a caller can report rather than guess.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ChassisReport {
    /// Weapon classes the catalog did not hold.
    pub unresolved_weapon_classes: Vec<u32>,
}

/// Read the actor class and the torso-pan limit out of a chassis `BWD`.
///
/// The limit is two hops away from the chassis: the `MGDF` chunk names an
/// `MGEO` model definition, and that record's sixth field is the limit. `MGDF`
/// is the sole trigger of an `MGEO` load, so there is no other route to it.
///
/// **A missing piece is an error rather than a default.** A chassis with no
/// class would silently take class 1's movement callbacks, and a chassis with no
/// limit would silently gain an unrestricted torso — both look like working
/// chassis and neither is one.
///
/// Only the first record of each kind is used, and a chassis authors exactly
/// one of each in all 125 shipped resources.
pub fn actor_data_from_bwd<M: ModelDefinitions>(
    chassis_bwd: &[u8],
    definitions: &M,
) -> Result<ChassisActorData, ChassisError> {
    let file = bwd::parse(chassis_bwd).map_err(ChassisError::UnreadableBwd)?;
    let classes =
        bwd::actor_class_records(chassis_bwd, &file).map_err(ChassisError::UnreadableBwd)?;
    let class = classes.first().ok_or(ChassisError::MissingActorClass)?;
    let named =
        bwd::model_definition_records(chassis_bwd, &file).map_err(ChassisError::UnreadableBwd)?;
    let definition = named.first().ok_or(ChassisError::MissingModelDefinition)?;
    let record = definitions
        .record(&definition.name)
        .ok_or_else(|| ChassisError::UnresolvedModelDefinition(definition.name.clone()))?;
    Ok(ChassisActorData {
        actor_class: class.class as i32,
        torso_pan_limit_degrees: record.decoded[TORSO_PAN_LIMIT_FIELD],
        collision_radius: record.decoded[COLLISION_RADIUS_FIELD],
        vertical_extent: record.decoded[VERTICAL_EXTENT_FIELD],
    })
}

/// Parse an `MGEO` resource, for a caller assembling a [`ModelDefinitions`]
/// lookup out of archive bytes.
pub fn model_definition(bytes: &[u8]) -> Option<MgeoRecord> {
    mgeo::parse(bytes).ok()
}

/// **The Clans' chassis**, by the archive's own names for them: the rows the
/// campaign's catalogue marks with their technology
/// (`mercs_campaign::catalog::CHASSIS`, which this crate does not see;
/// `mercs-session` holds the two together by a test).
pub const CLAN_CHASSIS: [&str; 20] = [
    "elementl", "firemoth", "kitfox", "jenner", "phantom", "nova", "strmcrow", "maddog",
    "cauldron", "hellbrgr", "lineback", "grizzly", "summoner", "timbrwlf", "gargoyle", "naga",
    "warhawk", "executnr", "direwolf", "kodiak",
];

/// Whether a chassis resource (`EXECUTNR`, eight letters, any case) is a
/// Clan design's.
#[must_use]
pub fn is_clan(resource: &str) -> bool {
    CLAN_CHASSIS
        .iter()
        .any(|clan| clan.eq_ignore_ascii_case(resource.trim()))
}

/// Which body location's critical slots carry this weapon's equipment code,
/// under `join`.
///
/// **A weapon's mount is not on the weapon record; it is where its code sits.**
/// The flat weapon array says what a chassis carries, and the eight body-location
/// records say where — a weapon's equipment code appears again as one of its
/// location's critical-slot codes. That is the join, and it is what the original
/// stores on the firing slot and uses to pick the scene node a shot leaves from.
///
/// Zero-based, in the record's own order: head, left torso, centre torso, right
/// torso, left arm, right arm, left leg, right leg.
///
/// **All twelve slot codes are scanned, not the active prefix.** That is the
/// classic path's own behaviour, recorded in `docs/formats/mek.md` as an
/// observable legacy quirk — and on the shipped corpus it is unobservable: of
/// 1,367 weapons that resolve, not one is found in a slot past its location's
/// active count. Scanning the prefix instead would give the same answer today and
/// a different one on an archive that used the residue.
///
/// **Both original builds keep the last match and store a leg weapon as its
/// side torso** ([`MekJoin::Original`], `RULE` version 98): the scan has no
/// break (16-bit `0x10030A0C`-`0x10030A48`, 8-bit `0x10022D91`-`0x10022DAD`).
/// Three weapons of 1,370 have their code in two locations' slots, each a
/// torso and the arm on the same side, so the original stores the arm; and one
/// weapon sits in each leg. [`MekJoin::FirstMatch`] is this project's join
/// before, the first location, a leg weapon in its leg. See
/// `mercs_sim::mek_join`.
pub fn body_location(config: &MekConfig, equipment_code: u32, join: MekJoin) -> Option<u8> {
    let code = u16::try_from(equipment_code).ok()?;
    let holding = config
        .pieces
        .iter()
        .enumerate()
        .filter(|(_, piece)| piece.critical_slots.contains(&code))
        .filter_map(|(index, _)| u8::try_from(index).ok());
    mek_join::location(join, holding)
}

/// Convert a parsed `MEK` configuration into a [`ChassisSpec`].
///
/// The actor data is not carried by the configuration — both fields come from
/// the chassis `BWD`, through [`actor_data_from_bwd`] — so a caller supplies it.
pub fn from_mek<C: WeaponCatalog>(
    config: &MekConfig,
    catalog: &C,
    actor: ChassisActorData,
) -> Result<(ChassisSpec, ChassisReport), ChassisError> {
    if config.pieces.len() != SECTION_COUNT {
        return Err(ChassisError::SectionCount(config.pieces.len()));
    }

    // Stored armour and internal values are integers; construction converts the
    // ones the runtime needs to floating point.
    let mut sections = [SectionDurability {
        front_armor: 0.0,
        rear_armor: 0.0,
        internal: 0.0,
    }; SECTION_COUNT];
    for (index, piece) in config.pieces.iter().enumerate() {
        sections[index] = SectionDurability {
            front_armor: piece.armor as f32,
            rear_armor: piece.rear_armor as f32,
            internal: piece.internal as f32,
        };
    }

    let mut weapons = Vec::new();
    let mut report = ChassisReport::default();
    for weapon in &config.weapons {
        // The reader already decomposes the equipment code into its class and
        // instance halves; re-deriving the division here would be a second
        // opinion on a settled decode.
        let class_index = weapon.weapon_class;
        match catalog.class(class_index) {
            // **The mount carries its catalog index and its fire group**, because a
            // `WeaponClass` does not identify its record and the group has nowhere
            // else to live. The group is the constructor's own selector — bits 8
            // through 11 of the mount metadata, clamped to `0..=4` — which is zero
            // for every weapon the archive ships. See `docs/formats/mek.md`.
            Some(class) => weapons.push(WeaponMount {
                equipment_code: u16::try_from(weapon.equipment_code).unwrap_or(0),
                catalog_index: Some(class_index),
                group: u8::try_from(weapon.constructor_selector()).unwrap_or(0),
                location: body_location(config, weapon.equipment_code, MekJoin::FirstMatch),
                original_location: body_location(config, weapon.equipment_code, MekJoin::Original),
                class,
            }),
            None => {
                if !report.unresolved_weapon_classes.contains(&class_index) {
                    report.unresolved_weapon_classes.push(class_index);
                }
            }
        }
    }

    // **One bin per class, sized by the tons that feed it.** A configuration lists
    // one ammunition record per critical slot, and several may name the same
    // weapon instance or different instances of one class; a bin is what they all
    // draw on. The class comes from the record's weapon code, which decomposes the
    // same way an equipment code does. See `mercs_sim::ammunition`.
    let mut tons: BTreeMap<u32, i32> = BTreeMap::new();
    for round in &config.ammunition {
        *tons.entry(round.weapon_code / 100).or_default() += 1;
    }
    let ammunition: Vec<Bin> = tons
        .into_iter()
        .filter(|(class, _)| ammunition::needs_a_bin(*class))
        .filter_map(|(class, tons)| {
            let record = catalog.class(class)?;
            Some(Bin {
                class_index: class,
                rounds: Bin::capacity_for(
                    record.ammunition_per_ton,
                    record.projectiles_per_cycle,
                    tons,
                ),
            })
        })
        .collect();

    Ok((
        ChassisSpec {
            ammunition,
            tonnage: config.tonnage,
            movement: config.movement,
            jump: config.jump,
            base_cooling: config.base_cooling,
            actor_class: actor.actor_class,
            torso_pan_limit_degrees: actor.torso_pan_limit_degrees,
            collision_radius: actor.collision_radius,
            vertical_extent: actor.vertical_extent,
            rest_height: 0.0,
            model_floor: 0.0,
            wreck_floor: 0.0,
            sections,
            weapons,
            // The active prefix of each body record's twelve codes, and the
            // record's metadata word; see `docs/formats/mek.md`.
            critical_slots: std::array::from_fn(|index| {
                config.pieces[index].active_critical_slots().to_vec()
            }),
            section_metadata: std::array::from_fn(|index| config.pieces[index].location_metadata),
            // The archive's own numbers until a mission scales them.
            durability_scale: 1.0,
            armour_multiplier: 1.0,
        },
        report,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    use mercs_formats::mek::{MekAmmunition, MekPiece, MekWeapon};

    fn piece(armor: i32) -> MekPiece {
        MekPiece {
            armor,
            rear_armor: armor / 2,
            internal: armor / 4,
            critical_slots: [0; 12],
            critical_slot_count: 0,
            location_metadata: 0,
        }
    }

    fn config(weapon_codes: &[u32]) -> MekConfig {
        MekConfig {
            tonnage: 70,
            movement: 5,
            jump: 5,
            base_cooling: 32,
            weapon_count: weapon_codes.len() as u32,
            ammunition_count: 0,
            pieces: (0..SECTION_COUNT)
                .map(|i| piece(100 + i as i32 * 8))
                .collect(),
            weapons: weapon_codes
                .iter()
                .map(|code| MekWeapon {
                    equipment_code: *code,
                    weapon_class: code / 100,
                    instance: code % 100,
                    mount_metadata: 0xFFFF_FFFF,
                })
                .collect(),
            ammunition: Vec::<MekAmmunition>::new(),
            display_name: "TEST".into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        }
    }

    fn catalog(index: u32) -> Option<WeaponClass> {
        (index == 22).then_some(WeaponClass {
            recycle_ticks: 108,
            cadence_ticks: 60,
            projectiles_per_cycle: 1,
            heat_per_shot: 6.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 8.0,
            lifetime_ticks: 1_000,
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
        })
    }

    fn actor(class: i32) -> ChassisActorData {
        ChassisActorData {
            actor_class: class,
            torso_pan_limit_degrees: 90.0,
            collision_radius: 750.0,
            vertical_extent: 760.0,
        }
    }

    /// A chassis `BWD` with a `GP` class and an `MGDF` naming a definition. The
    /// name field runs to the end of the chunk, so its length sets the size.
    fn chassis_bwd(class: i16, model: &[u8]) -> Vec<u8> {
        let mut bytes = vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut push = |tag: &[u8; 4], body: &[u8]| {
            let size = 8 + body.len();
            bytes.extend_from_slice(tag);
            bytes.extend_from_slice(&(size as u32).to_le_bytes());
            bytes.extend_from_slice(body);
            size
        };
        let mut largest = push(b"GP\0\0", &[0, 0, class as u8, (class >> 8) as u8]);
        let mut model_body = vec![7, 0];
        model_body.extend_from_slice(model);
        model_body.push(0);
        largest = largest.max(push(b"MGDF", &model_body));
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes[8..12].copy_from_slice(&(largest as u32).to_le_bytes());
        bytes
    }

    fn mgeo_record(field_5: i32) -> MgeoRecord {
        let mut bytes = Vec::new();
        for field in 0..7 {
            let value = if field == TORSO_PAN_LIMIT_FIELD {
                field_5
            } else {
                0
            };
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        mgeo::parse(&bytes).expect("fixture should parse")
    }

    /// The lookup folds case, which is what the archive requires: `MGDF` names
    /// are lower case and `MGEO` symbols upper.
    fn definitions(name: &str) -> Option<MgeoRecord> {
        (name.eq_ignore_ascii_case("ATLAS")).then(|| mgeo_record(90 * 65_536))
    }

    fn scalars_carry_through_unchanged() {
        let (spec, _) = from_mek(&config(&[]), &catalog, actor(1)).expect("should build");
        assert_eq!(spec.tonnage, 70);
        assert_eq!(spec.movement, 5);
        assert_eq!(spec.jump, 5);
        assert_eq!(spec.base_cooling, 32);
        assert_eq!(spec.actor_class, 1);
        assert_eq!(spec.torso_pan_limit_degrees, 90.0);
    }

    fn the_eight_body_locations_keep_their_order() {
        let (spec, _) = from_mek(&config(&[]), &catalog, actor(1)).expect("should build");
        for (index, section) in spec.sections.iter().enumerate() {
            assert_eq!(section.front_armor, 100.0 + index as f32 * 8.0);
        }
    }

    /// The equipment code decomposes as `class * 100 + instance`, and the class
    /// half is what indexes the compiled catalog.
    fn an_equipment_code_resolves_through_its_class_half() {
        let (spec, report) =
            from_mek(&config(&[2_200, 2_207]), &catalog, actor(1)).expect("should build");
        assert_eq!(spec.weapons.len(), 2, "both instances of class 22");
        assert!(report.unresolved_weapon_classes.is_empty());
    }

    /// An unresolved class is reported once and the rest of the chassis still
    /// builds. Refusing the whole configuration would make one missing catalog
    /// entry look like a broken chassis.
    fn an_unknown_weapon_class_is_reported_rather_than_fatal() {
        let (spec, report) = from_mek(&config(&[2_200, 9_900, 9_901]), &catalog, actor(1))
            .expect("should still build");
        assert_eq!(spec.weapons.len(), 1);
        assert_eq!(report.unresolved_weapon_classes, vec![99]);
    }

    fn a_configuration_without_eight_locations_is_refused() {
        let mut broken = config(&[]);
        broken.pieces.pop();
        assert_eq!(
            from_mek(&broken, &catalog, actor(1)),
            Err(ChassisError::SectionCount(7))
        );
    }

    /// **The tests' audit, 2026-12-09: 5 tests folded into one table** of
    /// independent rows (the facts of `from_mek` over the fixture configuration). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_chassis_builds_from_a_mek_as_these_rows_say() {
        run_rows(&[
            (
                "scalars_carry_through_unchanged",
                scalars_carry_through_unchanged,
            ),
            (
                "the_eight_body_locations_keep_their_order",
                the_eight_body_locations_keep_their_order,
            ),
            (
                "an_equipment_code_resolves_through_its_class_half",
                an_equipment_code_resolves_through_its_class_half,
            ),
            (
                "an_unknown_weapon_class_is_reported_rather_than_fatal",
                an_unknown_weapon_class_is_reported_rather_than_fatal,
            ),
            (
                "a_configuration_without_eight_locations_is_refused",
                a_configuration_without_eight_locations_is_refused,
            ),
        ]);
    }

    /// The whole two-hop chain: `GP` gives the class, `MGDF` names a definition,
    /// and that definition's sixth field is the limit in degrees.
    fn the_actor_class_and_torso_limit_come_out_of_the_chassis_bwd() {
        let bwd = chassis_bwd(2, b"atlas");
        let data = actor_data_from_bwd(&bwd, &definitions).expect("should resolve");
        assert_eq!(data.actor_class, 2);
        assert_eq!(data.torso_pan_limit_degrees, 90.0);
    }

    /// The limit is `16.16` fixed point, so a fractional authored value must
    /// survive. Every shipped record has a zero low half, which is exactly the
    /// condition under which a missing conversion would go unnoticed.
    fn a_fractional_torso_limit_survives_the_fixed_point_conversion() {
        let half = mgeo_record(45 * 65_536 + 32_768);
        let bwd = chassis_bwd(1, b"other");
        let data = actor_data_from_bwd(&bwd, &|name: &str| {
            name.eq_ignore_ascii_case("OTHER").then_some(half)
        })
        .expect("should resolve");
        assert_eq!(data.torso_pan_limit_degrees, 45.5);
    }

    /// Each missing piece is named rather than defaulted. A defaulted class
    /// picks a movement callback family at random and looks like a chassis that
    /// works.
    fn a_chassis_missing_either_record_is_refused_by_name() {
        let mut no_class = vec![b'B', b'W', b'D', 0, 12, 0, 0, 0, 12, 0, 0, 0];
        no_class[4..8].copy_from_slice(&12u32.to_le_bytes());
        assert_eq!(
            actor_data_from_bwd(&no_class, &definitions),
            Err(ChassisError::MissingActorClass)
        );
        assert_eq!(
            actor_data_from_bwd(&chassis_bwd(1, b"nosuch"), &definitions),
            Err(ChassisError::UnresolvedModelDefinition("nosuch".into()))
        );
    }

    /// **The tests' audit, 2026-12-09: 3 tests folded into one table** of
    /// independent rows (the facts of `actor_data_from_bwd`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_actor_data_reads_from_a_chassis_bwd_as_these_rows_say() {
        run_rows(&[
            (
                "the_actor_class_and_torso_limit_come_out_of_the_chassis_bwd",
                the_actor_class_and_torso_limit_come_out_of_the_chassis_bwd,
            ),
            (
                "a_fractional_torso_limit_survives_the_fixed_point_conversion",
                a_fractional_torso_limit_survives_the_fixed_point_conversion,
            ),
            (
                "a_chassis_missing_either_record_is_refused_by_name",
                a_chassis_missing_either_record_is_refused_by_name,
            ),
        ]);
    }

    /// A configuration whose critical slots put each weapon in a chosen location.
    fn config_with_locations(placed: &[(u32, usize)]) -> MekConfig {
        let codes: Vec<u32> = placed.iter().map(|(code, _)| *code).collect();
        let mut config = config(&codes);
        for (code, location) in placed {
            let piece = &mut config.pieces[*location];
            let slot = piece
                .critical_slots
                .iter()
                .position(|held| *held == 0)
                .expect("a free critical slot");
            piece.critical_slots[slot] = u16::try_from(*code).expect("a small code");
            piece.critical_slot_count = i16::try_from(slot + 1).expect("a small count");
        }
        config
    }

    /// **A weapon's mount is where its code sits, not something on its own record.**
    /// The eight body-location records carry the critical slots, and a weapon's
    /// equipment code appears again in the slots of the location it is mounted in —
    /// which is what the original hands to the projectile creator as the node a
    /// shot leaves from.
    fn a_weapons_mount_comes_from_the_critical_slots_that_hold_it() {
        let config = config_with_locations(&[(2201, 4), (2202, 5), (2203, 0)]);
        let (spec, _) = from_mek(&config, &catalog, actor(1)).expect("a buildable chassis");
        let locations: Vec<Option<u8>> = spec.weapons.iter().map(|mount| mount.location).collect();
        assert_eq!(locations, vec![Some(4), Some(5), Some(0)]);
        // One location holding it is the same answer under both joins.
        let original: Vec<Option<u8>> = spec
            .weapons
            .iter()
            .map(|mount| mount.original_location)
            .collect();
        assert_eq!(original, locations);
    }

    /// A weapon no location claims gets `None` rather than location zero. **Zero is
    /// the head**, and a weapon silently mounted there fires from the wrong place
    /// with nothing to notice it by.
    fn a_weapon_no_location_claims_is_not_quietly_put_in_the_head() {
        let config = config(&[2201]);
        let (spec, _) = from_mek(&config, &catalog, actor(1)).expect("a buildable chassis");
        assert_eq!(spec.weapons[0].location, None);
        assert_eq!(spec.weapons[0].original_location, None);
    }

    /// **All twelve slot codes are scanned, not the active prefix.** That is the
    /// classic path's own behaviour: a code past its location's active count is
    /// still found. The shipped corpus never exercises it — not one of its 1,367
    /// resolvable weapons sits in the residue — so only a test can hold it.
    fn a_code_past_the_active_count_is_still_found() {
        let mut config = config(&[2201]);
        config.pieces[5].critical_slots[11] = 2201;
        config.pieces[5].critical_slot_count = 3;
        let (spec, _) = from_mek(&config, &catalog, actor(1)).expect("a buildable chassis");
        assert_eq!(spec.weapons[0].location, Some(5));
        assert_eq!(spec.weapons[0].original_location, Some(5));
    }

    /// **The last match wins in the original** (`RULE` 98), the first in this
    /// project's join before it. It is the only ambiguity the archive has: three
    /// of its 1,370 weapon records have their code in two locations' slots, each
    /// a torso and the arm on the same side, and both builds' scan has no break,
    /// so the arm is stored. The side is never in doubt either way.
    fn a_code_in_two_locations_takes_the_last_under_the_original() {
        for (torso, arm) in [(1usize, 4u8), (3, 5)] {
            let mut config = config(&[2201]);
            for location in [torso, usize::from(arm)] {
                config.pieces[location].critical_slots[0] = 2201;
                config.pieces[location].critical_slot_count = 1;
            }
            let (spec, _) = from_mek(&config, &catalog, actor(1)).expect("a buildable chassis");
            let mount = spec.weapons[0];
            assert_eq!(mount.location, u8::try_from(torso).ok(), "the first match");
            assert_eq!(mount.original_location, Some(arm), "the last match");
            assert_eq!(mount.location_under(MekJoin::FirstMatch), mount.location);
            assert_eq!(mount.location_under(MekJoin::Original), Some(arm));
        }
    }

    /// **A leg weapon is stored as its side torso in the original** (`RULE`
    /// 98): left leg 6 as left torso 1, right leg 7 as right torso 3, so it
    /// fires from the torso's muzzle. The join before kept it in its leg. The
    /// archive's ASN-101 Assassin carries one small laser in each leg.
    fn a_leg_weapon_lands_on_its_side_torso_under_the_original() {
        let config = config_with_locations(&[(2201, 6), (2202, 7), (2203, 4)]);
        let (spec, _) = from_mek(&config, &catalog, actor(1)).expect("a buildable chassis");
        let first: Vec<Option<u8>> = spec.weapons.iter().map(|mount| mount.location).collect();
        let original: Vec<Option<u8>> = spec
            .weapons
            .iter()
            .map(|mount| mount.original_location)
            .collect();
        assert_eq!(first, vec![Some(6), Some(7), Some(4)]);
        assert_eq!(original, vec![Some(1), Some(3), Some(4)]);
    }

    /// **The tests' audit, 2026-12-09: 5 tests folded into one table** of
    /// independent rows (the facts of the weapon mounts, the RULE 98 join). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_weapons_mount_is_found_as_these_rows_say() {
        run_rows(&[
            (
                "a_weapons_mount_comes_from_the_critical_slots_that_hold_it",
                a_weapons_mount_comes_from_the_critical_slots_that_hold_it,
            ),
            (
                "a_weapon_no_location_claims_is_not_quietly_put_in_the_head",
                a_weapon_no_location_claims_is_not_quietly_put_in_the_head,
            ),
            (
                "a_code_past_the_active_count_is_still_found",
                a_code_past_the_active_count_is_still_found,
            ),
            (
                "a_code_in_two_locations_takes_the_last_under_the_original",
                a_code_in_two_locations_takes_the_last_under_the_original,
            ),
            (
                "a_leg_weapon_lands_on_its_side_torso_under_the_original",
                a_leg_weapon_lands_on_its_side_torso_under_the_original,
            ),
        ]);
    }
}

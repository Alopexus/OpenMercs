use mercs_maths::Maths;

pub const REAR_HIT_FLAG: u16 = 0x8000;
pub const COLLISION_CATEGORY_MASK: u16 = 0x00f0;
pub const COLLISION_CATEGORY_B0: u16 = 0x00b0;
pub const COLLIDER_DAMAGEABLE_FLAG: u16 = 0x0200;
pub const SPECIAL_COLLISION_LEG_DAMAGE: f32 = 50.0;
pub const SPECIAL_COLLISION_EFFECT_ID: u16 = 13;
pub const COLLISION_NORMAL_HEAD_THRESHOLD: f32 = f32::from_bits(0xbf5d_b22d);
pub const COLLISION_NORMAL_LEG_THRESHOLD: f32 = f32::from_bits(0x3f35_0481);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyLocation {
    Head,
    LeftTorso,
    CenterTorso,
    RightTorso,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl BodyLocation {
    pub fn from_runtime_index(code: u16) -> Option<Self> {
        Some(match code {
            1 => Self::Head,
            2 => Self::LeftTorso,
            3 => Self::CenterTorso,
            4 => Self::RightTorso,
            5 => Self::LeftArm,
            6 => Self::RightArm,
            7 => Self::LeftLeg,
            8 => Self::RightLeg,
            _ => return None,
        })
    }

    pub fn supports_rear_armor(self) -> bool {
        matches!(self, Self::LeftTorso | Self::CenterTorso | Self::RightTorso)
    }

    /// Index of this location in a chassis's eight-section array.
    ///
    /// The dispatcher's location codes are **one-based** while the array is
    /// zero-based, so this is the code less one. It is a method rather than a
    /// subtraction at each call site because an off-by-one here damages the
    /// wrong body part and still looks like working damage.
    #[must_use]
    pub fn section_index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmorFacing {
    Front,
    Rear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedHit {
    pub location: BodyLocation,
    pub facing: ArmorFacing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionHit {
    pub location: BodyLocation,
    pub damage: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CollisionHitSet {
    One(CollisionHit),
    BothLegs { damage_each: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActorCollisionDamage {
    None,
    ResolveContact { damage: f32 },
    FixedBothLegs { damage_each: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColliderCollisionDamage {
    None,
    ApplyDamage { damage: f32 },
    Destroy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldCollisionDamagePlan {
    pub actor: ActorCollisionDamage,
    pub collider: ColliderCollisionDamage,
    pub effect_id: Option<u16>,
}

/// Returns the ordinary legacy impact severity after its strict speed gate.
pub fn classic_impact_damage(approximate_speed: f32) -> Option<f32> {
    (approximate_speed > 2.0).then(|| (approximate_speed - 2.0) / 148.0 * 3.0)
}

/// Resolves the ordinary collision contact normal and relative bearing into
/// the body hit(s) passed to the general damage dispatcher.
pub fn classic_collision_hits(
    normal_y: f32,
    mut relative_bearing_degrees: f32,
    damage: f32,
    target_mass: i32,
    collider_mass: Option<i32>,
) -> CollisionHitSet {
    if normal_y < COLLISION_NORMAL_HEAD_THRESHOLD {
        let head_damage = match collider_mass {
            None => damage,
            Some(collider_mass) => {
                let target_mass = target_mass.max(1) as f32;
                ((damage * 2.0 * collider_mass as f32) / target_mass).max(damage)
            }
        };
        return CollisionHitSet::One(CollisionHit {
            location: BodyLocation::Head,
            damage: head_damage,
        });
    }
    if normal_y > COLLISION_NORMAL_LEG_THRESHOLD {
        return CollisionHitSet::BothLegs {
            damage_each: damage / 2.0,
        };
    }

    if relative_bearing_degrees < -180.0 {
        relative_bearing_degrees += 360.0;
    } else if relative_bearing_degrees > 180.0 {
        relative_bearing_degrees -= 360.0;
    }
    let location = if relative_bearing_degrees <= 0.0 {
        if (-135.0..=-45.0).contains(&relative_bearing_degrees) {
            BodyLocation::RightArm
        } else {
            BodyLocation::RightTorso
        }
    } else if relative_bearing_degrees.is_nan()
        || (45.0..=135.0).contains(&relative_bearing_degrees)
    {
        BodyLocation::LeftArm
    } else {
        BodyLocation::LeftTorso
    };
    CollisionHitSet::One(CollisionHit { location, damage })
}

/// Plans the legacy world-object collision side effects. Category `0xB0` is
/// intentionally unnamed: it is implemented by the binary but absent from the
/// shipped Titanium BWD object corpus.
pub fn classic_world_collision_damage(
    network_session_active: bool,
    collider_flags: Option<u16>,
    approximate_speed: f32,
    actor_collision_damage_enabled: bool,
) -> WorldCollisionDamagePlan {
    let category_b0 = collider_flags
        .is_some_and(|flags| flags & COLLISION_CATEGORY_MASK == COLLISION_CATEGORY_B0);
    if network_session_active && category_b0 {
        return WorldCollisionDamagePlan {
            actor: ActorCollisionDamage::FixedBothLegs {
                damage_each: SPECIAL_COLLISION_LEG_DAMAGE,
            },
            collider: ColliderCollisionDamage::Destroy,
            effect_id: Some(SPECIAL_COLLISION_EFFECT_ID),
        };
    }

    let Some(damage) = classic_impact_damage(approximate_speed) else {
        return WorldCollisionDamagePlan {
            actor: ActorCollisionDamage::None,
            collider: ColliderCollisionDamage::None,
            effect_id: None,
        };
    };
    let actor = if actor_collision_damage_enabled {
        ActorCollisionDamage::ResolveContact { damage }
    } else {
        ActorCollisionDamage::None
    };
    let damageable = collider_flags.is_some_and(|flags| flags & COLLIDER_DAMAGEABLE_FLAG != 0);
    let (collider, effect_id) = if !damageable {
        (ColliderCollisionDamage::None, None)
    } else if category_b0 {
        (
            ColliderCollisionDamage::Destroy,
            Some(SPECIAL_COLLISION_EFFECT_ID),
        )
    } else {
        (ColliderCollisionDamage::ApplyDamage { damage }, None)
    };
    WorldCollisionDamagePlan {
        actor,
        collider,
        effect_id,
    }
}

/// Half the rear arc, `[0x10087168]` and `[0x1008716c]`: a shot is a rear hit
/// when the bearing below lies strictly inside `(-90, 90)`.
pub const REAR_ARC_HALF_WIDTH_DEGREES: f32 = 90.0;

/// The heading of a horizontal direction, in this project's convention —
/// zero along `+Z`, ninety along `+X`.
///
/// `0x10045fd8` is the original's, a 513-entry arctangent table with the
/// quadrant folded in by sign and the diagonal handled by `90 - t(z/x)`. Its
/// four axis cases are exact — `(0, +z)` is `0`, `(0, -z)` is `180`,
/// `(+x, 0)` is `90`, `(-x, 0)` is `-90`, and a zero vector is `45` — and the
/// table's step is an eighth of a degree at the diagonal. `atan2` is the same
/// function to inside that step, so it stands in for the table; the rule that
/// reads it compares against `±90`, which both give exactly.
#[must_use]
pub fn classic_direction_heading_degrees(x: f32, z: f32) -> f32 {
    if x == 0.0 && z == 0.0 {
        return 45.0;
    }
    x.arctangent2(z).to_degrees()
}

/// **Whether a shot meets rear armour: recovered, and it is a question about
/// the shot's course rather than about where it landed.**
///
/// `0x10011270`–`0x10011332`, in the projectile impact path: the original
/// takes the heading of the projectile's own velocity (`+0x0C` and `+0x14`,
/// its `x` and `z`, through `0x10045fd8`), subtracts it from the target's
/// **legs** heading (`actor+0x60`, the yaw of the rotation triple the map
/// overlay adds to a torso-relative bearing), wraps the difference into
/// `[-180, 180]` with `fmod` and one correction on each side, and sets the
/// location word's `0x8000` when what is left is strictly inside `±90`.
///
/// So the test is: **is the shot flying roughly the way the target is
/// facing**. A round travelling with a Mech's nose came from behind it; one
/// travelling against its nose came from in front. The impact point never
/// enters into it, and neither does the shooter's position — a missile that
/// has curved is judged on the course it is on when it lands.
///
/// This project used to ask instead whether the *entry point* lay behind the
/// target's centre plane. The two agree for a shot aimed at the middle of a
/// Mech and part company for every other one, because the entry point is on
/// the face of a **world-axis-aligned** box that at an oblique heading stands
/// well outside the chassis: a shot crossing the front quarter and entering
/// past the centre line read as a rear hit. See
/// `docs/behavior/damage-resolution.md`.
///
/// The pitch is not consulted. The original reads two of the velocity's three
/// components, so a shot falling steeply onto a Mech is judged by its ground
/// track alone.
#[must_use]
pub fn classic_rear_facing(
    target_heading_degrees: f32,
    shot_direction_x: f32,
    shot_direction_z: f32,
) -> bool {
    let shot = classic_direction_heading_degrees(shot_direction_x, shot_direction_z);
    // `fmod`, which truncates toward zero and keeps the dividend's sign, then
    // the original's two corrections — not `rem_euclid`, which would fold a
    // negative difference onto the wrong side of the arc.
    let mut bearing = (target_heading_degrees - shot) % 360.0;
    if bearing > 180.0 {
        bearing -= 360.0;
    } else if bearing < -180.0 {
        bearing += 360.0;
    }
    bearing > -REAR_ARC_HALF_WIDTH_DEGREES && bearing < REAR_ARC_HALF_WIDTH_DEGREES
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitLocationError {
    InvalidCode,
    InvalidTorsoRoll,
}

pub fn resolve_classic_hit(
    encoded_location: u16,
    torso_roll: Option<u8>,
) -> Result<ResolvedHit, HitLocationError> {
    let rear_requested = encoded_location & REAR_HIT_FLAG != 0;
    let code = encoded_location & !REAR_HIT_FLAG;
    let location = if code == 3 {
        match torso_roll.ok_or(HitLocationError::InvalidTorsoRoll)? {
            0 => BodyLocation::LeftTorso,
            1 => BodyLocation::CenterTorso,
            2 => BodyLocation::RightTorso,
            _ => return Err(HitLocationError::InvalidTorsoRoll),
        }
    } else {
        BodyLocation::from_runtime_index(code).ok_or(HitLocationError::InvalidCode)?
    };
    let facing = if rear_requested && location.supports_rear_armor() {
        ArmorFacing::Rear
    } else {
        ArmorFacing::Front
    };
    Ok(ResolvedHit { location, facing })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionDurability {
    pub front_armor: f32,
    pub rear_armor: f32,
    pub internal: f32,
}

/// The bit that says a section's reference nibbles are **authored** rather
/// than derived, `0x0800` of the metadata word.
///
/// The spawn pass at `0x10030260` computes the two references and marks the
/// word; a record that already carries the mark keeps the nibbles it was
/// authored with. Sixteen of the archive's 2,328 sections do, and the other
/// 2,312 author zero in both nibbles and are given theirs at spawn — which is
/// why reading the nibbles as authored data reproduces the appearance on
/// five per cent of the game.
pub const AUTHORED_REFERENCE_BIT: u16 = 0x0800;

/// `[0x10087E08]`: the divisor that turns a section's armour and structure
/// at full into its four-bit reference.
const REFERENCE_DIVISOR: f32 = 5.0;

/// `[0x10087240]`, the top of the scale, and `[0x1008723C]`, the numerator's
/// factor.
const LEVEL_TOP: f32 = 15.0;
const LEVEL_FACTOR: f32 = 3.0;

/// One facing's reference: what the section's armour and structure came to,
/// in fives, capped at the top of the scale (`0x100302B6`–`0x100302F4`).
///
/// **Zero is "skip this facing"**, and it is what a section under five points
/// gets: the clamp sends anything below one to zero rather than to one, so a
/// facing that small never darkens at all.
#[must_use]
pub fn appearance_reference(armour_at_full: f32, structure_at_full: f32) -> u16 {
    let value = ((structure_at_full + armour_at_full) / REFERENCE_DIVISOR) as i32;
    if value > 15 {
        return 15;
    }
    if value < 1 {
        return 0;
    }
    u16::try_from(value).unwrap_or(0)
}

/// The four-bit level a section's parts are drawn at, from what is left of
/// it (`0x100217F7`–`0x1002193F`).
///
/// **The two nibbles of the section metadata word are the references each
/// facing is measured against** — the low nibble the front's, bits 4 through
/// 7 the rear's — and they are **derived at spawn from the section at full**
/// rather than authored: `0x10030260` computes each as
/// [`appearance_reference`] and sets [`AUTHORED_REFERENCE_BIT`] so it is done
/// once. Per facing,
///
/// ```text
/// level = (int)( 15.0 - (armour + structure) * 3.0 / reference )
/// ```
///
/// with the cast truncating as `_ftol` does, so a section at or above its
/// reference gives a negative level rather than a rounded zero.
///
/// **The original divides the armour by four and this does not, and that is
/// not a weighting.** `[0x10099FBC]` is the multiplier the spawn pass has
/// just applied to the player's own armour — 4.0 at every one of the three
/// difficulties, against 1.0, 3.0 and 4.0 for everyone else — so the divide
/// takes the stored armour back to the points the reference was computed
/// from. This project stores armour in points, so it divides by nothing; the
/// balance lever of ADR 0014 is the multiplier here and is taken out
/// explicitly.
///
/// **A facing whose reference is zero is skipped** and contributes nothing,
/// and the **rear facing is computed for the three torsos alone** — the
/// loop's arms are its section index plus one against 2, 3 and 4, and every
/// other section's rear level stays at the zero the loop head writes. The
/// larger of the two is what shows, so a Mech with a stripped back and an
/// intact front looks damaged from every angle.
///
/// The consumer is `0x1005B367`, which refuses a level outside `1..=15` or one
/// no worse than the node's current one — **so a section's appearance only ever
/// worsens**. Nothing in a mission repairs armour, so recomputing it each frame
/// gives the same answer as the original's high-water mark; see
/// `docs/behavior/damage-resolution.md`, *The damage appearance*.
#[must_use]
pub fn damage_appearance_level(
    section: &SectionDurability,
    built: &SectionDurability,
    metadata: u16,
    location: BodyLocation,
    durability_scale: f32,
) -> u8 {
    damage_appearance_level_scaled(
        section,
        built,
        metadata,
        location,
        durability_scale,
        durability_scale,
    )
}

/// [`damage_appearance_level`] with the armour and the structure divided
/// back out by their own factors: the armour by the durability lever times
/// the difficulty's multiplier (`ChassisSpec::armour_scale`), the structure
/// by the lever alone (`ChassisSpec::structure_scale`). The original divides
/// the stored armour by its difficulty multiplier here (`0x10037F4B`,
/// `0x10037F89`) and the structure by nothing.
#[must_use]
pub fn damage_appearance_level_scaled(
    section: &SectionDurability,
    built: &SectionDurability,
    metadata: u16,
    location: BodyLocation,
    armour_scale: f32,
    structure_scale: f32,
) -> u8 {
    // **The balance lever is divided back out** of both the live points and
    // the reference they are measured against, because the scale is a choice
    // about how long a fight lasts and not about what a Mech looks like. See
    // ADR 0014 and `mercs_sim::mech::ChassisSpec::durability_scale`.
    let positive = |factor: f32| {
        if factor.is_finite() && factor > 0.0 {
            factor
        } else {
            1.0
        }
    };
    let armour_scale = positive(armour_scale);
    let structure_scale = positive(structure_scale);
    let authored = metadata & AUTHORED_REFERENCE_BIT != 0;
    let structure_at_full = built.internal / structure_scale;
    let facing = |armour: f32, armour_at_full: f32, nibble: u16| -> i32 {
        let reference = if authored {
            nibble
        } else {
            appearance_reference(armour_at_full / armour_scale, structure_at_full)
        };
        if reference == 0 {
            return 0;
        }
        let quantity = (armour / armour_scale + section.internal / structure_scale) * LEVEL_FACTOR
            / f32::from(reference);
        (LEVEL_TOP - quantity) as i32
    };
    let front = facing(section.front_armor, built.front_armor, metadata & 0x0F);
    let rear = if location.supports_rear_armor() {
        facing(section.rear_armor, built.rear_armor, (metadata & 0xF0) >> 4)
    } else {
        0
    };
    u8::try_from(front.max(rear).clamp(0, 15)).unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageResolution {
    pub applied: bool,
    pub facing: ArmorFacing,
    pub damage: f32,
    pub armor_before: f32,
    pub armor_after: f32,
    pub internal_before: f32,
    pub internal_after: f32,
    pub overflow_to_internal: f32,
    pub armor_breached: bool,
    pub section_depleted: bool,
}

pub fn apply_classic_damage(
    section: &mut SectionDurability,
    facing: ArmorFacing,
    damage: f32,
) -> DamageResolution {
    let armor = match facing {
        ArmorFacing::Front => &mut section.front_armor,
        ArmorFacing::Rear => &mut section.rear_armor,
    };
    let armor_before = *armor;
    let internal_before = section.internal;
    if damage <= 0.0 || damage.is_nan() {
        return DamageResolution {
            applied: false,
            facing,
            damage,
            armor_before,
            armor_after: armor_before,
            internal_before,
            internal_after: internal_before,
            overflow_to_internal: 0.0,
            armor_breached: false,
            section_depleted: internal_before <= 0.0,
        };
    }

    *armor -= damage;
    let armor_breached = *armor <= 0.0;
    let overflow_to_internal = if armor_breached { -*armor } else { 0.0 };
    if armor_breached {
        section.internal += *armor;
        *armor = 0.0;
    }

    DamageResolution {
        applied: true,
        facing,
        damage,
        armor_before,
        armor_after: *armor,
        internal_before,
        internal_after: section.internal,
        overflow_to_internal,
        armor_breached,
        section_depleted: section.internal <= 0.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreachRoll {
    NoEffect,
    DamageCriticalSlot,
    DestroySection,
}

pub fn classify_breach_roll(roll: u8) -> BreachRoll {
    match roll {
        12 => BreachRoll::DestroySection,
        0..=19 => BreachRoll::DamageCriticalSlot,
        _ => BreachRoll::NoEffect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section() -> SectionDurability {
        SectionDurability {
            front_armor: 10.0,
            rear_armor: 4.0,
            internal: 8.0,
        }
    }

    #[test]
    fn resolves_torso_cluster_and_rear_flag() {
        assert_eq!(
            resolve_classic_hit(3 | REAR_HIT_FLAG, Some(0)),
            Ok(ResolvedHit {
                location: BodyLocation::LeftTorso,
                facing: ArmorFacing::Rear,
            })
        );
        assert_eq!(
            resolve_classic_hit(3, Some(1)).unwrap().location,
            BodyLocation::CenterTorso
        );
        assert_eq!(
            resolve_classic_hit(3, Some(2)).unwrap().location,
            BodyLocation::RightTorso
        );
    }

    #[test]
    fn preserves_ordinary_impact_speed_gate_and_arithmetic() {
        assert_eq!(classic_impact_damage(2.0), None);
        assert_eq!(classic_impact_damage(f32::NAN), None);
        assert_eq!(classic_impact_damage(150.0), Some(3.0));
    }

    #[test]
    fn collision_normal_selects_head_side_or_split_legs() {
        assert_eq!(
            classic_collision_hits(-0.867, 0.0, 4.0, 50, None),
            CollisionHitSet::One(CollisionHit {
                location: BodyLocation::Head,
                damage: 4.0,
            })
        );
        assert_eq!(
            classic_collision_hits(0.7072, 0.0, 4.0, 50, None),
            CollisionHitSet::BothLegs { damage_each: 2.0 }
        );
        assert_eq!(
            classic_collision_hits(0.0, 90.0, 4.0, 50, None),
            CollisionHitSet::One(CollisionHit {
                location: BodyLocation::LeftArm,
                damage: 4.0,
            })
        );
        assert_eq!(
            classic_collision_hits(0.0, -90.0, 4.0, 50, None),
            CollisionHitSet::One(CollisionHit {
                location: BodyLocation::RightArm,
                damage: 4.0,
            })
        );
        assert_eq!(
            classic_collision_hits(COLLISION_NORMAL_HEAD_THRESHOLD, 0.0, 4.0, 50, None,),
            CollisionHitSet::One(CollisionHit {
                location: BodyLocation::RightTorso,
                damage: 4.0,
            })
        );
        assert_eq!(
            classic_collision_hits(COLLISION_NORMAL_LEG_THRESHOLD, 0.0, 4.0, 50, None,),
            CollisionHitSet::One(CollisionHit {
                location: BodyLocation::RightTorso,
                damage: 4.0,
            })
        );
    }

    #[test]
    fn collision_bearing_boundaries_and_head_mass_scaling_match_legacy() {
        for (bearing, expected) in [
            (-136.0, BodyLocation::RightTorso),
            (-135.0, BodyLocation::RightArm),
            (-45.0, BodyLocation::RightArm),
            (-44.0, BodyLocation::RightTorso),
            (44.0, BodyLocation::LeftTorso),
            (45.0, BodyLocation::LeftArm),
            (135.0, BodyLocation::LeftArm),
            (136.0, BodyLocation::LeftTorso),
        ] {
            let CollisionHitSet::One(hit) = classic_collision_hits(0.0, bearing, 4.0, 50, None)
            else {
                panic!("side collision must produce one hit");
            };
            assert_eq!(hit.location, expected);
        }
        assert_eq!(
            classic_collision_hits(-1.0, 0.0, 4.0, 50, Some(100)),
            CollisionHitSet::One(CollisionHit {
                location: BodyLocation::Head,
                damage: 16.0,
            })
        );
        assert_eq!(
            classic_collision_hits(-1.0, 0.0, 4.0, 100, Some(10)),
            CollisionHitSet::One(CollisionHit {
                location: BodyLocation::Head,
                damage: 4.0,
            })
        );
    }

    #[test]
    fn category_b0_network_path_ignores_speed_and_damage_option() {
        assert_eq!(
            classic_world_collision_damage(true, Some(0x00b0), 0.0, false),
            WorldCollisionDamagePlan {
                actor: ActorCollisionDamage::FixedBothLegs { damage_each: 50.0 },
                collider: ColliderCollisionDamage::Destroy,
                effect_id: Some(13),
            }
        );
    }

    #[test]
    fn ordinary_world_collision_separates_actor_and_object_damage_gates() {
        assert_eq!(
            classic_world_collision_damage(false, Some(0x0200), 150.0, false),
            WorldCollisionDamagePlan {
                actor: ActorCollisionDamage::None,
                collider: ColliderCollisionDamage::ApplyDamage { damage: 3.0 },
                effect_id: None,
            }
        );
        assert_eq!(
            classic_world_collision_damage(false, Some(0x02b0), 150.0, true),
            WorldCollisionDamagePlan {
                actor: ActorCollisionDamage::ResolveContact { damage: 3.0 },
                collider: ColliderCollisionDamage::Destroy,
                effect_id: Some(13),
            }
        );
    }

    #[test]
    fn ignores_rear_flag_for_non_torso_locations() {
        assert_eq!(
            resolve_classic_hit(5 | REAR_HIT_FLAG, None).unwrap(),
            ResolvedHit {
                location: BodyLocation::LeftArm,
                facing: ArmorFacing::Front,
            }
        );
    }

    #[test]
    fn rejects_invalid_location_inputs() {
        assert_eq!(
            resolve_classic_hit(0, None),
            Err(HitLocationError::InvalidCode)
        );
        assert_eq!(
            resolve_classic_hit(9, None),
            Err(HitLocationError::InvalidCode)
        );
        assert_eq!(
            resolve_classic_hit(3, None),
            Err(HitLocationError::InvalidTorsoRoll)
        );
        assert_eq!(
            resolve_classic_hit(3, Some(3)),
            Err(HitLocationError::InvalidTorsoRoll)
        );
    }

    #[test]
    fn armor_absorbs_damage_above_zero() {
        let mut state = section();
        let result = apply_classic_damage(&mut state, ArmorFacing::Front, 3.0);
        assert_eq!(state.front_armor, 7.0);
        assert_eq!(state.internal, 8.0);
        assert!(!result.armor_breached);
        assert_eq!(result.overflow_to_internal, 0.0);
    }

    /// The rear armour taken to nothing on the fixture's section. A row is
    /// (its name, the damage, the internal structure left, the overflow into
    /// it, whether the armour breached, whether the section depleted; `None`
    /// where the row does not say).
    #[test]
    fn the_rear_armour_taken_to_nothing_breaches_and_overflows_into_the_structure() {
        for (row, damage, internal, overflow, breached, depleted) in [
            (
                "exact_armor_depletion_counts_as_a_breach",
                4.0,
                8.0,
                0.0,
                Some(true),
                None,
            ),
            (
                "negative_armor_remainder_overflows_into_internal_structure",
                7.0,
                5.0,
                3.0,
                None,
                Some(false),
            ),
        ] {
            let mut state = section();
            let result = apply_classic_damage(&mut state, ArmorFacing::Rear, damage);
            assert_eq!(state.rear_armor, 0.0, "{row}");
            assert_eq!(state.internal, internal, "{row}");
            assert_eq!(result.overflow_to_internal, overflow, "{row}");
            if let Some(breached) = breached {
                assert_eq!(result.armor_breached, breached, "{row}");
            }
            if let Some(depleted) = depleted {
                assert_eq!(result.section_depleted, depleted, "{row}");
            }
        }
    }

    #[test]
    fn internal_depletion_is_reported_without_hiding_the_remainder() {
        let mut state = section();
        let result = apply_classic_damage(&mut state, ArmorFacing::Rear, 20.0);
        assert_eq!(state.internal, -8.0);
        assert!(result.section_depleted);
    }

    #[test]
    fn nonpositive_and_nan_damage_are_ignored() {
        for damage in [0.0, -1.0, f32::NAN] {
            let mut state = section();
            assert!(!apply_classic_damage(&mut state, ArmorFacing::Front, damage).applied);
            assert_eq!(state, section());
        }
    }

    #[test]
    fn classifies_breach_roll_boundaries() {
        assert_eq!(classify_breach_roll(0), BreachRoll::DamageCriticalSlot);
        assert_eq!(classify_breach_roll(11), BreachRoll::DamageCriticalSlot);
        assert_eq!(classify_breach_roll(12), BreachRoll::DestroySection);
        assert_eq!(classify_breach_roll(19), BreachRoll::DamageCriticalSlot);
        assert_eq!(classify_breach_roll(20), BreachRoll::NoEffect);
        assert_eq!(classify_breach_roll(99), BreachRoll::NoEffect);
    }

    /// The four axis cases `0x10045fd8` answers without touching its table.
    #[test]
    fn the_direction_heading_matches_the_tables_axis_cases() {
        assert_eq!(classic_direction_heading_degrees(0.0, 1.0), 0.0);
        assert_eq!(classic_direction_heading_degrees(0.0, -1.0), 180.0);
        assert_eq!(classic_direction_heading_degrees(1.0, 0.0), 90.0);
        assert_eq!(classic_direction_heading_degrees(-1.0, 0.0), -90.0);
        assert_eq!(classic_direction_heading_degrees(0.0, 0.0), 45.0);
    }

    /// A shot flying the way the target faces came from behind it; one flying
    /// against the target's nose came from in front. The arc is the shot's
    /// course, so both answers hold at every heading.
    #[test]
    fn the_rear_arc_is_the_shots_course_against_the_targets_nose() {
        for heading in [0.0f32, 45.0, 90.0, 179.0, 270.0, -30.0, 720.0] {
            let radians = heading.to_radians();
            let (nose_x, nose_z) = (radians.sin(), radians.cos());
            assert!(
                classic_rear_facing(heading, nose_x, nose_z),
                "a shot chasing the nose at {heading} is a rear hit"
            );
            assert!(
                !classic_rear_facing(heading, -nose_x, -nose_z),
                "a shot meeting the nose at {heading} is a front hit"
            );
        }
    }

    /// The arc is open at `±90`, so a round crossing exactly abeam meets front
    /// armour — `fcomp` against `90.0` and `-90.0` with the equal case falling
    /// out of the flag.
    #[test]
    fn a_shot_exactly_abeam_meets_front_armour() {
        assert!(!classic_rear_facing(0.0, 1.0, 0.0));
        assert!(!classic_rear_facing(0.0, -1.0, 0.0));
        assert!(classic_rear_facing(0.0, 1.0, 0.001));
        assert!(classic_rear_facing(0.0, -1.0, 0.001));
    }

    /// The wrap is `fmod` plus one correction on each side, not `rem_euclid`:
    /// a target facing `350` shot at by something firing along `+Z` is a rear
    /// hit, and folding the difference onto `[0, 360)` would lose it.
    #[test]
    fn the_bearing_wraps_across_the_seam() {
        assert!(classic_rear_facing(350.0, 0.0, 1.0));
        assert!(classic_rear_facing(10.0, 0.0, 1.0));
        assert!(!classic_rear_facing(170.0, 0.0, 1.0));
        assert!(!classic_rear_facing(-170.0, 0.0, 1.0));
    }

    /// **Where the course and the entry point part company.** A round crossing
    /// the front quarter flies from ahead of the target to behind it, so it
    /// can enter the box past the centre line while still being a front hit —
    /// which the position rule this project used to carry got wrong.
    #[test]
    fn a_glancing_front_quarter_shot_is_not_a_rear_hit() {
        // Facing +Z, and the round flies from the front-right toward the
        // back-left, eighty degrees off the target's nose.
        for course_degrees in [-100.0f32, -120.0, -170.0, 100.0, 120.0, 170.0] {
            let course = course_degrees.to_radians();
            assert!(
                !classic_rear_facing(0.0, course.sin(), course.cos()),
                "a round on course {course_degrees} meets front armour"
            );
        }
    }

    /// A section at given remaining front armour, rear armour and structure.
    fn worn(front: f32, rear: f32, internal: f32) -> SectionDurability {
        SectionDurability {
            front_armor: front,
            rear_armor: rear,
            internal,
        }
    }

    /// A centre torso built with sixty points of front armour, twenty of
    /// rear and thirty of structure, at a share of what it started with.
    fn torso(share: f32) -> SectionDurability {
        worn(60.0 * share, 20.0 * share, 30.0 * share)
    }

    fn level_of(now: &SectionDurability, meta: u16, scale: f32) -> u8 {
        damage_appearance_level(now, &torso(1.0), meta, BodyLocation::CenterTorso, scale)
    }

    /// **The reference is a snapshot of the section at full**, in fives and
    /// capped at fifteen (`0x100302B6`). Ninety points of front armour and
    /// structure is eighteen fives, so it caps.
    #[test]
    fn the_reference_is_the_section_at_full_in_fives_capped_at_fifteen() {
        assert_eq!(appearance_reference(60.0, 30.0), 15, "capped");
        assert_eq!(appearance_reference(20.0, 30.0), 10);
        assert_eq!(appearance_reference(0.0, 12.0), 2);
        assert_eq!(appearance_reference(0.0, 4.0), 0, "below one is skipped");
        assert_eq!(appearance_reference(0.0, 0.0), 0);
    }

    /// **The level runs the right way and reaches both ends.** An intact
    /// section is below one, which the consumer refuses, and a stripped one
    /// is fifteen.
    #[test]
    fn the_damage_appearance_level_runs_from_intact_to_stripped() {
        assert_eq!(level_of(&torso(1.0), 0, 1.0), 0, "intact is zero");
        assert_eq!(level_of(&torso(0.0), 0, 1.0), 15, "nothing left is fifteen");
        let mut previous = 0;
        for step in 0..=20 {
            let level = level_of(&torso(1.0 - 0.05 * step as f32), 0, 1.0);
            assert!(level >= previous, "step {step}: {level} after {previous}");
            previous = level;
        }
        assert_eq!(previous, 15);
    }

    /// **The balance lever must not change the picture.** A chassis doubled
    /// by ADR 0014 is measured against its own doubled reference, so the same
    /// share of a section left gives the same level.
    #[test]
    fn the_durability_scale_is_divided_back_out() {
        for step in 0..=20 {
            let share = 1.0 - 0.05 * step as f32;
            let authored = damage_appearance_level(
                &torso(share),
                &torso(1.0),
                0,
                BodyLocation::CenterTorso,
                1.0,
            );
            let doubled = damage_appearance_level(
                &worn(120.0 * share, 40.0 * share, 60.0 * share),
                &worn(120.0, 40.0, 60.0),
                0,
                BodyLocation::CenterTorso,
                2.0,
            );
            assert_eq!(authored, doubled, "at {share} of the section left");
        }
    }

    /// **The difficulty's multiplier is divided out of the armour alone**
    /// (D6): a section whose armour was tripled at spawn and whose structure
    /// was not looks as the authored one does at every share left; dividing
    /// the structure by the armour's factor too, the control, reads
    /// otherwise.
    #[test]
    fn the_difficulty_is_divided_out_of_the_armour_alone() {
        let built = worn(180.0, 60.0, 30.0);
        // Derived references (0) and an authored nibble of 15 (the mark): the
        // second does not scale with the section, so it is where dividing
        // the structure by the armour's factor, the control, shows.
        for meta in [0, AUTHORED_REFERENCE_BIT | 0x000F] {
            let level = |share: f32, structure_scale: f32| {
                damage_appearance_level_scaled(
                    &worn(180.0 * share, 60.0 * share, 30.0 * share),
                    &built,
                    meta,
                    BodyLocation::CenterTorso,
                    3.0,
                    structure_scale,
                )
            };
            let mut control_differs = false;
            for step in 0..=20 {
                let share = 1.0 - 0.05 * step as f32;
                let authored = damage_appearance_level(
                    &worn(60.0 * share, 20.0 * share, 30.0 * share),
                    &worn(60.0, 20.0, 30.0),
                    meta,
                    BodyLocation::CenterTorso,
                    1.0,
                );
                assert_eq!(authored, level(share, 1.0), "{meta:#x} at {share} left");
                control_differs |= level(share, 3.0) != authored;
            }
            if meta != 0 {
                assert!(control_differs, "the control reads otherwise somewhere");
            }
        }
    }

    /// **A record that carries the mark keeps its authored nibbles**, which
    /// is the guard at `0x10030260`: the spawn pass computes the references
    /// only for a word without it. Sixteen of the archive's sections have it.
    #[test]
    fn the_authored_mark_keeps_the_records_own_nibbles() {
        // Front reference 1 against a torso that would derive 15. A smaller
        // reference is a **larger** divisor result, so it darkens later, not
        // sooner: with a reference of one the level clears zero only under
        // five points of armour and structure together.
        let marked = AUTHORED_REFERENCE_BIT | 0x0001;
        assert_eq!(level_of(&torso(1.0), marked, 1.0), 0);
        assert!(
            level_of(&torso(0.5), marked, 1.0) < level_of(&torso(0.5), 0, 1.0),
            "an authored reference of one darkens later than a derived fifteen"
        );
        assert_eq!(level_of(&torso(0.5), marked, 1.0), 0);
        assert_eq!(level_of(&torso(0.0), marked, 1.0), 15);
    }

    /// **A facing whose reference is zero is skipped**, which is the guard on
    /// each branch of `0x100217F7`. A section too small to reach one five —
    /// under five points of armour and structure together — therefore never
    /// darkens however hurt it is.
    #[test]
    fn a_facing_too_small_to_have_a_reference_is_skipped() {
        let tiny = worn(0.0, 0.0, 4.0);
        assert_eq!(
            damage_appearance_level(
                &worn(0.0, 0.0, 0.0),
                &tiny,
                0,
                BodyLocation::CenterTorso,
                1.0
            ),
            0,
            "a four-point section has no reference and never darkens"
        );
        // A rear facing with nothing built has none either, so the front
        // alone speaks.
        let front_only = worn(60.0, 0.0, 30.0);
        assert_eq!(
            damage_appearance_level(
                &worn(0.0, 0.0, 0.0),
                &front_only,
                0,
                BodyLocation::CenterTorso,
                1.0
            ),
            15
        );
    }

    /// **The worse of the two facings is what shows**, and the rear is
    /// computed for the three torsos alone: the loop's arms are the section
    /// index plus one against 2, 3 and 4, so an arm with a stripped rear
    /// value in its record is still drawn from its front.
    #[test]
    fn the_worse_facing_shows_and_only_a_torso_has_a_rear_one() {
        let built = torso(1.0);
        let stripped_back = worn(60.0, 0.0, 30.0);
        assert!(
            damage_appearance_level(&stripped_back, &built, 0, BodyLocation::CenterTorso, 1.0) > 0,
            "a torso with a stripped back looks damaged from every angle"
        );
        assert_eq!(
            damage_appearance_level(&stripped_back, &built, 0, BodyLocation::LeftArm, 1.0),
            0,
            "an arm has no rear facing, so its rear armour cannot darken it"
        );
    }
}

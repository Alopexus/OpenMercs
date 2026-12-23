//! **A Clan Jenner stands on the Jenner IIC's chassis** (both presets,
//! `RULE` version 155, ADR 0329; a player's report: "MAS6CAM1 has the enemy
//! lance using an inner sphere jenner instead of a Jenner IIC"): a
//! correction of the original's data.
//!
//! A spawn names a chassis, which is the model, its hit shapes, its gait and
//! its picture on the target page, and a configuration, which is the
//! weapons, the armour and the engine. The archive holds two Jenners: the
//! Inner Sphere's, the chassis `isjenner` with the configurations `jen..`,
//! and the Clans' Jenner IIC, `jenner` with `jnr..`. `dom1scn1`, the mission
//! of `MAS6CAM1`, puts the Clan configuration `jnr00std` on the Inner
//! Sphere's chassis (`DOM1ENS3`, "Unknown Mech"), in the DOS release and in
//! both of Titanium's archives. It is the one such spawn: the other thirteen
//! placed on `isjenner` carry `jen00std` and fight for the Inner Sphere or
//! for pirates. A generated contract draws the two together, `jnr` with
//! `jenner` and only where the enemy is a Clan, `jen` with `isjenner` and
//! only where it is not.
//!
//! [`ClanJenner::Iic`], both columns, puts a spawn of that pair on `jenner`.
//! Nothing else of it changes. Every recording made before 155 replays
//! [`ClanJenner::InnerSphere`], the default of every harness.

/// Which chassis a spawn of the Clans' Jenner on the Inner Sphere's takes
/// (`RULE` version 155).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClanJenner {
    /// The one its record names, the Inner Sphere's: every archive's, every
    /// recording made before `RULE` version 155, and every harness.
    #[default]
    InnerSphere,
    /// The Jenner IIC's own: both columns.
    Iic,
}

/// The Inner Sphere Jenner's chassis resource.
const INNER_SPHERE: &str = "isjenner";
/// The Jenner IIC's chassis resource.
const IIC: &str = "jenner";
/// The first three letters of the Jenner IIC's configurations.
const IIC_KEY: &str = "jnr";

/// The chassis a spawn of `chassis` and `configuration` stands on under
/// `rule`; `None` where it keeps the one its record names.
#[must_use]
pub fn chassis(rule: ClanJenner, chassis: &str, configuration: &str) -> Option<&'static str> {
    (rule == ClanJenner::Iic
        && chassis.eq_ignore_ascii_case(INNER_SPHERE)
        && configuration
            .get(..IIC_KEY.len())
            .is_some_and(|key| key.eq_ignore_ascii_case(IIC_KEY)))
    .then_some(IIC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_archives_own_pair_stays_under_the_rule_before() {
        assert_eq!(ClanJenner::default(), ClanJenner::InnerSphere);
        assert_eq!(
            chassis(ClanJenner::InnerSphere, "isjenner", "jnr00std"),
            None
        );
    }

    #[test]
    fn only_the_clan_configuration_on_the_inner_sphere_chassis_moves() {
        let rule = ClanJenner::Iic;
        assert_eq!(chassis(rule, "isjenner", "jnr00std"), Some("jenner"));
        assert_eq!(chassis(rule, "ISJENNER", "JNR00STD"), Some("jenner"));
        for (body, configuration) in [
            ("isjenner", "jen00std"),
            ("isJenner", "jen00std"),
            ("jenner", "jnr00std"),
            ("phantom", "ptm00std"),
            ("turretb", "jnr00std"),
            ("isjenner", ""),
        ] {
            assert_eq!(chassis(rule, body, configuration), None, "{body}");
        }
    }
}

//! Explicit Enhanced slope material choices (owner D13). These are art-direction
//! candidates, not recovered geology. Unknown textures receive no guessed pair.
//! Ground identity comes from the committed G1 census; references and exceptions
//! are documented in docs/world-assets/slope-materials.md.
use mercs_texgen::recipe::Recipe;

pub const LEVER: &str = "MERCS_SLOPE_MATERIALS";

#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub base: &'static str,
    pub steep: &'static str,
    pub reference: &'static str,
}

/// A named surface, its shallow material, exposed substrate and provenance.
/// Shared GRASS00 deliberately shares one review candidate across grass cities.
pub const CHOICES: &[(&str, &str, &str, &str)] = &[
    (
        "SIG1GROU",
        "SIG1GROU",
        "SIG1CLIF",
        "SIG family: G1 ground/cliff pair",
    ),
    (
        "SIG1CLIF",
        "SIG1GROU",
        "SIG1CLIF",
        "SIG family: G1 ground/cliff pair",
    ),
    (
        "IVA1GROU",
        "IVA1GROU",
        "IVA1CLIF",
        "Ice: G1 snow/cliff pair",
    ),
    (
        "IVA1CLIF",
        "IVA1GROU",
        "IVA1CLIF",
        "Ice: G1 snow/cliff pair",
    ),
    (
        "SPAICE1",
        "SPAICE1",
        "IVA1CLIF",
        "Ice: explicit pale cliff candidate",
    ),
    (
        "MCC1GROU",
        "MCC1GROU",
        "MCC1ROCK",
        "McComb: G1 sand/rock pair",
    ),
    (
        "MCC2GROU",
        "MCC2GROU",
        "MCC1ROCK",
        "McComb: G1 sand/rock pair",
    ),
    (
        "MCC1ROCK",
        "MCC1GROU",
        "MCC1ROCK",
        "McComb: G1 sand/rock pair",
    ),
    (
        "LUT1GRO1",
        "LUT1GRO1",
        "DOW1GRO2",
        "Luthien urban wastes: dark grey stone candidate; world-lore.md",
    ),
    (
        "LUT3GRO1",
        "LUT3GRO1",
        "DOW1GRO2",
        "Luthien valley: dark non-volcanic stone candidate; world-lore.md",
    ),
    (
        "LUT3GRO3",
        "LUT3GRO3",
        "DOW1GRO2",
        "Luthien valley: dark non-volcanic stone candidate; world-lore.md",
    ),
    (
        "GRASS00",
        "GRASS00",
        "MOU1GRO3",
        "Grass cities: neutral grey exposed stone candidate; G1 floor census",
    ),
    (
        "BUZ1GRO1",
        "BUZ1GRO2",
        "BUZ1GRO3",
        "BUZ family: G1 soil/rock pair",
    ),
    (
        "BUZ1GRO2",
        "BUZ1GRO2",
        "BUZ1GRO3",
        "BUZ family: G1 soil/rock pair",
    ),
    (
        "BUZ1GRO3",
        "BUZ1GRO2",
        "BUZ1GRO3",
        "BUZ family: G1 soil/rock pair",
    ),
    (
        "DOM1GRO1",
        "DOM1GRO1",
        "DOM1GRO3",
        "DOM family: G1 soil/rock pair",
    ),
    (
        "DOM1GRO3",
        "DOM1GRO1",
        "DOM1GRO3",
        "DOM family: G1 soil/rock pair",
    ),
    (
        "DOW1GRO1",
        "DOW1GRO1",
        "DOW1GRO2",
        "DOW family: G1 soil/rock pair",
    ),
    (
        "DOW1GRO2",
        "DOW1GRO1",
        "DOW1GRO2",
        "DOW family: G1 soil/rock pair",
    ),
    (
        "MOU1GRO1",
        "MOU1GRO1",
        "MOU1GRO3",
        "MOU family: G1 soil/rock pair",
    ),
    (
        "MOU1GRO3",
        "MOU1GRO1",
        "MOU1GRO3",
        "MOU family: G1 soil/rock pair",
    ),
    (
        "WOU1GRO1",
        "WOU1GRO1",
        "WOU1GRO3",
        "WOU family: G1 grass/rock pair",
    ),
    (
        "WOU1GRO3",
        "WOU1GRO1",
        "WOU1GRO3",
        "WOU family: G1 grass/rock pair",
    ),
    (
        "MED1GRO1",
        "MED1GRO1",
        "MCC1ROCK",
        "MED family: G1 MED1GRO3 shares MCC1ROCK pixels",
    ),
    (
        "OUT1GROU",
        "OUT1GROU",
        "MOU1GRO3",
        "OUT family: neutral grey stone candidate under grass",
    ),
    (
        "REV1GRO1",
        "REV1GRO1",
        "WOU1GRO3",
        "Rev: pale exposed stone candidate under grass",
    ),
    (
        "ROG1GRO1",
        "ROG1GRO1",
        "DOM1GRO3",
        "Rog: dark grey stone candidate under olive grass",
    ),
    (
        "ROG1GRO3",
        "ROG1GRO3",
        "DOM1GRO3",
        "Rog: dark grey stone candidate under gravel",
    ),
    (
        "SUR1GRO1",
        "SUR1GRO1",
        "MOU1GRO3",
        "Sur: neutral stone candidate under grass",
    ),
    (
        "SUR1GRO3",
        "SUR1GRO3",
        "MOU1GRO3",
        "Sur: neutral stone candidate under grass",
    ),
    (
        "WOL1GROU",
        "WOL1GROU",
        "DOW1GRO2",
        "Wolcott salt marsh: dark stone candidate; world-lore.md",
    ),
    (
        "GRA1GRO1",
        "GRA1GRO1",
        "GRA1GRO3",
        "Gravenhague: G1 dry seabed pair; world-lore.md",
    ),
    (
        "GRA1GRO2",
        "GRA1GRO1",
        "GRA1GRO3",
        "Gravenhague: G1 dry seabed pair; world-lore.md",
    ),
    (
        "GRA1GRO3",
        "GRA1GRO1",
        "GRA1GRO3",
        "Gravenhague: G1 dry seabed pair; world-lore.md",
    ),
    (
        "BIG1GRO1",
        "BIG1GRO1",
        "MOU1GRO3",
        "Big: grey stone candidate under bare earth",
    ),
    (
        "BIG1GRO3",
        "BIG1GRO3",
        "MOU1GRO3",
        "Big: grey stone candidate under grass",
    ),
    (
        "MYB1GRO1",
        "MYB1GRO1",
        "MOU1GRO3",
        "Myb: grey stone candidate under green-grey earth",
    ),
    (
        "MYB1GRO2",
        "MYB1GRO2",
        "MOU1GRO3",
        "Myb: grey stone candidate under grass",
    ),
    (
        "REC1GRO1",
        "REC1GRO1",
        "DOM1GRO3",
        "Rec: dark stone candidate under brown earth",
    ),
    (
        "TRA1GROU",
        "TRA1GROU",
        "DOM1GRO3",
        "Training: dark stone candidate under bare earth",
    ),
];

/// `MERCS_SHEET_STEEP=map|<from>,<to>` (T5): the steep band of the
/// archive's faces and the authored and remade sheets, in degrees, apart from
/// the relief ground's (`crate::relief_ground::STEEP_LEVER`,
/// `MERCS_RELIEF_STEEP`). `map`, or unset, takes each pair's own
/// ([`SHEET_BANDS`]).
pub const SHEET_LEVER: &str = "MERCS_SHEET_STEEP";

/// **Which surfaces a band is for** (T5, the owner's terrain census decision
/// 5, 2026-10-13: "Two steep bands: one for the relief ground, one for the
/// archive's faces and authored sheets (today one band moves both)").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// The relief ground drawn in the floor's place (G4), in the floor's
    /// pair: [`RELIEF_BANDS`], `MERCS_RELIEF_STEEP`.
    Relief,
    /// The archive's faces and the authored and remade sheets, each in its
    /// image's pair: [`SHEET_BANDS`], [`SHEET_LEVER`].
    Sheets,
}

impl Surface {
    /// The lever that names this surface's band.
    #[must_use]
    pub fn lever(self) -> &'static str {
        match self {
            Surface::Relief => crate::relief_ground::STEEP_LEVER,
            Surface::Sheets => SHEET_LEVER,
        }
    }

    /// The per-pair table this surface's band comes from.
    #[must_use]
    pub fn bands(self) -> &'static [(&'static str, [f64; 2], &'static str)] {
        match self {
            Surface::Relief => RELIEF_BANDS,
            Surface::Sheets => SHEET_BANDS,
        }
    }
}

/// **The relief ground's own band per pair** (T5), by the pair's shallow
/// material: [`BANDS`] today, so the default draws as before. The Q25 review
/// varies this one; the archive's faces keep [`SHEET_BANDS`].
pub const RELIEF_BANDS: &[(&str, [f64; 2], &str)] = BANDS;

/// **The archive's faces' and the sheets' own band per pair** (T5): [`BANDS`]
/// today, so the default draws as before.
pub const SHEET_BANDS: &[(&str, [f64; 2], &str)] = BANDS;

/// **A steep band of a pair's own** (N09), in degrees, by the pair's shallow
/// material: where a map's own surfaces are steeper by design, so the review
/// band (`crate::relief_ground::STEEP_DEGREES`, 5-12) covers too much of
/// them. A pair with no row takes the review band. Since T5 it is both
/// surfaces' default ([`RELIEF_BANDS`], [`SHEET_BANDS`]), each with its own
/// lever: `MERCS_RELIEF_STEEP` naming a band overrides every row for the
/// relief ground, `MERCS_SHEET_STEEP` for the faces and sheets, and `map`
/// keeps the rows.
///
/// Luthien's three ground images (the owner's B2, 2026-10-05: "on LUT it
/// might be too aggressive"): under 5-12 the shading review's mask channel
/// finds 34-61% of `lut4scn1`'s world pixels full steep and 9-32% in the
/// blend (N04's census, repeated by N09), because its archive valley faces
/// are steeper than 12° by design. Under 15-30 the full share is 9-12% and
/// the blend 5-9%; 10-20 and 20-35 are the neighbouring candidates
/// (14-16% and 5-9% full). SIG2's pair keeps the review band he accepted.
/// Review candidates, measured, not recovered.
pub const BANDS: &[(&str, [f64; 2], &str)] = &[
    (
        "LUT1GRO1",
        [15.0, 30.0],
        "N09: Luthien urban wastes, less steep material (owner B2)",
    ),
    (
        "LUT3GRO1",
        [15.0, 30.0],
        "N09: Luthien valley, less steep material (owner B2)",
    ),
    (
        "LUT3GRO3",
        [15.0, 30.0],
        "N09: Luthien valley, less steep material (owner B2)",
    ),
];

/// **The relief ground's band per scene, over its pair's row** (T6, the
/// owner's Q25 of stage 1: per-scene rows "yes", their values from his
/// terrain session). Two floor materials span two terrain types in the
/// terrain census (`scratch-terrain-census/census.md`): `MCC1GROU` (the
/// `mcc1`, `mcc3`, `mcc5` and `mcc6` sand deserts, the `mcc4` and `mcc7`
/// cities) and `GRASS00` (the `bet1`-`bet5` cities, `dou1`'s stony ground).
/// A row names a scene by its prefix (`mcc1` takes `mcc1scn1` and any
/// other `mcc1` scene), the pair's shallow material and the band, in
/// degrees. **Every row holds today's band** (the review band, 5-12, which
/// both pairs take) until the session picks; `MERCS_RELIEF_STEEP` naming a
/// band still overrides every row. The archive's faces and the sheets keep
/// [`SHEET_BANDS`].
pub const SCENE_RELIEF_BANDS: &[(&str, &str, [f64; 2], &str)] = &[
    (
        "mcc1",
        "MCC1GROU",
        [5.0, 12.0],
        "Proserpina crystal desert (today's band)",
    ),
    (
        "mcc3",
        "MCC1GROU",
        [5.0, 12.0],
        "Proserpina sandy desert (today's band)",
    ),
    (
        "mcc5",
        "MCC1GROU",
        [5.0, 12.0],
        "Proserpina crystal desert (today's band)",
    ),
    (
        "mcc6",
        "MCC1GROU",
        [5.0, 12.0],
        "Proserpina sand desert (today's band)",
    ),
    (
        "mcc4",
        "MCC1GROU",
        [5.0, 12.0],
        "Proserpina city (today's band)",
    ),
    (
        "mcc7",
        "MCC1GROU",
        [5.0, 12.0],
        "Proserpina city (today's band)",
    ),
    (
        "bet1",
        "GRASS00",
        [5.0, 12.0],
        "Galedon V city (today's band)",
    ),
    (
        "bet2",
        "GRASS00",
        [5.0, 12.0],
        "Galedon V city (today's band)",
    ),
    (
        "bet3",
        "GRASS00",
        [5.0, 12.0],
        "Galedon V city (today's band)",
    ),
    (
        "bet4",
        "GRASS00",
        [5.0, 12.0],
        "Galedon V city (today's band)",
    ),
    (
        "bet5",
        "GRASS00",
        [5.0, 12.0],
        "Galedon V city (today's band)",
    ),
    (
        "dou1",
        "GRASS00",
        [5.0, 12.0],
        "Pitkin rocky waste (today's band)",
    ),
];

/// The relief ground's row for `scene` in `base`'s pair, when
/// [`SCENE_RELIEF_BANDS`] has one; names match ignoring ASCII case.
#[must_use]
pub fn scene_band(scene: &str, base: &str) -> Option<[f64; 2]> {
    let scene = scene.to_ascii_lowercase();
    SCENE_RELIEF_BANDS
        .iter()
        .find(|(prefix, pair, _, _)| scene.starts_with(prefix) && pair.eq_ignore_ascii_case(base))
        .map(|(_, _, band, _)| *band)
}

impl Choice {
    /// The pair's own steep band on `surface`, in degrees, when its table
    /// gives one.
    #[must_use]
    pub fn band(&self, surface: Surface) -> Option<[f64; 2]> {
        surface
            .bands()
            .iter()
            .find(|(base, _, _)| *base == self.base)
            .map(|(_, band, _)| *band)
    }
}

/// **The steep band a pair is drawn with on `surface`**, in degrees: the
/// lever's when it names one (`<from>,<to>`), else the pair's own for that
/// surface, else the review band.
#[must_use]
pub fn band_for(choice: &Choice, surface: Surface, lever: Option<&str>) -> [f64; 2] {
    crate::relief_ground::lever_band(lever)
        .or_else(|| choice.band(surface))
        .unwrap_or(crate::relief_ground::STEEP_DEGREES)
}

/// **The band on `surface` in `scene`** (T6): the lever's when it names
/// one; on the relief ground, the scene's row ([`scene_band`]) when it has
/// one; else [`band_for`]'s.
#[must_use]
pub fn band_for_scene(
    choice: &Choice,
    surface: Surface,
    scene: Option<&str>,
    lever: Option<&str>,
) -> [f64; 2] {
    crate::relief_ground::lever_band(lever)
        .or_else(|| {
            scene
                .filter(|_| surface == Surface::Relief)
                .and_then(|scene| scene_band(scene, choice.base))
        })
        .unwrap_or_else(|| band_for(choice, surface, lever))
}

/// [`band_for_scene`] with `surface`'s own lever read from the environment,
/// in the flight's scene
/// (`crate::resident_world::terrain_texturing::scene`).
#[must_use]
pub fn band_in_force(choice: &Choice, surface: Surface) -> [f64; 2] {
    band_for_scene(
        choice,
        surface,
        crate::resident_world::terrain_texturing::scene().as_deref(),
        std::env::var(surface.lever()).ok().as_deref(),
    )
}

pub fn enabled(value: Option<&str>) -> bool {
    !value.is_some_and(|s| {
        matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false"
        )
    })
}

pub fn requested() -> bool {
    enabled(crate::graphics_settings::word(LEVER).as_deref())
}

pub fn choice(recipe: &Recipe) -> Option<Choice> {
    CHOICES
        .iter()
        .find(|(name, _, _, _)| recipe.names.iter().any(|n| n == name))
        .map(|&(_, base, steep, reference)| Choice {
            base,
            steep,
            reference,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_explicit_pair_exists_and_has_distinct_pixels() {
        let recipes = mercs_texgen::cache::recipes_by_key().unwrap();
        let find = |name: &str| {
            recipes
                .values()
                .find(|r| r.names.iter().any(|n| n == name))
                .unwrap()
        };
        let mut names = std::collections::HashSet::new();
        for &(source, base, steep, reference) in CHOICES {
            assert!(names.insert(source), "duplicate source {source}");
            find(source);
            assert_ne!(find(base).key, find(steep).key, "{source}");
            assert!(!reference.is_empty());
        }
        for name in ["SIG1GROU", "SIG1CLIF", "LUT3GRO1", "LUT3GRO3", "GRASS00"] {
            assert!(choice(find(name)).is_some(), "required map surface {name}");
        }
        assert!(
            choice(find("RUBBLE")).is_none(),
            "no universal rock fallback"
        );
    }
    /// Luthien's pairs take their own band, SIG2's the review band, and a
    /// band the lever names overrides both; `map` keeps the table's.
    #[test]
    fn a_pair_s_band_is_its_own_unless_the_lever_names_one() {
        let recipes = mercs_texgen::cache::recipes_by_key().unwrap();
        let find = |name: &str| {
            recipes
                .values()
                .find(|r| r.names.iter().any(|n| n == name))
                .unwrap()
        };
        let sig = choice(find("SIG1GROU")).unwrap();
        let lut = choice(find("LUT3GRO1")).unwrap();
        for surface in [Surface::Relief, Surface::Sheets] {
            assert_eq!(
                band_for(&sig, surface, None),
                crate::relief_ground::STEEP_DEGREES
            );
            assert_eq!(
                band_for(&sig, surface, Some("map")),
                crate::relief_ground::STEEP_DEGREES
            );
            assert_ne!(
                band_for(&lut, surface, None),
                crate::relief_ground::STEEP_DEGREES
            );
            assert_eq!(
                band_for(&lut, surface, Some("map")),
                lut.band(surface).unwrap()
            );
            assert_eq!(band_for(&lut, surface, Some("5,12")), [5.0, 12.0]);
            assert_eq!(band_for(&sig, surface, Some("8,20")), [8.0, 20.0]);
        }
        for (base, band, note) in BANDS {
            find(base);
            assert!(
                CHOICES.iter().any(|(_, b, _, _)| b == base),
                "{base} is no pair's base"
            );
            assert!(
                0.0 <= band[0] && band[0] < band[1] && band[1] <= 90.0,
                "{base}"
            );
            assert!(!note.is_empty());
        }
    }

    /// **Two bands, each its own lever** (T5): by default both are today's
    /// per-pair band, so every frame draws as before; each surface reads only
    /// its own lever, so the relief ground's band moves with the sheets'
    /// held, and the other way about.
    #[test]
    fn the_relief_ground_and_the_sheets_each_take_their_own_band() {
        assert_eq!(RELIEF_BANDS, BANDS);
        assert_eq!(SHEET_BANDS, BANDS);
        assert_eq!(Surface::Relief.lever(), "MERCS_RELIEF_STEEP");
        assert_eq!(Surface::Sheets.lever(), "MERCS_SHEET_STEEP");
        let recipes = mercs_texgen::cache::recipes_by_key().unwrap();
        let find = |name: &str| {
            recipes
                .values()
                .find(|r| r.names.iter().any(|n| n == name))
                .unwrap()
        };
        for name in ["SIG1GROU", "LUT3GRO1", "LUT1GRO1", "MCC1GROU", "TRA1GROU"] {
            let pair = choice(find(name)).unwrap();
            assert_eq!(
                band_for(&pair, Surface::Relief, None),
                band_for(&pair, Surface::Sheets, None),
                "{name}: the two defaults are one band"
            );
        }
        let sig = choice(find("SIG1GROU")).unwrap();
        // The relief ground's lever names 10-20; the sheets keep their own.
        let relief = band_for(&sig, Surface::Relief, Some("10,20"));
        let sheets = band_for(&sig, Surface::Sheets, None);
        assert_eq!(relief, [10.0, 20.0]);
        assert_eq!(sheets, crate::relief_ground::STEEP_DEGREES);
    }

    /// **Q25's per-scene rows** (T6): the two pairs that span two terrain
    /// types have a row per scene, each today's band until the owner's
    /// terrain session picks, so nothing draws differently; a row reaches
    /// only the relief ground, only its own pair, and the lever overrides
    /// it.
    #[test]
    fn a_scene_row_moves_only_the_relief_ground_of_its_own_pair() {
        let recipes = mercs_texgen::cache::recipes_by_key().unwrap();
        let find = |name: &str| {
            recipes
                .values()
                .find(|r| r.names.iter().any(|n| n == name))
                .unwrap()
        };
        for (prefix, base, band, note) in SCENE_RELIEF_BANDS {
            assert!(
                CHOICES.iter().any(|(_, b, _, _)| b == base),
                "{base} is no pair's base"
            );
            assert!(!note.is_empty() && prefix.len() == 4);
            let pair = choice(find(base)).unwrap();
            let scene = format!("{prefix}scn1");
            // Today's band: the pair's own.
            assert_eq!(*band, band_for(&pair, Surface::Relief, None), "{scene}");
            assert_eq!(
                band_for_scene(&pair, Surface::Relief, Some(&scene), None),
                *band
            );
        }
        for base in ["MCC1GROU", "GRASS00"] {
            assert!(SCENE_RELIEF_BANDS.iter().any(|(_, b, _, _)| *b == base));
        }
        assert_eq!(scene_band("MCC4SCN1", "MCC1GROU"), Some([5.0, 12.0]));
        assert_eq!(scene_band("mcc4scn1", "SIG1GROU"), None);
        assert_eq!(scene_band("sig2scn1", "MCC1GROU"), None);
        let mcc = choice(find("MCC1GROU")).unwrap();
        assert_eq!(
            band_for_scene(&mcc, Surface::Relief, Some("mcc1scn1"), Some("10,20")),
            [10.0, 20.0]
        );
        assert_eq!(
            band_for_scene(&mcc, Surface::Sheets, Some("mcc1scn1"), None),
            band_for(&mcc, Surface::Sheets, None)
        );
        assert_eq!(
            band_for_scene(&mcc, Surface::Relief, None, None),
            band_for(&mcc, Surface::Relief, None)
        );
    }

    #[test]
    fn the_comparison_lever_is_explicitly_switchable() {
        assert!(enabled(None));
        for off in ["off", " 0 ", "FALSE"] {
            assert!(!enabled(Some(off)));
        }
    }
}

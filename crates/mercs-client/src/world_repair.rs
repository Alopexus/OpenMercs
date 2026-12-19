//! **The levers over the world's corrections** (wave 4, N02; wave 5, A5;
//! `mercs_app::world_repairs`, `docs/world-assets/sig2-towers-and-vehicles.md`).
//!
//! - `MERCS_WORLD_UNBOUND`: unset binds the road line, the road and the
//!   billboard as the 8-bit build's libraries bind them (wave 5, E5, in both
//!   presets: a correction) and leaves out any other textured face whose
//!   image identifier nothing binds, as both original builds do; `omit`
//!   leaves those three out too, Titanium's picture (the control); `flat`
//!   draws every unbound face in its class colour, as this project did
//!   before N02.
//! - `MERCS_WORLD_EFFECT_CARDS`: over the flight's
//!   `Presentation::effect_cards` (Classic's recovered, Enhanced's omitted),
//!   `recovered` draws the smoke and fire cards as the 8-bit build binds and
//!   animates them, `off` leaves them out
//!   (`mercs_app::restored_images`).
//! - `MERCS_WORLD_REALIGN`: unset, a model the archive authors off its own
//!   vehicle's frame stands where its parts and wreck stand, **drawn and
//!   simulated, in both presets**: a correction of a data bug Titanium
//!   shipped (the owner's Q1 and Q3, 2026-10-12). `off` puts it back where
//!   the archive puts it, drawn and simulated, Titanium's world; it is the
//!   control, and it is a rule (`HullAlignment`), so a flight flown with it
//!   says so in its recording. `on` realigns whatever the rules say.
//!
//! - `MERCS_WORLD_ROAD`: unset, `tra1scn1`'s and `tra2scn1`'s road is built
//!   at the build scale its translation was written for, on the ground, in
//!   both presets (wave 5, A6; the owner's Q12: "it should be on the
//!   ground"); `authored` draws it 242 m up, where both original builds draw
//!   the archive's placement. Drawing only.
//! - `MERCS_WRECK_PARTS` (`campaign::WRECK_PARTS_LEVER`, a rule,
//!   `Rules::wreck_parts`): unset, every part of `V_BAPRTA`'s wreck hangs
//!   inside the truck, in both presets (the owner's Q23, "correct it.");
//!   `authored` hangs the stray part 44 m out where the archive does. A
//!   recording made before `RULE` version 23 keeps the authored part.
//! - `MERCS_TOWER_CROWNS` (`mercs_app::tower_crowns::LEVER`): unset, the city
//!   towers' clear crown bands take their tower's window wall tiled up to
//!   the cap, in both presets (wave 5, W9, the owner's flight note of
//!   2026-10-16; W10, his Q8 of stage 4: "Classic gets the fix too.");
//!   `window`, `wall` (the wall's last row stretched) or `clear` (the
//!   original's band, the control) choose in any preset. Drawing only.
//! - `MERCS_WORLD_SETTLE` (`campaign::WORLD_SETTLE_LEVER`, a rule,
//!   `Rules::structure_footing`): unset, every structure the table names
//!   stands on the ground, in both presets (W10's sig2 plant; W11's census,
//!   the owner's Q20 and Q4 of stage 5; W13's wol trees and gra1's boat, his
//!   Q14 of stage 6); `authored` stands them where the archive places them
//!   (the control); `census` settles the table without the trees and the
//!   boat, as a recording made at `RULE` version 33 or 34 flew; `sig2`
//!   settles sig2's plant alone, as one made before 33 flew.
//! - `MERCS_BUZ1_MESA` (`campaign::BUZ1_MESA_LEVER`, a rule,
//!   `Rules::buz1_mesa`): unset, `buz1scn1`'s mesa stands 100 m tall with
//!   the play lowered with its top, in both presets (wave 5, W12; the
//!   owner's Q4 of stage 5, his departure), its walls closed, its pits one
//!   surface and its runway 3 cm over the top (W14; his Q9 of stage 7);
//!   `w12` leaves it as W12 built it, as a recording made at `RULE` version
//!   34 to 43 flew (W14's control); `authored` stands it 1,859 m tall, as
//!   both original builds draw it (the control), as a recording made before
//!   `RULE` version 34 flew.
//! - `MERCS_BUZ1_OVERLAPS` ([`BUZ1_OVERLAPS_LEVER`]): unset, the mesa's top
//!   draws one surface where two of its sheets coincide, in both presets (a
//!   correction: the original's tie does not shimmer); `authored` draws
//!   both, as authored (the control). Drawing only.
//! - `MERCS_WORLD_COINCIDENT`: unset, a model a
//!   resource lays over another copy of itself in one plane draws one
//!   surface where the two coincide, in both presets (a correction: the
//!   original's tie does not shimmer; `med1scn1`'s streets,
//!   `mercs_app::coincident_faces`); `authored` draws both, as authored (the
//!   control). Drawing only.
//!
//! **A recording made before `RULE` version 16** replays with the hull's
//! volumes where the archive puts them (`decode_ruleset`), and draws it as
//! wave 4 did: realigned unless the flight's presentation is the Classic
//! preset.

use mercs_app::world::MissionWorld;
use mercs_app::world_repairs::{AssembleOptions, Footings};
use mercs_campaign::ruleset::EffectCards;

// The options a world is assembled with, and their levers, moved into the
// session (ADR 0111), which reads them through its lever source.
pub use mercs_session::world_repair::{
    BUZ1_OVERLAPS_LEVER, REALIGN_LEVER, ROAD_LEVER, UNBOUND_LEVER, lever_alignment, options,
};
#[cfg(test)]
use mercs_session::world_repair::{
    footings, lever_overlaps, lever_road, options_from, tower_crowns,
};
#[cfg(test)]
use {
    mercs_app::buz1_mesa::{Mesa, Overlaps},
    mercs_app::tower_crowns::Crowns,
    mercs_campaign::ruleset::{HullAlignment, Preset, StructureFooting, WreckParts},
};

/// The lever over the smoke and fire cards (`Presentation::effect_cards`).
pub const EFFECT_CARDS_LEVER: &str = "MERCS_WORLD_EFFECT_CARDS";

/// **The channels a frame draws at their full colour** (wave 5, stage 2, K6;
/// the stage's `full_colour`): under Classic's look, the restored fire cards
/// and the billboard (`mercs_app::restored_images::glows`), which the 8-bit
/// build paints in palette entries its light tables hold at every level, so
/// they glow in the dark as its display showed them. Under Enhanced the
/// billboard alone (wave 5, E7, the owner's Q3 of stage 9: sol1's "Death or
/// Glory" glowing as the lasers do, `crate::arena_glow::billboard_glows`;
/// on the face, so whatever draws its frames keeps it). None otherwise: the
/// smoke stays lit, and Enhanced lights every other face (its own plumes are
/// the effects stream's).
#[must_use]
pub fn full_colour(world: &MissionWorld) -> Vec<u16> {
    let classic = crate::hardware::image_look::classic_images();
    if classic {
        world.restored.glowing()
    } else if crate::arena_glow::billboard_glows(classic) {
        world
            .restored
            .glowing()
            .into_iter()
            .filter(|id| *id == mercs_app::restored_images::BILLBOARD_ID)
            .collect()
    } else {
        Vec::new()
    }
}

/// What a `MERCS_WORLD_EFFECT_CARDS` word says, `None` for an empty or
/// unknown one.
#[must_use]
pub fn lever_effect_cards(word: &str) -> Option<EffectCards> {
    match word.trim().to_ascii_lowercase().as_str() {
        "recovered" | "on" | "1" | "classic" | "original" => Some(EffectCards::Recovered),
        "off" | "0" | "omitted" | "enhanced" => Some(EffectCards::Omitted),
        _ => None,
    }
}

/// The load log's lines for what the corrections did.
#[must_use]
pub fn report(world: &MissionWorld, options: AssembleOptions) -> Vec<String> {
    let mut lines = vec![world.restored.report()];
    lines.extend(world.crowns.describe());
    if !options.scenery_images {
        lines.push(format!(
            "world repairs: the road line, the road and the billboard left unbound as Titanium's archive leaves them ({UNBOUND_LEVER}=omit or flat)"
        ));
    }
    if !options.effect_cards {
        lines.push(format!(
            "world repairs: the smoke and fire cards left out ({EFFECT_CARDS_LEVER}=recovered draws them as the 8-bit build does)"
        ));
    }
    if options.omit_unbound_images {
        let mut what: Vec<String> = world
            .omitted_images
            .iter()
            .map(|o| format!("{}#{} channel {:#05x}", o.resource, o.key, o.channel))
            .collect();
        what.dedup();
        lines.push(format!(
            "world repairs: {} textured faces left out, their image identifier never bound, as the original submits none ({}); {UNBOUND_LEVER}=flat draws them in their class colour",
            world.omitted_images.len(),
            if what.is_empty() { "none".to_owned() } else { what.join(", ") }
        ));
    } else {
        lines.push(format!(
            "world repairs: unbound textured faces drawn flat in their class colour ({UNBOUND_LEVER}=flat)"
        ));
    }
    if options.realign {
        let what: Vec<String> = world
            .realigned
            .iter()
            .map(|r| {
                format!(
                    "{} at {}#{} by ({:.0}, {:.0}, {:.0})",
                    r.poly, r.resource, r.key, r.shift[0], r.shift[1], r.shift[2]
                )
            })
            .collect();
        lines.push(format!(
            "world repairs: {} models drawn at their vehicle's frame, {} ({}); {REALIGN_LEVER}=off puts them where the archive puts them",
            world.realigned.len(),
            if options.realign_volumes {
                "collision, support and target volume with them"
            } else {
                "collision as authored (a recording before the correction)"
            },
            if what.is_empty() { "none".to_owned() } else { what.join(", ") }
        ));
    } else {
        lines.push(format!(
            "world repairs: models drawn and simulated where the archive puts them ({REALIGN_LEVER}=off)"
        ));
    }
    let what: Vec<String> = world
        .repaired
        .iter()
        .map(|r| format!("{} at {}#{}: {}", r.poly, r.resource, r.key, r.what))
        .collect();
    lines.push(format!(
        "world repairs: the road {}, the wreck parts {} ({}); {ROAD_LEVER}=authored and {}=authored put them where the archive does",
        if options.ground_road {
            "on the ground"
        } else {
            "as authored"
        },
        if options.gather_wreck_parts {
            "gathered"
        } else {
            "as authored"
        },
        if what.is_empty() {
            "none here".to_owned()
        } else {
            what.join(", ")
        },
        crate::campaign::WRECK_PARTS_LEVER
    ));
    lines.push(if options.settle_structures != Footings::Authored {
        let what: Vec<String> = world
            .settled
            .iter()
            .map(|s| format!("{} at {}#{} by {:.0}", s.poly, s.resource, s.key, s.shift[1]))
            .collect();
        format!(
            "world repairs: {} placements settled on the ground ({}; {}); {}=authored stands them where the archive does",
            world.settled.len(),
            match options.settle_structures {
                Footings::Sig2 => "sig2's plant alone, as a recording before RULE version 33",
                Footings::Census => {
                    "the table without the wol trees and gra1's boat, as a recording before RULE version 35"
                }
                _ => "every structure of the table",
            },
            if what.is_empty() {
                "none here".to_owned()
            } else {
                what.join(", ")
            },
            crate::campaign::WORLD_SETTLE_LEVER
        )
    } else {
        format!(
            "world repairs: structures stand where the archive places them ({}=authored, or a recording before RULE version 31)",
            crate::campaign::WORLD_SETTLE_LEVER
        )
    });
    let mesa = &world.buz1_mesa;
    if mesa.lowered || mesa.clipped > 0 {
        lines.push(format!(
            "world repairs: buz1's mesa {}; its top {} ({}=authored, {BUZ1_OVERLAPS_LEVER}=authored put them as the archive does)",
            if mesa.lowered {
                format!(
                    "100 m tall, its top lowered by {} with {} placements, {} wall and {} top vertices, paths {}, the markers, the actors and the class 2 craft",
                    mercs_app::buz1_mesa::DROP,
                    mesa.moved.len(),
                    mesa.walls,
                    mesa.top,
                    if mesa.paths.is_empty() {
                        "none".to_owned()
                    } else {
                        mesa.paths.join(", ")
                    }
                )
            } else {
                "as authored, 1,859 m tall".to_owned()
            },
            if mesa.clipped > 0 {
                format!(
                    "one surface where two sheets coincide ({} faces cut into {} pieces, {:.0} m2 not drawn twice)",
                    mesa.clipped, mesa.pieces, mesa.hidden_m2
                )
            } else {
                "drawn as authored".to_owned()
            },
            crate::campaign::BUZ1_MESA_LEVER
        ));
        lines.push(if mesa.mended {
            format!(
                "world repairs: buz1's mesa mended (W14): its walls' seams merged within {} units and {} notch corners brought down to the pits' floors; its pits one surface ({} faces and {} collision triangles cut into {} pieces, {:.0} m2 of flat top no longer over a pit); its runway {} cm over the top ({}=w12 for W12's mesa, or a recording before RULE version 44)",
                mercs_app::buz1_mesa::MENDED_SEAM,
                mesa.notches,
                mesa.pit_faces,
                mesa.pit_triangles,
                mesa.pit_pieces,
                mesa.pit_m2,
                mercs_app::buz1_mesa::RUNWAY_OVER,
                crate::campaign::BUZ1_MESA_LEVER
            )
        } else {
            format!(
                "world repairs: buz1's mesa not mended (its western wall split, its pits under flat planes, its runway 92 cm up: {}=w12 or authored, or a recording before RULE version 44)",
                crate::campaign::BUZ1_MESA_LEVER
            )
        });
    }
    lines.extend(world.coincident.report());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset levers: the original's rule for unbound faces, and the
    /// realignment, drawn and simulated, in every preset.
    #[test]
    fn the_defaults_realign_in_every_preset() {
        for preset in [Preset::Classic, Preset::Enhanced, Preset::Custom] {
            let options = options_from(None, None, HullAlignment::Realigned, preset);
            assert!(options.omit_unbound_images);
            assert!(options.realign && options.realign_volumes, "{preset:?}");
        }
    }

    /// **The crown bands** (W9; W10, the owner's Q8 of stage 4): the window
    /// wall in every preset, and the lever's word over it; `clear` is the
    /// original's band, the control.
    #[test]
    fn the_crowns_take_the_window_wall_in_every_preset() {
        assert_eq!(tower_crowns(None), Crowns::Window);
        assert_eq!(tower_crowns(Some("clear")), Crowns::Clear);
        assert_eq!(tower_crowns(Some("original")), Crowns::Clear);
        assert_eq!(tower_crowns(Some("wall")), Crowns::Wall);
        assert_eq!(tower_crowns(Some("nonsense")), Crowns::Window);
        let mut env = crate::test_switches::Environment::hold();
        env.remove(mercs_app::tower_crowns::LEVER);
        for ruleset in [
            mercs_campaign::ruleset::Ruleset::CLASSIC,
            mercs_campaign::ruleset::Ruleset::ENHANCED,
        ] {
            let rules = crate::campaign::flight_rules_over(
                ruleset,
                &crate::campaign::overrides_from(|_| None),
            );
            assert_eq!(options(&rules).tower_crowns, Crowns::Window);
        }
    }

    /// **The structures follow the flight's rule** (W10, W11, W13): every
    /// entry of the table in both presets, none under the lever's
    /// `authored`, the census's under `census` (a recording before `RULE`
    /// version 35), sig2's plant alone under `sig2` (one before 33), which
    /// the overrides carry into the rules (`campaign::overrides_from`).
    #[test]
    fn the_structures_settle_by_the_rule() {
        use mercs_campaign::ruleset::Ruleset;
        for ruleset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            for (word, settled) in [
                ("", Footings::Doubtful),
                ("authored", Footings::Authored),
                ("settled", Footings::Doubtful),
                ("census", Footings::Census),
                ("sig2", Footings::Sig2),
            ] {
                let rules = crate::campaign::flight_rules_over(
                    ruleset,
                    &crate::campaign::overrides_from(|name| {
                        (name == crate::campaign::WORLD_SETTLE_LEVER && !word.is_empty())
                            .then(|| word.to_owned())
                    }),
                );
                assert_eq!(options(&rules).settle_structures, settled, "{word:?}");
            }
        }
        assert_eq!(footings(StructureFooting::Settled), Footings::Sig2);
        assert_eq!(footings(StructureFooting::SettledAll), Footings::Census);
    }

    /// **`buz1scn1`'s mesa follows the flight's rule** (W12), lowered in both
    /// presets and tall under the lever's `authored`; its top's overlaps
    /// draw one surface unless their own lever says `authored`.
    #[test]
    fn buz1_s_mesa_follows_the_rule_and_its_overlaps_their_lever() {
        use mercs_campaign::ruleset::Ruleset;
        for ruleset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
            for (word, mesa) in [
                ("", Mesa::Mended),
                ("authored", Mesa::Authored),
                ("w12", Mesa::Lowered),
            ] {
                let rules = crate::campaign::flight_rules_over(
                    ruleset,
                    &crate::campaign::overrides_from(|name| {
                        (name == crate::campaign::BUZ1_MESA_LEVER && !word.is_empty())
                            .then(|| word.to_owned())
                    }),
                );
                assert_eq!(options(&rules).buz1_mesa, mesa, "{word:?}");
            }
        }
        assert_eq!(lever_overlaps(None), Overlaps::OneSurface);
        assert_eq!(lever_overlaps(Some("one")), Overlaps::OneSurface);
        for word in ["authored", " Both ", "off", "0"] {
            assert_eq!(lever_overlaps(Some(word)), Overlaps::Authored, "{word:?}");
        }
    }

    /// **A recording before the correction** keeps its volumes authored and
    /// is drawn as wave 4 drew it: realigned unless Classic.
    #[test]
    fn a_recording_before_the_correction_draws_as_wave_4_did() {
        let classic = options_from(None, None, HullAlignment::Authored, Preset::Classic);
        assert!(!classic.realign && !classic.realign_volumes);
        for preset in [Preset::Enhanced, Preset::Custom] {
            let options = options_from(None, None, HullAlignment::Authored, preset);
            assert!(options.realign && !options.realign_volumes, "{preset:?}");
        }
    }

    /// Each lever overrides both ways; `off` is the authored world, which the
    /// overrides carry into the rules as well (`campaign::overrides_from`).
    #[test]
    fn the_levers_override() {
        assert!(
            !options_from(
                Some("flat"),
                None,
                HullAlignment::Realigned,
                Preset::Enhanced
            )
            .omit_unbound_images
        );
        let off = options_from(None, Some("off"), HullAlignment::Authored, Preset::Enhanced);
        assert_eq!(
            AssembleOptions {
                scenery_images: false,
                // Their own levers' and rules' (`options`).
                ground_road: false,
                gather_wreck_parts: false,
                settle_structures: Footings::Authored,
                buz1_mesa: Mesa::Authored,
                buz1_overlaps: Overlaps::Authored,
                coincident: mercs_app::coincident_faces::Coincident::Authored,
                ..off
            },
            AssembleOptions::AUTHORED
        );
        assert!(
            off.scenery_images,
            "the realignment's lever leaves the road line"
        );
        assert!(options_from(None, Some("on"), HullAlignment::Authored, Preset::Classic).realign);
        assert!(
            options_from(
                Some("garbage"),
                None,
                HullAlignment::Realigned,
                Preset::Classic
            )
            .omit_unbound_images
        );
        assert_eq!(
            lever_alignment(Some(" OFF ")),
            Some(HullAlignment::Authored)
        );
        assert_eq!(lever_alignment(Some("on")), Some(HullAlignment::Realigned));
        assert_eq!(lever_alignment(Some("sideways")), None);
        assert_eq!(lever_alignment(None), None);
        let rules = crate::campaign::flight_rules_over(
            mercs_campaign::ruleset::Ruleset::CLASSIC,
            &crate::campaign::overrides_from(|name| {
                (name == REALIGN_LEVER).then(|| "off".to_owned())
            }),
        );
        assert_eq!(rules.hull_alignment, HullAlignment::Authored);
    }

    /// **The road line and the billboard** are restored in every preset;
    /// `omit` and `flat` leave them unbound, the first omitted as Titanium
    /// draws them, the second flat as before N02.
    #[test]
    fn the_scenery_is_restored_unless_a_lever_says_otherwise() {
        for preset in [Preset::Classic, Preset::Enhanced, Preset::Custom] {
            let options = options_from(None, None, HullAlignment::Realigned, preset);
            assert!(options.scenery_images && options.omit_unbound_images);
            let omit = options_from(Some("omit"), None, HullAlignment::Realigned, preset);
            assert!(!omit.scenery_images && omit.omit_unbound_images);
            let flat = options_from(Some("flat"), None, HullAlignment::Realigned, preset);
            assert!(!flat.scenery_images && !flat.omit_unbound_images);
        }
    }

    /// **The road lies on the ground unless its lever says authored**; the
    /// wreck parts follow the flight's rule, which its own lever sets.
    #[test]
    fn the_road_and_the_wreck_parts_have_their_levers() {
        assert!(lever_road(None));
        assert!(lever_road(Some("ground")));
        assert!(lever_road(Some("nonsense")));
        for word in ["authored", " Authored ", "off", "classic", "titanium", "0"] {
            assert!(!lever_road(Some(word)), "{word:?}");
        }
        use mercs_campaign::ruleset::Ruleset;
        for (word, gathered) in [("", true), ("authored", false), ("gathered", true)] {
            let rules = crate::campaign::flight_rules_over(
                Ruleset::CLASSIC,
                &crate::campaign::overrides_from(|name| {
                    (name == crate::campaign::WRECK_PARTS_LEVER && !word.is_empty())
                        .then(|| word.to_owned())
                }),
            );
            assert_eq!(
                rules.wreck_parts == WreckParts::Gathered,
                gathered,
                "{word:?}"
            );
        }
    }

    /// **The cards follow the presentation**, Classic's recovered and
    /// Enhanced's omitted, and the lever overrides either way.
    #[test]
    fn the_effect_cards_are_the_presentation_s_and_the_lever_overrides_it() {
        use mercs_campaign::ruleset::Ruleset;
        let cards = |ruleset: Ruleset, word: &str| {
            crate::campaign::flight_rules_over(
                ruleset,
                &crate::campaign::overrides_from(|name| {
                    (name == EFFECT_CARDS_LEVER).then(|| word.to_owned())
                }),
            )
            .presentation
            .effect_cards
        };
        assert_eq!(cards(Ruleset::CLASSIC, ""), EffectCards::Recovered);
        assert_eq!(cards(Ruleset::ENHANCED, ""), EffectCards::Omitted);
        assert_eq!(
            cards(Ruleset::ENHANCED, "recovered"),
            EffectCards::Recovered
        );
        assert_eq!(cards(Ruleset::ENHANCED, "classic"), EffectCards::Recovered);
        assert_eq!(cards(Ruleset::CLASSIC, "off"), EffectCards::Omitted);
        assert_eq!(cards(Ruleset::CLASSIC, "sideways"), EffectCards::Recovered);
        assert_eq!(
            lever_effect_cards(" Recovered "),
            Some(EffectCards::Recovered)
        );
        assert_eq!(lever_effect_cards("enhanced"), Some(EffectCards::Omitted));
        assert_eq!(lever_effect_cards(""), None);
    }
}

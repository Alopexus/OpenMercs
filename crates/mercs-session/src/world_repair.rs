//! **The options a mission's world is assembled with** (N02, A5; ADR
//! 0111): the flight's rules and the levers, read through the session's
//! lever source ([`crate::levers::var`]), so a net game's world takes its
//! rules alone. The client keeps the load log's report of what they did.

use mercs_app::buz1_mesa::{Mesa, Overlaps};
use mercs_app::coincident_faces::Coincident;
use mercs_app::tower_crowns::Crowns;
use mercs_app::world_repairs::{AssembleOptions, Footings};
use mercs_campaign::ruleset::{EffectCards, HullAlignment, Preset, StructureFooting, WreckParts};

use crate::rules::FlightRules;

/// The lever that restores the flat drawing of an unbound textured face.
pub const UNBOUND_LEVER: &str = "MERCS_WORLD_UNBOUND";

/// The lever over the realignment.
pub const REALIGN_LEVER: &str = "MERCS_WORLD_REALIGN";

/// The lever over the road's scale.
pub const ROAD_LEVER: &str = "MERCS_WORLD_ROAD";

/// The lever over what `buz1scn1`'s top draws where two sheets coincide.
pub const BUZ1_OVERLAPS_LEVER: &str = "MERCS_BUZ1_OVERLAPS";

/// The lever over what a model laid over another copy of itself draws
/// where the two coincide (`mercs_app::coincident_faces`).
pub const COINCIDENT_LEVER: &str = "MERCS_WORLD_COINCIDENT";

/// What `MERCS_WORLD_COINCIDENT` draws: both faces for `authored` (or
/// `both`, `off`, `0`), one surface otherwise.
#[must_use]
pub fn lever_coincident(value: Option<&str>) -> Coincident {
    if value.is_some_and(|v| {
        ["authored", "both", "off", "0"]
            .iter()
            .any(|w| v.trim().eq_ignore_ascii_case(w))
    }) {
        Coincident::Authored
    } else {
        Coincident::OneSurface
    }
}

/// What `MERCS_BUZ1_OVERLAPS` draws: both faces for `authored` (or `both`,
/// `off`, `0`), one surface otherwise.
#[must_use]
pub fn lever_overlaps(value: Option<&str>) -> Overlaps {
    if value.is_some_and(|v| {
        ["authored", "both", "off", "0"]
            .iter()
            .any(|w| v.trim().eq_ignore_ascii_case(w))
    }) {
        Overlaps::Authored
    } else {
        Overlaps::OneSurface
    }
}

/// Whether `MERCS_WORLD_ROAD` lays the road on the ground: anything but
/// `authored` (or `off`, `classic`, `titanium`, `0`) does.
#[must_use]
pub fn lever_road(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        ["authored", "off", "classic", "titanium", "0"]
            .iter()
            .any(|w| v.trim().eq_ignore_ascii_case(w))
    })
}

/// The rule `MERCS_WORLD_REALIGN` sets, or `None` when it is unset or says
/// nothing this reads.
#[must_use]
pub fn lever_alignment(value: Option<&str>) -> Option<HullAlignment> {
    let word = value?.trim().to_ascii_lowercase();
    match word.as_str() {
        "on" | "1" => Some(HullAlignment::Realigned),
        "off" | "0" | "classic" => Some(HullAlignment::Authored),
        _ => None,
    }
}

/// **What the towers' crown bands draw** for a `MERCS_TOWER_CROWNS` word:
/// the word's choice, else the window wall, **in every preset** (wave 5,
/// W10: the owner's Q8 of stage 4, "yes, this was a mistake on the part of
/// the developers. Classic gets the fix too."). `clear` is the original's
/// band, the control.
#[must_use]
pub fn tower_crowns(word: Option<&str>) -> Crowns {
    word.and_then(Crowns::from_word).unwrap_or(Crowns::Window)
}

/// **Which of the footings' tables a flight's rule takes in** (W10, W11,
/// W13): `Settled`, what a recording at `RULE` version 31 or 32 flew, is
/// sig2's plant alone; `SettledAll`, what one at 33 or 34 flew, the census's
/// table; `SettledDoubtful`, both columns' since 35, every entry, the wol
/// trees and gra1's boat with it.
#[must_use]
pub fn footings(rule: StructureFooting) -> Footings {
    match rule {
        StructureFooting::Authored => Footings::Authored,
        StructureFooting::Settled => Footings::Sig2,
        StructureFooting::SettledAll => Footings::Census,
        StructureFooting::SettledDoubtful => Footings::Doubtful,
    }
}

/// The options a mission's world is assembled with, from the flight's rules
/// and the levers.
#[must_use]
pub fn options(rules: &FlightRules) -> AssembleOptions {
    AssembleOptions {
        // The lever is laid over the presentation already
        // (`campaign::overrides_from`).
        effect_cards: rules.presentation.effect_cards == EffectCards::Recovered,
        ground_road: lever_road(crate::levers::var(ROAD_LEVER).as_deref()),
        // The lever is laid over the rules already (`campaign::overrides_from`).
        gather_wreck_parts: rules.wreck_parts == WreckParts::Gathered,
        // Likewise (`campaign::WORLD_SETTLE_LEVER`).
        settle_structures: footings(rules.structure_footing),
        // Likewise (`campaign::BUZ1_MESA_LEVER`).
        buz1_mesa: rules.buz1_mesa,
        buz1_overlaps: lever_overlaps(crate::levers::var(BUZ1_OVERLAPS_LEVER).as_deref()),
        coincident: lever_coincident(crate::levers::var(COINCIDENT_LEVER).as_deref()),
        // How a standing turned box is measured (`RULE` 102, ADR 0203): its
        // own frame's in both columns, the world box for a recording before
        // 102; the lever is laid over the rules already
        // (`campaign::TURNED_BOXES_LEVER`), and a net game's are the match's.
        turned_boxes: rules.turned_boxes,
        // Whether the terrain sheets a scene holds over its floor are set
        // down (`RULE` 108, `mercs_app::sheet_floats`): in both columns, the
        // archive's placing for a recording before 108; the lever is laid
        // over the rules already (`campaign::SHEET_FLOATS_LEVER`), and a net
        // game's are the match's.
        sheet_floats: rules.sheet_floats,
        // How a standing slender box is measured (`RULE` 113, ADR 0234):
        // its drawn triangles in both columns, the world box for a
        // recording before 113; the lever is laid over the rules already
        // (`campaign::SLENDER_BOXES_LEVER`), and a net game's are the
        // match's.
        slender_boxes: rules.slender_boxes,
        // How a standing boxed piece whose drawn shells are sealed is
        // measured (`RULE` 120, ADR 0242): its drawn triangles in both
        // columns, the world box for a recording before 120; the lever is
        // laid over the rules already (`campaign::SEALED_BOXES_LEVER`), and a
        // net game's are the match's.
        sealed_boxes: rules.sealed_boxes,
        // How wide a floor a sealed piece's box must hold to collide as it
        // is drawn (`RULE` 122, ADR 0244): the lowered one in both columns,
        // `RULE` 120's for a recording before 122; the lever is laid over the
        // rules already (`campaign::SEALED_BOXES_LEVER`), and a net game's
        // are the match's.
        sealed_floor: rules.sealed_floor,
        // How a standing boxed piece with an opening in the air is measured
        // (`RULE` 123, ADR 0245): its drawn triangles in both columns, the
        // world box for a recording before 123; the lever is laid over the
        // rules already (`campaign::OPEN_BOXES_LEVER`), and a net game's are
        // the match's.
        open_boxes: rules.open_boxes,
        // How wide a floor a piece with an opening must hold to collide as
        // it is drawn (`RULE` 131, ADR 0257): the lowered one in both
        // columns, `RULE` 123's for a recording before 131; the lever is laid
        // over the rules already (`campaign::OPEN_BOXES_LEVER`), and a net
        // game's are the match's.
        open_floor: rules.open_floor,
        tower_crowns: tower_crowns(crate::levers::var(mercs_app::tower_crowns::LEVER).as_deref()),
        ..options_from(
            crate::levers::var(UNBOUND_LEVER).as_deref(),
            crate::levers::var(REALIGN_LEVER).as_deref(),
            rules.hull_alignment,
            // The look's preset: the mission music never moves the world.
            rules.presentation.look_preset(),
        )
    }
}

pub fn options_from(
    unbound: Option<&str>,
    realign: Option<&str>,
    alignment: HullAlignment,
    preset: Preset,
) -> AssembleOptions {
    let is = |words: &[&str]| {
        unbound.is_some_and(|v| words.iter().any(|w| v.trim().eq_ignore_ascii_case(w)))
    };
    let flat = is(&["flat", "off", "0"]);
    let omit = is(&["omit", "omitted", "titanium"]);
    let volumes = alignment == HullAlignment::Realigned;
    AssembleOptions {
        omit_unbound_images: !flat,
        scenery_images: !flat && !omit,
        effect_cards: false,
        // The drawing: the lever's word, else with the volumes, else (a
        // recording before the correction) wave 4's rule by presentation.
        realign: match lever_alignment(realign) {
            Some(lever) => lever == HullAlignment::Realigned,
            None => volumes || preset != Preset::Classic,
        },
        realign_volumes: volumes,
        // Set by [`options`] from its own lever and the rules.
        ground_road: true,
        gather_wreck_parts: true,
        tower_crowns: Crowns::Clear,
        settle_structures: Footings::Doubtful,
        buz1_mesa: Mesa::Mended,
        buz1_overlaps: Overlaps::OneSurface,
        coincident: Coincident::OneSurface,
        // Set by [`options`] from the rules (`RULE` 102, ADR 0203); both
        // builds' world box without them.
        turned_boxes: mercs_app::turned_boxes::TurnedBoxes::World,
        // Set by [`options`] from the rules (`RULE` 108, `sheet_floats`);
        // the archive's placing without them.
        sheet_floats: mercs_app::sheet_floats::SheetFloats::Authored,
        // Set by [`options`] from the rules (`RULE` 113, `slender_boxes`);
        // both builds' world box without them.
        slender_boxes: mercs_app::slender_boxes::SlenderBoxes::Boxed,
        // Set by [`options`] from the rules (`RULE` 120, `sealed_boxes`);
        // both builds' world box without them.
        sealed_boxes: mercs_app::sealed_boxes::SealedBoxes::Boxed,
        // Set by [`options`] from the rules (`RULE` 122, `sealed_floor`);
        // `RULE` 120's without them.
        sealed_floor: mercs_app::sealed_boxes::SealedFloor::Wide,
        // Set by [`options`] from the rules (`RULE` 123, `open_boxes`);
        // both builds' world box without them.
        open_boxes: mercs_app::open_boxes::OpenBoxes::Boxed,
        // Set by [`options`] from the rules (`RULE` 131, `open_floor`);
        // `RULE` 123's without them.
        open_floor: mercs_app::open_boxes::OpenFloor::Wide,
    }
}

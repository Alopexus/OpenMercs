//! **Which recipe a flight's ground relief is built by** (N09, ADR 0048
//! section 10): how a strength past the slope cap is shaped
//! ([`mercs_app::relief_install::Recipe`]).
//!
//! A live flight takes the current recipe, 11 (the owner, 2026-11-25: the
//! rivers mended, recipe 10's ground with each river's course eased to an
//! 80 m radius and held off the clearings over 25 m), unless [`LEVER`] asks
//! for another: `12` for a driving route's flat corridor laid where the
//! vehicles drive (recipe 11's ground with each driving path task's corridor
//! at the points the simulation drives, where recipe 11 lays its mirror; a
//! lever for the owner to compare, never the current recipe), `10` for the
//! rivers before (recipe 9's ground with a river's
//! bed opened at the places committed for its scene), `9` for the
//! ground before the broads (the owner on checklist 21: recipe 7's ground
//! with the space stations and the MercNet arenas held flat, the Solaris
//! arenas raised), `8`
//! for item 6's first (the Solaris arenas held flat as well), `7` for item
//! 11's (recipe 6's ground with a scene's river
//! cut in, nothing held flat), `6` for R9's (recipe 5's ground with cliffs
//! cut through the play area), `5` for R8's (recipe 4's ground with ridges,
//! troughs and hills in the
//! play area too), `4` for T5's (N16's plains, rolling ground and hills by
//! region, the masks' rise at one width, the play area held flat), `3` for
//! N16's regions with the rise widening, `2` for N09's broad forms
//! everywhere, `1` for the first (a comparison lever, read from the
//! environment only: past the cap, strength 20 and 30 then draw the same
//! ground, as the reviewed build did). A replay takes the recipe its
//! recording names ([`crate::flight_record::Header::relief_recipe`]), pinned
//! for the build of its mission, so a flight recorded under recipe 1 keeps
//! its ground; one that names a recipe this build does not know is refused,
//! not replayed over other ground.
//!
//! **Recipe 5's shapes are levers too** (the owner's T9 (b), "chosen
//! live"): [`FEATURES_LEVER`], `size,sharpness,density`, which a recording
//! carries ([`crate::flight_record::Header::relief_features`]) and its replay
//! pins, as it does the recipe. **So are recipe 6's cliffs** (R9):
//! [`CLIFFS_LEVER`], `height,frequency,steepness`, carried in the same
//! levers and recorded after the shapes.

use std::cell::Cell;

use mercs_app::relief_install::{Cliffs, Features, Recipe};

/// `MERCS_RELIEF_RECIPE=1|2|3|4|5|6|7|8|9|10|11|12`: the recipe a live flight builds its
/// ground by; unset, the current one.
pub const LEVER: &str = "MERCS_RELIEF_RECIPE";

/// `MERCS_RELIEF_FEATURES=<size>,<sharpness>,<density>`: recipe 5's shapes
/// for a live flight (any part left empty keeps its default; `1,0.5,0.6`
/// unset). Size scales the features' height and breadth together (0.25 to
/// 4), sharpness the ridges' crests (0 to 1), density how much ground
/// carries them (0 to 1).
pub const FEATURES_LEVER: &str = "MERCS_RELIEF_FEATURES";

/// `MERCS_RELIEF_CLIFFS=<height>,<frequency>,<steepness>`: recipe 6's cliffs
/// for a live flight (any part left empty keeps its default; `1,0.5,0.5`
/// unset). Height scales the cliffs (0 none, 1 three quarters of the
/// features' height from the strength, 15 m at 20 on a 4 m class, to 2),
/// frequency how much of the risers' lines stand as cliffs (0 to 1),
/// steepness how narrow a riser is (0 12 m, 1 4 m).
pub const CLIFFS_LEVER: &str = "MERCS_RELIEF_CLIFFS";

thread_local! {
    static PINNED: Cell<Option<Recipe>> = const { Cell::new(None) };
    static PINNED_FEATURES: Cell<Option<Features>> = const { Cell::new(None) };
}

/// Pin recipe 5's levers for the mission about to be built (a replay's), or
/// clear the pin.
pub fn pin_features(features: Option<Features>) {
    PINNED_FEATURES.with(|pinned| pinned.set(features));
}

/// **Recipe 5's levers in force**, with recipe 6's cliffs: a replay's pin,
/// else the levers', else the defaults. A lever that does not read keeps
/// the defaults and says so.
#[must_use]
pub fn features_in_force() -> Features {
    PINNED_FEATURES.with(Cell::get).unwrap_or_else(|| {
        let features = features_from_lever(crate::levers::var(FEATURES_LEVER).as_deref());
        match crate::levers::var(CLIFFS_LEVER) {
            None => features,
            Some(text) => Features {
                cliffs: cliffs_from_lever(Some(&text)),
                ..features
            },
        }
    })
}

/// The cliffs' lever's text: `height,frequency,steepness`, the defaults for
/// anything that does not read.
#[must_use]
pub fn cliffs_from_lever(value: Option<&str>) -> Cliffs {
    match value {
        None => Cliffs::DEFAULT,
        Some(text) => Cliffs::parse(text).unwrap_or_else(|| {
            eprintln!("{CLIFFS_LEVER}={text}: not height,frequency,steepness; the defaults");
            Cliffs::DEFAULT
        }),
    }
}

/// The levers' text: `size,sharpness,density`, the defaults for anything
/// that does not read.
#[must_use]
pub fn features_from_lever(value: Option<&str>) -> Features {
    match value {
        None => Features::DEFAULT,
        Some(text) => Features::parse(text).unwrap_or_else(|| {
            eprintln!("{FEATURES_LEVER}={text}: not size,sharpness,density; the defaults");
            Features::DEFAULT
        }),
    }
}

/// **The levers a recording's ground was built with**: the ones it names,
/// or the defaults for a recording that names none (one made before R8, or
/// under a recipe that reads none).
///
/// # Errors
///
/// Text that does not read as levers, with the reason a replay prints.
pub fn features_of_recording(text: Option<&str>) -> Result<Features, String> {
    match text {
        None => Ok(Features::DEFAULT),
        Some(text) => Features::parse(text).ok_or_else(|| {
            format!("the recording's relief features \"{text}\" do not read; it is not replayed over other ground")
        }),
    }
}

/// Pin the recipe for the mission about to be built (a replay's), or clear
/// the pin.
pub fn pin(recipe: Option<Recipe>) {
    PINNED.with(|pinned| pinned.set(recipe));
}

/// **The recipe in force**: a replay's pin, else the lever's, else the
/// current one.
#[must_use]
pub fn in_force() -> Recipe {
    PINNED
        .with(Cell::get)
        .unwrap_or_else(|| from_lever(crate::levers::var(LEVER).as_deref()))
}

/// The lever's recipe: `1` to `12`, the current one for anything else.
#[must_use]
pub fn from_lever(value: Option<&str>) -> Recipe {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .and_then(Recipe::from_version)
        .unwrap_or(Recipe::CURRENT)
}

/// **The recipe a recording's ground was built by**: the one it names, or
/// recipe 1 for a recording that names none (every one made before N09).
///
/// # Errors
///
/// A recipe this build does not know, with the reason a replay prints.
pub fn of_recording(version: Option<u32>) -> Result<Recipe, String> {
    let version = version.unwrap_or(1);
    Recipe::from_version(version).ok_or_else(|| {
        format!(
            "the recording's ground relief was built by recipe {version}, which this client does not know (it knows 1 to {}); it is not replayed over other ground",
            Recipe::NEWEST.version()
        )
    })
}

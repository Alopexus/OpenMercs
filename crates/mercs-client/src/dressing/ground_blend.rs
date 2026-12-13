//! **The low cover drawn into the ground** (ADR 0206 section 6; round
//! twenty-four, the owner on the carpet's stills: "all grass and bush
//! detail items don't appear to blend particularly well with the ground,
//! standing out quite prominantly at the moment. Perhaps it's a bit too
//! sharp? It currently has the appearance of lego scattered across the
//! ground rather than naturally occuring flora").
//!
//! The grass tufts, the ground cover's fans and the shrubs and bushes (the
//! dressing's `grass`, `cover` and `shrub` kinds, the carpet's and the
//! meadow's and every biome's alike) are drawn by the instanced shader
//! ([`GroundBlend`]) with their normals bent toward their copy's up, so
//! they are lit as the ground under them; their colours a little greyer
//! and drawn toward the ground's; their roots in the ground's colour made
//! darker, turning to their own up their height; their cut edges easing
//! into the ground's colour; no highlight; and the far ones melting into
//! the ground's colour. The ground's colour is the floor image's mean (as
//! Enhanced's debris takes it), or [`NO_FLOOR`] where the map has none.
//!
//! `MERCS_DRESSING_BLEND=off` draws them as before (the control);
//! `MERCS_DRESSING_BLEND=bend=0.75,grey=0.3,...` (any of [`BUILT`]'s
//! names, and `colour=r:g:b` in 0 to 255 for the ground's) tunes it for a
//! look. Classic draws no dressing.

use crate::hardware::instanced::GroundBlend;

/// The lever. See the module's account.
pub const LEVER: &str = "MERCS_DRESSING_BLEND";

/// **The ground's colour where the map's floor has no image** (sRGB, 0 to
/// 255): bet1's grass as drawn in the flight build's chase still at 10 s,
/// `(98, 107, 59)`, over its scene light's share on level ground (ambient
/// 0.12 and the key light's `(1, 1, 0.78)` at 45 degrees). A look, not a
/// derivation.
pub const NO_FLOOR: [u8; 3] = [118, 129, 88];

/// **The built terms**, each a look chosen on the stills (ADR 0206
/// section 6): the normal three quarters of the way to the copy's up, a
/// fifth of the saturation taken, 0.12 of the way to the ground's colour,
/// the root over the lowest 45% of the height at 0.85 of the ground's
/// colour, the cut edge 0.35 the ground's, and the far copies melting
/// into the ground by up to 0.4 between 25 m and 250 m. (A stronger set,
/// `grey=0.35,toward=0.25,dark=0.7,edge=0.5,melt=0.55`, all but hid the
/// carpet from the chase camera.) The colour is filled in by [`chosen`].
pub const BUILT: GroundBlend = GroundBlend {
    colour: [0.0; 3],
    bend: 0.75,
    grey: 0.2,
    toward: 0.12,
    root: 0.45,
    dark: 0.85,
    edge: 0.35,
    melt: 0.4,
    near: 2_500.0,
    far: 25_000.0,
};

/// **The terms a flight draws by**: [`BUILT`] in the ground's colour
/// (`floor`, the floor image's mean, or [`NO_FLOOR`]), with the lever's
/// words over them; `None` under `off`. Says once what it chose.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn chosen(floor: Option<[u8; 3]>) -> Option<GroundBlend> {
    let word = std::env::var(LEVER).ok();
    let chosen = from_word(word.as_deref(), floor);
    match &chosen {
        Some(b) => println!(
            "dressing: the low cover drawn into the ground (ADR 0206 section 6; {LEVER}=off draws it as before): the ground's colour {:?} ({}), {b:?}",
            b.colour.map(|c| (c * 255.0).round() as u8),
            if floor.is_some() {
                "the floor image's mean"
            } else {
                "no floor image: bet1's grass"
            },
        ),
        None => println!("dressing: the low cover drawn as before ({LEVER}=off)"),
    }
    chosen
}

/// [`chosen`] for the lever's word: `off` none; otherwise [`BUILT`] in the
/// ground's colour with each `name=value` over it (unknown names and
/// values that do not parse are left as built).
#[must_use]
pub fn from_word(word: Option<&str>, floor: Option<[u8; 3]>) -> Option<GroundBlend> {
    let word = word.map(str::trim).unwrap_or("");
    if word.eq_ignore_ascii_case("off") {
        return None;
    }
    let mut b = BUILT;
    b.colour = floor.unwrap_or(NO_FLOOR).map(|c| f32::from(c) / 255.0);
    for pair in word.split(',') {
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name == "colour" {
            let parts: Vec<f32> = value
                .split(':')
                .filter_map(|v| v.trim().parse::<f32>().ok())
                .collect();
            if let [r, g, bl] = parts[..] {
                b.colour = [r, g, bl].map(|c| (c / 255.0).clamp(0.0, 1.0));
            }
            continue;
        }
        let Ok(v) = value.trim().parse::<f32>() else {
            continue;
        };
        match name {
            "bend" => b.bend = v,
            "grey" => b.grey = v,
            "toward" => b.toward = v,
            "root" => b.root = v,
            "dark" => b.dark = v,
            "edge" => b.edge = v,
            "melt" => b.melt = v,
            // Metres, as the carpet's tuning lever takes its distances.
            "near" => b.near = v * 100.0,
            "far" => b.far = v * 100.0,
            _ => {}
        }
    }
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The lever's words**: unset the built terms in the floor's colour
    /// or bet1's grass; `off` none; names over them, metres for the
    /// distances; a word that does not parse left as built.
    #[test]
    fn the_levers_words() {
        let built = from_word(None, Some([255, 0, 51])).expect("on");
        assert_eq!(built.colour, [1.0, 0.0, 0.2]);
        assert_eq!(
            GroundBlend {
                colour: [0.0; 3],
                ..built
            },
            BUILT
        );
        assert_eq!(
            from_word(Some(""), None).expect("on").colour,
            NO_FLOOR.map(|c| f32::from(c) / 255.0)
        );
        assert_eq!(from_word(Some("off"), None), None);
        assert_eq!(from_word(Some(" OFF "), Some([1, 2, 3])), None);
        let tuned = from_word(Some("bend=0.5,near=10,far=x,colour=0:255:0,what=1"), None).unwrap();
        assert_eq!(tuned.bend, 0.5);
        assert_eq!(tuned.near, 1_000.0);
        assert_eq!(tuned.far, BUILT.far);
        assert_eq!(tuned.colour, [0.0, 1.0, 0.0]);
    }
}

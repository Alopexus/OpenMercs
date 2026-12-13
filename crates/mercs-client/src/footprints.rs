//! **A Mech's footprints on the drawn ground** (ADR 0200; the owner,
//! 2026-11-13: "Mech footprint decals left on the ground, correct decal for
//! the shape of the mech's foot", and his answer: Enhanced only).
//!
//! Where a walking Mech's drawn foot plants (`mech_gait`'s plants, the
//! player's and every AI Mech's, each client from what it draws), its sole
//! is pressed into the ground at the foot's place and heading as the pose
//! draws it: a record in the craters' buffer (`hardware/craters.rs`), drawn
//! by the relief ground's look as a crater is (sunk by the parallax, lit by
//! its slope, darkened), its shape the sole's **mask**. A mask is made once
//! per chassis and leg ([`make_sole`]) from the foot's geometry below the
//! knee: every triangle of those parts, at rest, clipped to [`BAND`] over
//! the lowest of them and seen from below. A remade Mech's comes from its
//! package's parts, the archive's from the model's own.
//!
//! **How a print looks goes by the floor's class** ([`look_of`], G1's
//! table): snow, sand, dirt and grass take one, rock and ice a faint
//! scuff, a paved floor none; on a snow floor each print by the ground
//! where its foot lands, the steep material's rock a scuff
//! ([`steep_share`], ADR 0200's *Snow and ice*). **How long**: the newest [`KEEP`] a Mech, each fading
//! to nothing over [`FADE`] seconds in [`FADE_STEPS`] steps (the craters'
//! bake redraws a print's reach at each step, so a smooth fade would redraw
//! it every frame).
//!
//! Nothing here reaches the simulation, collision or the walk: the feet
//! stand on the undented ground. `MERCS_FOOTPRINTS=off` is the control;
//! Classic draws none.

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::gait::walk::GaitRig;
use mercs_assets::pose::Pose;
use mercs_render::device::{SOLE_MASK_SIDE, SoleMask, SolePrint, TerrainCrater};

use crate::mech_gait::Walker;

/// **`MERCS_FOOTPRINTS=off`**: none (the control). On under Enhanced's
/// look; Classic keeps the original's bare ground whatever it says.
pub const LEVER: &str = "MERCS_FOOTPRINTS";
/// How many prints a Mech keeps (`MERCS_FOOTPRINTS_KEEP`).
pub const KEEP_LEVER: &str = "MERCS_FOOTPRINTS_KEEP";
/// How long a print takes to fade to nothing, seconds
/// (`MERCS_FOOTPRINTS_FADE`).
pub const FADE_LEVER: &str = "MERCS_FOOTPRINTS_FADE";
/// Every print's depth scaled (`MERCS_FOOTPRINTS_DEPTH`; [`SUBTLER`]'s
/// unless set, 1 the first look's table below).
pub const DEPTH_LEVER: &str = "MERCS_FOOTPRINTS_DEPTH";
/// Every print's darkening scaled (`MERCS_FOOTPRINTS_SHADE`, as the depth).
pub const SHADE_LEVER: &str = "MERCS_FOOTPRINTS_SHADE";
/// Every print's slope shading scaled, its light's bend
/// (`MERCS_FOOTPRINTS_BEND`, as the depth).
pub const BEND_LEVER: &str = "MERCS_FOOTPRINTS_BEND";
/// **A little more subtle** (the owner, 2026-11-13: "The prints are also
/// very pronounced at the moment, though they do look great ... a little
/// bit more subtle"; ADR 0200's "Subtler"): the first look's depth, its
/// darkening and its bend scaled by these unless the levers say, chosen by
/// stills (`stills\s5`, `subtle-a`): still clearly a sole from the chase
/// camera at a walk.
pub const SUBTLER: Look = Look {
    depth: 0.7,
    shade: 0.65,
    bend: 0.75,
};
/// **`MERCS_FOOTPRINTS_SNOW=before`**: snow and ice as checklist 22 flew
/// them (the control for ADR 0200's *Snow and ice*): snow's first depth
/// ([`SNOW_BEFORE`]) and no ice, a snow floor's steep material pressed as
/// the floor.
pub const SNOW_LEVER: &str = "MERCS_FOOTPRINTS_SNOW";
/// Snow's depth in the first look's table before ADR 0200's *Snow and ice*
/// (world units, drawn at [`SUBTLER`]'s 0.7).
pub const SNOW_BEFORE: f32 = 10.0;

/// Whether [`SNOW_LEVER`] asks for snow and ice as before.
fn snow_before() -> bool {
    std::env::var(SNOW_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("before"))
}

/// **A line a print** (`MERCS_FOOTPRINTS_TRACE=1`): where it was pressed
/// and what it took (an instrument), and at the first, the census of the
/// ice about it.
pub const TRACE_LEVER: &str = "MERCS_FOOTPRINTS_TRACE";
/// **`MERCS_FOOTPRINTS_STRESS=<n>`**: at the player's first print, `n` more
/// of its sole on a grid ahead of it (a cost run's instrument, as
/// `MERCS_CRATERS_STRESS` is the craters').
pub const STRESS_LEVER: &str = "MERCS_FOOTPRINTS_STRESS";

/// The prints a Mech keeps unless its lever says: forty-eight strides (a
/// trail of about 560 m at a walk; the owner, checklist 22: "96 footprints
/// kept per-mech is better, lets go with that"; 48 before, 24 before ADR
/// 0200's "Cost").
pub const KEEP: usize = 96;
/// The seconds a print takes to fade to nothing unless its lever says (the
/// owner, checklist 22: "perhaps 180 seconds on the fade"; 120 before, 90
/// before ADR 0200's "Cost").
pub const FADE: f32 = 180.0;
/// The steps it fades in.
pub const FADE_STEPS: f32 = 6.0;
/// **The oldest fade out** (the owner, checklist 23: "could we have 10
/// oldest footsteps gradually fade away (over 10 seconds) rather than
/// disappearing abruptly? This could potentially exceed the 96 limit per
/// mech on occasion, but would keep the average at the right level"; ADR
/// 0200's *The oldest fade out*): a Mech's newest [`KEEP`] less [`TAIL`]
/// prints are whole; as each new one lands, the oldest whole one begins to
/// fade out over [`OUT`] seconds in [`OUT_STEPS`] steps, and goes when it
/// has. At a walk a print lands about every second, so about ten are
/// fading at once and a walking Mech holds about [`KEEP`]; faster, more.
/// `MERCS_FOOTPRINTS_TAIL=<n>` sets the tail (0: whole up to [`KEEP`], the
/// fading ones past it).
pub const TAIL_LEVER: &str = "MERCS_FOOTPRINTS_TAIL";
/// **`MERCS_FOOTPRINTS_OUT=<s>`**: how long the oldest take to fade out;
/// `pop` (or 0) the before (checklist 23's): the newest [`KEEP`] whole and
/// the oldest gone at once as the next lands.
pub const OUT_LEVER: &str = "MERCS_FOOTPRINTS_OUT";
/// The prints of a Mech's trail fading out at a walk unless its lever says.
pub const TAIL: usize = 10;
/// The seconds the oldest take to fade out unless its lever says.
pub const OUT: f32 = 10.0;
/// The steps they fade out in (the bake redraws a print's reach at each:
/// ADR 0200's *The oldest fade out* for the count by its cost), unless
/// `MERCS_FOOTPRINTS_OUT_STEPS=<n>` says (a cost run's lever).
pub const OUT_STEPS: f32 = 5.0;
/// The steps' lever ([`OUT_STEPS`]).
pub const OUT_STEPS_LEVER: &str = "MERCS_FOOTPRINTS_OUT_STEPS";
/// **A skate leaves scrapes** (the owner, checklist 23: "could we add
/// scrape marks left by the feet when a mech is jump-jet 'skating' along
/// the ground as well? this can be treated in the same way as footprints,
/// buy would be lengthened for the duration of the skate of course, same
/// goes for a skate after landing from using jump-jets before regular
/// footsteps resume"; ADR 0200's *Scrapes*): while the walk drags a Mech's
/// planted feet (`GaitFrame::skating`), each dragged sole is pressed in as
/// a print is, swept along the way it went, in pieces of up to [`PIECE`];
/// each piece one of its Mech's prints, fading as they do.
/// `MERCS_FOOTPRINTS_SCRAPES=off` leaves them out (the before).
pub const SCRAPES_LEVER: &str = "MERCS_FOOTPRINTS_SCRAPES";
/// **The longest piece of a scrape**, world units (4 m): the piece being
/// lengthened is redrawn by the bake each frame (its reach, gone and
/// come), so a short one keeps that small; a finished piece is a print.
pub const PIECE: f32 = 400.0;
/// A dragged foot's scrape ends when its last reading is this old,
/// seconds (a walker gone and come back).
const SCRAPE_GAP: f64 = 0.5;
/// **The piece being lengthened is redrawn** each time the sole has gone
/// this much further, world units (50 cm, under the sole), and when the
/// scrape ends: at a skate's 20 m/s every second frame, halving the bake's
/// redraws (ADR 0200's *Scrapes*, the GTX 960).
pub const SCRAPE_STRIDE: f64 = 50.0;
/// **How high over the foot's lowest point its sole is read from**, world
/// units (30 cm): a slab's sole, a bird foot's toes, not the ankle above.
pub const BAND: f32 = 30.0;
/// The share of a mask's half left about the sole, for the soil pushed up
/// about it (`craters::PRINT_RIM_TEXELS`) and the filtering.
pub const MARGIN: f32 = 0.15;
/// The subsamples a texel side when a sole is drawn into its mask.
const SUBSAMPLES: usize = 4;
/// The widest seam between a foot's parts closed, texels ([`closed`]).
const SEAM_TEXELS: isize = 2;

/// **Whether the prints are drawn**: Enhanced's look and not
/// `MERCS_FOOTPRINTS=off`.
#[must_use]
pub fn chosen(presentation: &mercs_campaign::ruleset::Presentation) -> bool {
    !crate::dressing::classic_look(presentation)
        && !std::env::var(LEVER).is_ok_and(|v| {
            let v = v.trim();
            v.eq_ignore_ascii_case("off") || v == "0"
        })
}

/// **`MERCS_FOOTPRINTS_SHEETS=off|floor|material`: the prints on the
/// remade terrain sheets** (ADR 0200's *On the remade sheets*; the owner's
/// checklist of 2026-12-06 on gra2scn1, tra1scn1 and sol5scn1: "the mech
/// footprints aren't appearing on the ground surfaces of this map"). A
/// print's record lies on the surface its foot stands on (the walk's
/// ground, a sheet's where it collides), and the world's faces were handed
/// the craters alone, so a Mech walking on a sheet pressed its print on the
/// relief ground under it, hidden there. `off` is that: the world's shader
/// to the byte and its words the craters'. `floor` hands the world's faces
/// the prints too and a remade terrain sheet's faces that face up read them
/// (`craters::sheet_prints_patched`), each with the floor's look as on the
/// floor; `material` the same, a print pressed on a sheet moved toward
/// rock's scuff by the share of rock the mountains' look draws where its
/// foot lands ([`SHEET_ROCK_DEGREES`]). Enhanced only, as the prints.
pub const SHEETS_LEVER: &str = crate::hardware::craters::SHEETS_LEVER;

/// What [`SHEETS_LEVER`] chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheets {
    /// None on a sheet (the before).
    Off,
    /// The floor's look on a sheet as on the floor.
    Floor,
    /// The floor's look moved toward rock's scuff by the rock the sheet
    /// draws under the foot.
    Material,
}

/// **The default of [`SHEETS_LEVER`]**: `material`, the owner's choice
/// (2026-12-06, relayed by the round's orchestrator: "a scuff is fine for
/// sol's rock hills, as long as the sand has proper prints, we're good
/// there"). One constant.
pub const SHEETS: Sheets = Sheets::Material;

/// **The rock's band on a sheet**, degrees of slope, under which a print
/// on a sheet is the floor's whole and over which rock's scuff. First the
/// mountains' look's steep band before its wander (`mountain_look.rs`'s
/// `mountain_slope_weight`, 20 to 36 degrees); since 2026-12-06 (lane
/// prints2) 28 to 40: on tra1scn1's sand hills a walkable flank of 28 to
/// 31 degrees kept half a print, and hill 7 draws its pale cracked rock from
/// about 28 degrees.
pub const SHEET_ROCK_DEGREES: [f32; 2] = [28.0, 40.0];

/// **The reach a sheet's slope is read over** (world units, lane prints2):
/// each side of the foot along `x` and `z`, the ground's heights there
/// making the plane whose slope [`SHEET_ROCK_DEGREES`] reads (about a
/// Mech's sole: one collision facet's slope jumped from 6 to 29 degrees
/// between neighbouring prints on one flank).
pub const SHEET_SLOPE_REACH: f32 = 200.0;

/// **The slope of the plane through four heights** (`1 - n_y`): the
/// ground's at `reach` each side of a place along `x` (`[-x, +x]`) and `z`
/// (`[-z, +z]`), [`SHEET_SLOPE_REACH`]'s reading.
#[must_use]
pub fn slope_over(x: [f32; 2], z: [f32; 2], reach: f32) -> f32 {
    let gx = (x[1] - x[0]) / (2.0 * reach);
    let gz = (z[1] - z[0]) / (2.0 * reach);
    (1.0 - 1.0 / (1.0 + gx * gx + gz * gz).sqrt()).clamp(0.0, 1.0)
}

/// **A print on a sheet drawn deeper, darker and bent harder than on the
/// floor** (lane prints2, 2026-12-06): a sheet's face reads the prints at
/// the look alone, with no bake and no parallax (ADR 0200's *On the remade
/// sheets*), and a print there was a faint smudge from the chase camera
/// where the floor's beside it reads as a sunk sole. Each of the look's
/// three scaled by this on a sheet, under `floor` and `material` alike;
/// [`SHEET_LOOK_LEVER`] sets them for a flight. Twice the depth and twice
/// the bend, the shade the floor's: the wall's slope four times the floor
/// print's, so the face's bent light draws the sole's edge lit on one side
/// and shaded on the other, its cavity no darker than the floor's
/// (tra1scn1's start, the lane's stills: all three doubled read as a
/// hole darker than any print on the floor; the parallax on a face, the
/// steps reading the prints' height, changed a print by a pixel or two).
pub const SHEET_LOOK: Look = Look {
    depth: 2.0,
    shade: 1.0,
    bend: 2.0,
};

/// **`MERCS_FOOTPRINTS_SHEET_LOOK=depth,shade,bend`**: [`SHEET_LOOK`]'s
/// three in place of its own (one number scales all three alike).
pub const SHEET_LOOK_LEVER: &str = "MERCS_FOOTPRINTS_SHEET_LOOK";

/// [`SHEET_LOOK_LEVER`]'s word: three gains, or one for all three; else
/// [`SHEET_LOOK`].
#[must_use]
pub fn sheet_look_of(word: Option<&str>) -> Look {
    let parts: Vec<f32> = word
        .unwrap_or("")
        .split(',')
        .filter_map(|w| w.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .collect();
    match parts.as_slice() {
        [g] => Look {
            depth: *g,
            shade: *g,
            bend: *g,
        },
        [depth, shade, bend] => Look {
            depth: *depth,
            shade: *shade,
            bend: *bend,
        },
        _ => SHEET_LOOK,
    }
}

/// **A floor image drawn as another class than G1 files it, for the prints
/// alone** (lane prints2, 2026-12-06; the dressing and the debris read G1's
/// own): `MCC1ROCK`, sol5scn1's and sol6scn1's floor, is filed `rock` and
/// drawn as rippled sand, so its prints were rock's scuff ("as long as the
/// sand has proper prints", the owner). G1's other `rock` floors,
/// `GRA1GRO1` and `BUZ1GRO1`, are drawn as rock. **And `GRA1GRO1`**
/// (gra1scn1 to gra5scn1 and the gra planets' random plates) **takes
/// [`FIRM`]'s print** (lane wr4-defaults, 2026-12-06), not rock's scuff:
/// the owner on gra2scn1's ramp after flying build `wr3-1-e3056296`, "Might
/// need to be a little bit more than just a scuff." `BUZ1GRO1` keeps the
/// scuff (nothing was said of it).
pub const DRAWN_AS: &[(&str, &str)] = &[("MCC1ROCK", "sand"), ("GRA1GRO1", FIRM)];

/// **A firm print on hard ground** ([`look_of`]'s class `firm`; not one of
/// G1's), for gra's red rock floor ([`DRAWN_AS`]): shallow, half dirt's
/// depth (3.5 in the table, 2.5 cm drawn, rock's 1.5), its cavity a little
/// darker than dirt's (0.3) and its walls bent harder (3.5), so the sole's
/// outline reads on the floor's busy cracked relief. By stills (lane
/// wr4-defaults, gra2scn1's ramp at night and gra4scn1's west top by day):
/// the first try, 3.5 / 0.2 / 2, darkened a print half as much as dirt's
/// and read to the eye as the scuff; this one 85 to 90 percent of dirt's.
/// On a remade sheet's steep rock it still goes to rock's scuff by
/// [`SHEET_ROCK_DEGREES`], as every floor's print does.
pub const FIRM: &str = "firm";

/// [`DRAWN_AS`]'s class for a floor image, `None` for one drawn as filed.
#[must_use]
pub fn drawn_as(image: &str) -> Option<&'static str> {
    DRAWN_AS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(image.trim()))
        .map(|(_, class)| *class)
}

/// **A foot stands on a sheet** where the highest terrain polygon over its
/// place lies within this of the walk's ground there, world units.
pub const ON_SHEET: f32 = 50.0;

/// [`SHEETS_LEVER`]'s word: `off`, `floor` or `material`; any other word
/// or none, [`SHEETS`].
#[must_use]
pub fn sheets_of(word: Option<&str>) -> Sheets {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("off" | "0" | "none") => Sheets::Off,
        Some("floor" | "on" | "1") => Sheets::Floor,
        Some("material") => Sheets::Material,
        _ => SHEETS,
    }
}

/// **What a mission draws on the sheets**: [`sheets_of`] the lever's word
/// where the prints are drawn at all (`on`: [`chosen`] and a floor that
/// takes a print), else `off` (Classic, `MERCS_FOOTPRINTS=off`, a paved
/// floor).
#[must_use]
pub fn sheets_in_force_of(on: bool, word: Option<&str>) -> Sheets {
    if on { sheets_of(word) } else { Sheets::Off }
}

/// **How a print looks on a floor**: its depth where the sole is whole
/// (world units), how much it darkens there (0 to 1, the craters' cavity)
/// and how much harder than its slope it bends the light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub depth: f32,
    pub shade: f32,
    pub bend: f32,
}

impl Look {
    /// This look moved `share` (0 to 1) of the way to `other`'s.
    #[must_use]
    pub fn toward(self, other: Look, share: f32) -> Look {
        let s = share.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * s;
        Look {
            depth: mix(self.depth, other.depth),
            shade: mix(self.shade, other.shade),
            bend: mix(self.bend, other.bend),
        }
    }
}

/// **The trace's census of the ice about a first print** (ADR 0200's
/// *Snow and ice*; [`TRACE_LEVER`]): the steep material's share
/// ([`steep_share`]) every 4 m over 600 m about `(x, z)`: how much of the
/// ground reads as ice, and the nearest place it is mostly ice, by its way
/// from the print.
fn survey(x: f32, z: f32, band: [f32; 2], under: &dyn Fn(f32, f32) -> [f32; 2]) {
    const STEP: f32 = 400.0;
    const HALF: i32 = 75;
    let (mut samples, mut some, mut most) = (0u32, 0u32, 0u32);
    let mut nearest: Option<(f32, f32, f32)> = None;
    for j in -HALF..=HALF {
        for i in -HALF..=HALF {
            #[allow(clippy::cast_precision_loss)]
            let (dx, dz) = (i as f32 * STEP, j as f32 * STEP);
            let [slope, rock] = under(x + dx, z + dz);
            let share = steep_share(slope, band, rock);
            samples += 1;
            some += u32::from(share > 0.0);
            if share >= 0.5 {
                most += 1;
                let d = dx.hypot(dz);
                if nearest.is_none_or(|(n, _, _)| d < n) {
                    nearest = Some((d, dx, dz));
                }
            }
        }
    }
    println!(
        "footprints: ice census about ({:.1}, {:.1}) m, every {} m over {} m: {samples} places, {some} with some of the steep material, {most} mostly it (share 0.5 or more); the nearest of those {}",
        x / 100.0,
        z / 100.0,
        STEP / 100.0,
        2.0 * HALF as f32 * STEP / 100.0,
        nearest.map_or("none".to_owned(), |(d, dx, dz)| format!(
            "{:.0} m away, {:.0} m along x and {:.0} m along z (bearing {:.0} deg from +z toward +x)",
            d / 100.0,
            dx / 100.0,
            dz / 100.0,
            dx.atan2(dz).to_degrees().rem_euclid(360.0)
        ))
    );
}

/// **The print a floor's class takes** (the first look's table; drawn scaled
/// by [`SUBTLER`] unless the levers say) (G1's `ground-classes.csv`), by
/// stills: snow deepest, then sand, dirt and grass (the blades pressed flat
/// and darker); rock a faint scuff of dust; a paved floor (`flat`) none.
/// A floor with no row takes dirt's. The bend is held low on snow and sand:
/// at 14 cm and a bend of 3 a print's wall leant far enough for the steep
/// ground's material, and the snow's sheen made the sole look like metal
/// (iva1scn1, the Catapult).
///
/// **Snow 1.5 times as deep** as the first build's (15 cm in the table,
/// 10.5 drawn; 10 before), **ice ([`ICE`]) a faint scuff like rock's**:
/// the owner's choice after checklist 22 ("a bit more depth to the foot
/// prints on snow-textured surfaces (iva1scn1) though not on ice textured
/// surfaces"; ADR 0200's *Snow and ice*).
#[must_use]
pub fn look_of(class: Option<&str>) -> Option<Look> {
    let look = |depth, shade, bend| Some(Look { depth, shade, bend });
    match class.map(str::to_ascii_lowercase).as_deref() {
        Some("snow") => look(15.0, 0.2, 1.0),
        Some("sand") => look(8.0, 0.2, 1.8),
        Some("grass") => look(5.0, 0.3, 2.0),
        Some("rock" | ICE) => look(1.5, 0.12, 1.5),
        // A little more than rock's scuff ([`FIRM`], gra's floor).
        Some(FIRM) => look(3.5, 0.3, 3.5),
        Some("flat") => None,
        _ => look(7.0, 0.28, 2.5),
    }
}

/// **Ice's name in [`look_of`]**: not one of G1's classes (it files ice
/// and snow both as `snow`), but a floor whose image is
/// `mercs_texgen::variants::ICE`'s (`SPAICE1`, the space stations' ice,
/// P9's census; ADR 0200's *Snow and ice*).
pub const ICE: &str = "ice";

/// **A snow floor's steep material takes the scuff** (ADR 0200's *Snow and
/// ice*): the Ivanovo floors' `IVA1GROU` pairs `IVA1CLIF` on the relief
/// ground's slopes and ridgelines, G1's `rock` ("snow over grey rock
/// cliff", glazed pale blue under Ivanovo's sky), so with snow deeper a
/// print there would press 10.5 cm into rock. It takes rock's scuff ([`ICE`]'s
/// look, the same) by the steep material's share where the foot lands
/// ([`steep_share`]). Every other floor's prints keep the floor's look on
/// its steep material, as before.
#[must_use]
pub fn steep_reads_as_ice(floor: &str) -> bool {
    floor.eq_ignore_ascii_case("snow")
}

/// **The steep material's share of the relief ground at a place**, as
/// `terrain_ground.wgsl` blends it (T5, M8): the slope's band over
/// `slope` (`1 - n_y` of the normal the material is chosen by, T6), or the
/// variety's ridgeline `rock` where that is more.
#[must_use]
pub fn steep_share(slope: f32, band: [f32; 2], rock: f32) -> f32 {
    let w = if band[1] > band[0] {
        let t = ((slope - band[0]) / (band[1] - band[0])).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    } else {
        f32::from(u8::from(slope >= band[1]))
    };
    w.max(rock).clamp(0.0, 1.0)
}

/// **The floor's word for [`look_of`] in `scene`**: [`ICE`] where the floor's
/// image is ice (`mercs_texgen::variants::ICE`, by its key in G1's table),
/// else its G1 class; and the floor image's name, for its steep pair.
#[must_use]
pub fn floor_of(scene: &str) -> Option<(&'static str, &'static str)> {
    mercs_terrain::classes::TABLE
        .lines()
        .skip(1)
        .map(|line| line.trim_end_matches('\r'))
        .find_map(|line| {
            let mut fields = line.split(',');
            let (row, role, key, name, class) = (
                fields.next()?,
                fields.next()?,
                fields.next()?,
                fields.next()?,
                fields.next()?,
            );
            (role == "floor" && row.eq_ignore_ascii_case(scene.trim())).then(|| {
                let word = if mercs_texgen::variants::ICE.contains(&key) {
                    ICE
                } else {
                    class
                };
                (word, name)
            })
        })
}

/// **`MERCS_FOOTPRINTS_FLOOR=<class>`**: every print takes this class's look
/// ([`look_of`]: `sand`, `dirt`, `grass`, `snow`, `rock`, `ice`, `firm`) in place of
/// the scene floor's G1 class, on the floor and the remade sheets alike; the
/// prints alone (the dressing and the debris read the floor's own). A flight's
/// lever (2026-12-06, lane prints): sol5scn1's floor is filed `rock`
/// (`MCC1ROCK`) and drawn as rippled sand, so its prints are rock's scuff.
pub const FLOOR_LEVER: &str = "MERCS_FOOTPRINTS_FLOOR";

/// [`FLOOR_LEVER`]'s word as a class [`look_of`] knows; `None` for none or
/// another word.
#[must_use]
pub fn floor_word(word: Option<&str>) -> Option<&'static str> {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("sand") => Some("sand"),
        Some("dirt") => Some("dirt"),
        Some("grass") => Some("grass"),
        Some("snow") => Some("snow"),
        Some("rock") => Some("rock"),
        Some("ice") => Some(ICE),
        Some(FIRM) => Some(FIRM),
        _ => None,
    }
}

/// **The whole prints a Mech keeps** before the oldest begins to fade out:
/// `keep` less the `tail` fading at a walk, one at the least.
fn whole(keep: usize, tail: usize) -> usize {
    keep.saturating_sub(tail).max(1)
}

/// A lever's number at or above zero, or `None`.
fn read(name: &str) -> Option<f32> {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
}

/// **One leg's sole**: its mask, the mask's middle at rest (model space,
/// on the sole's lowest height) and the part whose pose carries it (the
/// one with the most of the sole).
#[derive(Debug, Clone, PartialEq)]
pub struct Sole {
    pub mask: SoleMask,
    pub middle: [f32; 3],
    pub part: usize,
}

/// A triangle clipped to `y <= top`: its corners on the ground plane,
/// `[x, z]`, none when it lies wholly above.
fn clipped(t: &[[f32; 3]; 3], top: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(4);
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        let (ina, inb) = (a[1] <= top, b[1] <= top);
        if ina {
            out.push([a[0], a[2]]);
        }
        if ina != inb {
            let s = (top - a[1]) / (b[1] - a[1]);
            out.push([a[0] + (b[0] - a[0]) * s, a[2] + (b[2] - a[2]) * s]);
        }
    }
    out
}

/// Twice a polygon's signed area on the ground plane.
fn area2(p: &[[f32; 2]]) -> f32 {
    (0..p.len())
        .map(|k| {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// **A seam closed**: a texel between two covered ones up to
/// [`SEAM_TEXELS`] apart along a row or a column takes the lesser of them.
/// The archive's feet are built of parts that meet with a sliver between
/// them (the Atlas's toe and heel, the Commando's), which a print would
/// otherwise draw as a ridge across the sole.
fn closed(coverage: &[u8]) -> Vec<u8> {
    let side = SOLE_MASK_SIDE as isize;
    let at = |i: isize, j: isize| {
        if i < 0 || j < 0 || i >= side || j >= side {
            0
        } else {
            coverage[(j * side + i) as usize]
        }
    };
    (0..side * side)
        .map(|k| {
            let (i, j) = (k % side, k / side);
            let mut own = at(i, j);
            for gap in 1..=SEAM_TEXELS {
                for low in 1..=gap {
                    let high = gap + 1 - low;
                    own = own
                        .max(at(i - low, j).min(at(i + high, j)))
                        .max(at(i, j - low).min(at(i, j + high)));
                }
            }
            own
        })
        .collect()
}

/// **A sole made from its foot's triangles** (rest model space, each with
/// the part it belongs to): those below [`BAND`] over the lowest corner,
/// seen from below, drawn into a [`SOLE_MASK_SIDE`]² mask whose rows run
/// along the model's `+z` (the Mech's forward at rest) and columns along
/// its `+x`, [`MARGIN`] left about the sole. `None` with nothing to read.
#[must_use]
pub fn make_sole(triangles: &[(usize, [[f32; 3]; 3])]) -> Option<Sole> {
    let low = triangles
        .iter()
        .flat_map(|(_, t)| t.iter().map(|v| v[1]))
        .fold(f32::INFINITY, f32::min);
    if !low.is_finite() {
        return None;
    }
    let top = low + BAND;
    let polygons: Vec<(usize, Vec<[f32; 2]>)> = triangles
        .iter()
        .map(|(part, t)| (*part, clipped(t, top)))
        .filter(|(_, p)| p.len() >= 3 && area2(p).abs() > 1e-3)
        .collect();
    let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for (_, p) in &polygons {
        for v in p {
            for k in 0..2 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
    }
    if !(hi[0] - lo[0] > 1.0 && hi[1] - lo[1] > 1.0) {
        return None;
    }
    // Half the width across (x) and the length along (z), with the margin.
    let half_x = (hi[0] - lo[0]) * 0.5 / (1.0 - MARGIN);
    let half_z = (hi[1] - lo[1]) * 0.5 / (1.0 - MARGIN);
    let middle = [(lo[0] + hi[0]) * 0.5, low, (lo[1] + hi[1]) * 0.5];
    let fine = SOLE_MASK_SIDE * SUBSAMPLES;
    let step = [2.0 * half_x / fine as f32, 2.0 * half_z / fine as f32];
    let origin = [middle[0] - half_x, middle[2] - half_z];
    let mut covered = vec![false; fine * fine];
    let mut by_part: HashMap<usize, f32> = HashMap::new();
    for (part, p) in &polygons {
        *by_part.entry(*part).or_default() += area2(p).abs();
        let sign = area2(p).signum();
        let (mut plo, mut phi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for v in p {
            for k in 0..2 {
                plo[k] = plo[k].min(v[k]);
                phi[k] = phi[k].max(v[k]);
            }
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let span = |k: usize| {
            let a = ((plo[k] - origin[k]) / step[k] - 0.5).floor().max(0.0) as usize;
            let b = (((phi[k] - origin[k]) / step[k] - 0.5).ceil().max(0.0) as usize).min(fine - 1);
            a..=b
        };
        for j in span(1) {
            for i in span(0) {
                let q = [
                    origin[0] + (i as f32 + 0.5) * step[0],
                    origin[1] + (j as f32 + 0.5) * step[1],
                ];
                let inside = (0..p.len()).all(|k| {
                    let (a, b) = (p[k], p[(k + 1) % p.len()]);
                    let cross = (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
                    cross * sign >= 0.0
                });
                if inside {
                    covered[j * fine + i] = true;
                }
            }
        }
    }
    let per = (SUBSAMPLES * SUBSAMPLES) as f32;
    let coverage: Vec<u8> = (0..SOLE_MASK_SIDE * SOLE_MASK_SIDE)
        .map(|k| {
            let (i, j) = (k % SOLE_MASK_SIDE, k / SOLE_MASK_SIDE);
            let mut n = 0;
            for sj in 0..SUBSAMPLES {
                for si in 0..SUBSAMPLES {
                    let (fi, fj) = (i * SUBSAMPLES + si, j * SUBSAMPLES + sj);
                    n += usize::from(covered[fj * fine + fi]);
                }
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let b = (n as f32 / per * 255.0).round() as u8;
            b
        })
        .collect();
    let texels = closed(&coverage);
    let part = by_part
        .iter()
        .max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(part, _)| *part)?;
    Some(Sole {
        mask: SoleMask {
            half: [half_z, half_x],
            texels,
        },
        middle,
        part,
    })
}

/// **A leg's foot triangles** from the archive's model: every triangle of
/// its parts below the knee, at rest, with its part.
#[must_use]
pub fn archive_triangles(
    model: &ChassisModel,
    rig: &GaitRig,
    leg: usize,
) -> Vec<(usize, [[f32; 3]; 3])> {
    let Some(leg) = rig.legs.get(leg) else {
        return Vec::new();
    };
    leg.below_knee
        .iter()
        .filter_map(|&index| Some((index, model.part_nodes.get(index)?)))
        .flat_map(|(index, part)| {
            model
                .triangles
                .get(part.triangles.clone())
                .unwrap_or(&[])
                .iter()
                .map(move |t| (index, [t[0], t[1], t[2]].map(|v| [v.x, v.y, v.z])))
        })
        .collect()
}

/// A chassis's leg's sole as the prints take it: its mask's slot, the
/// mask's middle at rest and the part carrying it.
type Slot = (u16, [f32; 3], usize);

/// One print pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Print {
    at: [f64; 2],
    height: f32,
    along: [f32; 2],
    radius: f32,
    mask: u16,
    seed: u32,
    born: f64,
    /// Its look where it was pressed (the floor's, or toward ice's on a
    /// snow floor's steep material).
    look: Look,
    /// When it began to fade out, past its Mech's whole prints ([`TAIL`]).
    out: Option<f64>,
    /// A scrape's piece: half the way its sole was dragged each side of
    /// `at`, in the sole's axes `[across, along]` ([`SCRAPES_LEVER`]); a
    /// print's is zero.
    drag: [f32; 2],
    /// Its number among the prints pressed this mission.
    id: u64,
}

/// **A foot the skate is dragging** ([`SCRAPES_LEVER`]): the piece being
/// lengthened (its print's number), where it began and the sole's way
/// there, when it was last read, and the scrape's pieces, length and
/// start for the trace.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Dragged {
    piece: u64,
    from: [f64; 2],
    along: [f32; 2],
    read: f64,
    pieces: u32,
    /// The finished pieces' length, and the whole scrape's, world units.
    done: f64,
    length: f64,
    began: f64,
    /// The piece's length as drawn, where the sole is now, and its
    /// corners' reach.
    drawn: f64,
    at: [f64; 2],
    corner: f32,
}

/// **The prints a Mech held, frame by frame** (ADR 0200's *The oldest
/// fade out*, the trace's count): the player's, from the frame its first
/// print began to fade out (or, under `MERCS_FOOTPRINTS_OUT=pop`, went).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    /// The frames counted, the prints held over them, the fading ones
    /// among them, and the most held in one frame.
    pub frames: u64,
    pub prints: u64,
    pub fading: u64,
    pub most: usize,
}

impl Held {
    /// The prints held a frame on average.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn mean(&self) -> f64 {
        self.prints as f64 / self.frames.max(1) as f64
    }

    /// The fading ones among them a frame on average.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn mean_fading(&self) -> f64 {
        self.fading as f64 / self.frames.max(1) as f64
    }
}

/// **Where a snow floor's prints take the scuff** ([`steep_reads_as_ice`]):
/// the scuff's look as drawn, and the relief ground's steep band as
/// `1 - n_y` ([`steep_share`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Steep {
    look: Look,
    band: [f32; 2],
}

/// **Every Mech's prints** this mission, and each sole's mask.
#[derive(Debug, Default)]
pub struct Footprints {
    on: bool,
    look: Option<Look>,
    /// Ice's look on a snow floor's steep material, where it has one.
    steep: Option<Steep>,
    keep: usize,
    fade: f32,
    /// The trail's tail fading out ([`TAIL`]) and how long it takes
    /// ([`OUT`]; 0 the before, the oldest past `keep` gone at once).
    tail: usize,
    out: f32,
    out_steps: f32,
    /// The player's prints held ([`Held`]), and whether its trail is full
    /// (its first print faded out or went).
    held: Held,
    full: bool,
    trace: bool,
    /// Whether the trace's census of the ice about the first print is
    /// written.
    surveyed: bool,
    /// The stress's prints ([`STRESS_LEVER`]), and whether pressed.
    stress: usize,
    stressed: bool,
    /// Each chassis's (lower case, whether drawn remade) leg's slot among
    /// `masks`, or `None` where its sole could not be read.
    soles: HashMap<(String, bool, usize), Option<Slot>>,
    masks: Vec<SoleMask>,
    prints: HashMap<Walker, VecDeque<Print>>,
    /// The prints as the ground draws them now, faded ([`Self::fade_to`]).
    drawn: Vec<TerrainCrater>,
    pressed: u64,
    /// The feet that came down since [`Self::take_trodden`] was last
    /// asked: what the foliage lies flat under (ADR 0209 section 10).
    trodden: Vec<Trodden>,
    /// Whether the feet are kept for the foliage ([`Self::treads`]): a
    /// grassland's, under the foliage's lever and its tread's.
    treads: bool,
    /// Whether a skate leaves scrapes ([`SCRAPES_LEVER`]), each foot being
    /// dragged, and the scrapes' pieces pressed.
    scrapes: bool,
    dragged: HashMap<(Walker, usize), Dragged>,
    pieces: u64,
    /// What the remade sheets draw ([`SHEETS_LEVER`]), and rock's scuff as
    /// drawn, which `material` moves a print on a sheet toward.
    sheets: Option<Sheets>,
    rock: Option<Look>,
    /// A print on a sheet's gains ([`SHEET_LOOK`], [`SHEET_LOOK_LEVER`]).
    sheet_look: Option<Look>,
}

/// **A foot that came down**: where (world `x`, `z`), its sole's length's
/// way, its sole's half length and half width, and when (seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trodden {
    pub at: [f64; 2],
    pub along: [f32; 2],
    pub half: [f32; 2],
    pub time: f64,
}

impl Footprints {
    /// **For a mission on `scene`**: on when `on` ([`chosen`]) and its
    /// floor takes a print ([`look_of`]); the levers read once.
    #[must_use]
    pub fn new(on: bool, scene: &str) -> Self {
        let floor = floor_of(scene);
        let before = snow_before();
        // Before, the floor's G1 class alone (a station's ice is `snow`).
        let class = if before {
            mercs_dressing::scatter::floor_class(scene)
        } else {
            // The class the floor's image is drawn as (`DRAWN_AS`), else G1's.
            floor.map(|(word, image)| drawn_as(image).unwrap_or(word))
        };
        // A class the flight names in place of the floor's (`FLOOR_LEVER`).
        let class = floor_word(std::env::var(FLOOR_LEVER).ok().as_deref()).or(class);
        let drawn = |look: Look| Look {
            depth: look.depth * read(DEPTH_LEVER).unwrap_or(SUBTLER.depth),
            shade: (look.shade * read(SHADE_LEVER).unwrap_or(SUBTLER.shade)).min(1.0),
            bend: look.bend * read(BEND_LEVER).unwrap_or(SUBTLER.bend),
        };
        let first = |class: Option<&str>| {
            look_of(class).map(|look| match class {
                Some(c) if before && c.eq_ignore_ascii_case("snow") => Look {
                    depth: SNOW_BEFORE,
                    ..look
                },
                _ => look,
            })
        };
        let look = first(class).map(drawn);
        // A snow floor's steep material on the relief ground, by its pair
        // (`crate::slope_materials`) and the band the ground draws it in.
        let steep = floor
            .filter(|&(word, _)| steep_reads_as_ice(word) && !before)
            .and_then(|(_, name)| {
                crate::slope_materials::CHOICES
                    .iter()
                    .find(|(n, ..)| *n == name)
            })
            .and_then(|&(_, base, steep, reference)| {
                let choice = crate::slope_materials::Choice {
                    base,
                    steep,
                    reference,
                };
                let band = crate::slope_materials::band_for_scene(
                    &choice,
                    crate::slope_materials::Surface::Relief,
                    Some(scene),
                    std::env::var(crate::slope_materials::Surface::Relief.lever())
                        .ok()
                        .as_deref(),
                );
                Some(Steep {
                    look: drawn(look_of(Some(ICE))?),
                    #[allow(clippy::cast_possible_truncation)]
                    band: band.map(|d| (1.0 - d.to_radians().cos()) as f32),
                })
            });
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let keep = read(KEEP_LEVER).map_or(KEEP, |k| k as usize);
        let fade = read(FADE_LEVER).filter(|f| *f > 0.0).unwrap_or(FADE);
        // The oldest fade out unless `pop` (or 0) says they go at once.
        let out = match std::env::var(OUT_LEVER) {
            Ok(v) if v.trim().eq_ignore_ascii_case("pop") => 0.0,
            _ => read(OUT_LEVER).unwrap_or(OUT),
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let tail = read(TAIL_LEVER).map_or(TAIL, |t| t as usize);
        let out_steps = read(OUT_STEPS_LEVER)
            .filter(|n| *n >= 1.0)
            .map_or(OUT_STEPS, f32::round);
        let scrapes =
            !std::env::var(SCRAPES_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"));
        let on = on && look.is_some_and(|l| l.depth > 0.0) && keep > 0;
        // The remade sheets (ADR 0200's *On the remade sheets*): what the
        // world's upload reads, set for every mission made.
        let sheets = sheets_in_force_of(on, std::env::var(SHEETS_LEVER).ok().as_deref());
        crate::hardware::craters::set_sheet_prints(match sheets {
            Sheets::Off => 0,
            Sheets::Floor => 1,
            Sheets::Material => 2,
        });
        if on {
            let look = look.unwrap_or(Look {
                depth: 0.0,
                shade: 0.0,
                bend: 0.0,
            });
            let trail = if out > 0.0 {
                format!(
                    "the newest {} a Mech whole and the oldest faded out over {out} s in {out_steps} steps as each lands ({OUT_LEVER}=pop for the before)",
                    whole(keep, tail)
                )
            } else {
                format!("the newest {keep} a Mech, the oldest gone at once ({OUT_LEVER}=pop)")
            };
            let trail = format!(
                "{trail}; {}",
                if scrapes {
                    format!(
                        "a skate's dragged soles scrape, in pieces of up to {:.0} m ({SCRAPES_LEVER}=off for none)",
                        PIECE / 100.0
                    )
                } else {
                    format!("no scrapes ({SCRAPES_LEVER}=off)")
                }
            );
            println!(
                "footprints: on ({} floor: {:.1} cm deep, shade {:.2}, bend {:.1}{}), {trail}, each faded over {fade} s, past the bake's window {} ({LEVER}=off for none; ADR 0200)",
                class.unwrap_or("no class"),
                look.depth,
                look.shade,
                look.bend,
                match (steep, floor) {
                    (Some(s), Some((_, name))) => format!(
                        "; its steep material ({}) takes the scuff: {:.1} cm deep, shade {:.2}, bend {:.1}, by its share where the foot lands",
                        crate::slope_materials::CHOICES
                            .iter()
                            .find(|(n, ..)| *n == name)
                            .map_or("?", |c| c.2),
                        s.look.depth,
                        s.look.shade,
                        s.look.bend
                    ),
                    _ if before => format!("; {SNOW_LEVER}=before"),
                    _ => String::new(),
                },
                ["none", "flat", "walked"][crate::hardware::craters::far_prints().min(2) as usize]
            );
            if sheets != Sheets::Off {
                println!(
                    "footprints: on the remade terrain sheets too ({SHEETS_LEVER}={}): {}; drawn on a sheet's faces that face up at the look alone, no parallax (ADR 0200)",
                    if sheets == Sheets::Floor {
                        "floor"
                    } else {
                        "material"
                    },
                    if sheets == Sheets::Floor {
                        "the floor's look".to_owned()
                    } else {
                        format!(
                            "the floor's look moved toward rock's scuff by the sheet's slope over {} to {} degrees where the foot lands",
                            SHEET_ROCK_DEGREES[0], SHEET_ROCK_DEGREES[1]
                        )
                    }
                );
            }
        }
        Self {
            on,
            // The foliage lies flat under a foot whether or not the floor
            // takes a print (ADR 0209 section 10).
            treads: mercs_dressing::foliage::chosen()
                && crate::dressing::wear::tread_chosen()
                && mercs_dressing::biome::for_scene(scene)
                    == Some(mercs_dressing::biome::Biome::Grassland),
            look,
            steep,
            keep,
            fade,
            tail,
            out,
            out_steps,
            scrapes,
            trace: std::env::var(TRACE_LEVER)
                .is_ok_and(|v| !v.trim().is_empty() && v.trim() != "0"),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            stress: read(STRESS_LEVER).map_or(0, |n| {
                (n as usize).min(crate::hardware::craters::PRINTS_MOST)
            }),
            sheets: Some(sheets),
            rock: look_of(Some("rock")).map(drawn),
            sheet_look: Some(sheet_look_of(
                std::env::var(SHEET_LOOK_LEVER).ok().as_deref(),
            )),
            ..Self::default()
        }
    }

    /// Whether any print is pressed this mission.
    #[must_use]
    pub fn on(&self) -> bool {
        self.on
    }

    /// **What the remade sheets draw** ([`SHEETS_LEVER`]): `off` where no
    /// print is drawn at all.
    #[must_use]
    pub fn sheets(&self) -> Sheets {
        self.sheets.unwrap_or(Sheets::Off)
    }

    /// The prints pressed this mission, for a test or a log.
    #[must_use]
    pub fn pressed(&self) -> u64 {
        self.pressed
    }

    /// **Whether a skate leaves scrapes** (ADR 0200's *Scrapes*): the
    /// prints on and not `MERCS_FOOTPRINTS_SCRAPES=off`.
    #[must_use]
    pub fn scrapes(&self) -> bool {
        self.on && self.scrapes
    }

    /// The scrapes' pieces among the prints pressed, for a test or a log.
    #[must_use]
    pub fn pieces(&self) -> u64 {
        self.pieces
    }

    /// Whether any of `walker`'s feet is being dragged.
    #[must_use]
    pub fn dragging(&self, walker: Walker) -> bool {
        self.dragged.keys().any(|&(w, _)| w == walker)
    }

    /// **The player's prints held**, frame by frame from its trail's
    /// filling (ADR 0200's *The oldest fade out*), for the log; `None`
    /// before it filled.
    #[must_use]
    pub fn held(&self) -> Option<Held> {
        self.full.then_some(self.held)
    }

    /// The trail's whole prints a Mech and how long the oldest take to
    /// fade out (0: they go at once), for the log.
    #[must_use]
    pub fn trail(&self) -> (usize, f32) {
        if self.out > 0.0 {
            (whole(self.keep, self.tail), self.out)
        } else {
            (self.keep, 0.0)
        }
    }

    /// **A print joins `walker`'s trail** at `time`: past its whole prints
    /// the oldest whole one begins to fade out ([`TAIL`], [`OUT`]), or,
    /// under `MERCS_FOOTPRINTS_OUT=pop`, past [`KEEP`] the oldest goes.
    fn hold(&mut self, walker: Walker, print: Print, time: f64) {
        let (keep, tail, out) = (self.keep, self.tail, self.out);
        let list = self.prints.entry(walker).or_default();
        list.push_back(print);
        if out > 0.0 {
            let whole = whole(keep, tail);
            let fading = list.iter().filter(|p| p.out.is_some()).count();
            let mut over = (list.len() - fading).saturating_sub(whole);
            for p in list.iter_mut() {
                if over == 0 {
                    break;
                }
                if p.out.is_none() {
                    p.out = Some(time);
                    over -= 1;
                    self.full |= walker == Walker::Player;
                }
            }
        } else {
            while list.len() > keep {
                list.pop_front();
                self.full |= walker == Walker::Player;
            }
        }
    }

    /// **The masks made so far**, by slot: what the device is handed
    /// (`Device::set_sole_masks`).
    #[must_use]
    pub fn masks(&self) -> &[SoleMask] {
        &self.masks
    }

    /// **Where `chassis`'s leg `leg` sets its sole** as `pose` draws it on
    /// its drawn origin and heading: its mask's slot, the sole's middle
    /// (world `x`, `z`) and the way its length points; the sole made the
    /// first time from `triangles` ([`Self::plant`]). `None` where it could
    /// not be read.
    #[allow(clippy::too_many_arguments)]
    fn posed(
        &mut self,
        chassis: &str,
        remade: bool,
        leg: usize,
        pose: &Pose,
        origin: [f32; 3],
        heading_degrees: f32,
        triangles: &dyn Fn() -> Vec<(usize, [[f32; 3]; 3])>,
    ) -> Option<(u16, [f64; 2], [f32; 2])> {
        let key = (chassis.to_ascii_lowercase(), remade, leg);
        let sole = match self.soles.get(&key) {
            Some(sole) => *sole,
            None => {
                let made = make_sole(&triangles());
                let slot = (self.masks.len() < crate::hardware::craters::MASK_SLOTS)
                    .then_some(())
                    .and(made);
                let sole = slot.map(|sole| {
                    #[allow(clippy::cast_possible_truncation)]
                    let slot = self.masks.len() as u16;
                    println!(
                        "footprints: {chassis}'s {} sole{} read, {:.0} by {:.0} cm, {} of {} texels covered (slot {slot})",
                        if leg == 0 { "left" } else { "right" },
                        if remade { " (remade)" } else { "" },
                        2.0 * sole.mask.half[0] * (1.0 - MARGIN),
                        2.0 * sole.mask.half[1] * (1.0 - MARGIN),
                        sole.mask.texels.iter().filter(|&&b| b > 127).count(),
                        sole.mask.texels.len(),
                    );
                    let middle = sole.middle;
                    let part = sole.part;
                    self.masks.push(sole.mask);
                    (slot, middle, part)
                });
                self.soles.insert(key, sole);
                sole
            }
        };
        let (slot, middle, part) = sole?;
        let transform = pose.transforms.get(part)?;
        let m = middle.map(f64::from);
        let p = transform.transform_point(m);
        let q = transform.transform_point([m[0], m[1], m[2] + 100.0]);
        let (sin, cos) = f64::from(heading_degrees).to_radians().sin_cos();
        let turn = |v: [f64; 3]| [v[0] * cos + v[2] * sin, -v[0] * sin + v[2] * cos];
        let at = turn(p);
        let at = [f64::from(origin[0]) + at[0], f64::from(origin[2]) + at[1]];
        let way = turn([q[0] - p[0], 0.0, q[2] - p[2]]);
        let length = way[0].hypot(way[1]);
        #[allow(clippy::cast_possible_truncation)]
        let along = if length > 1.0 {
            [(way[0] / length) as f32, (way[1] / length) as f32]
        } else {
            [sin as f32, cos as f32]
        };
        Some((slot, at, along))
    }

    /// A print's seed: the prints pressed so far and whose.
    fn seed(&self, walker: Walker) -> u32 {
        let walker_seed = match walker {
            Walker::Player => 0x5eed,
            #[allow(clippy::cast_possible_truncation)]
            Walker::Actor(index) => index as u32,
        };
        #[allow(clippy::cast_possible_truncation)]
        let pressed = self.pressed as u32;
        pressed.wrapping_mul(0x9E37_79B9) ^ walker_seed
    }

    /// **Its look where the foot lands** (ADR 0200's *Snow and ice*): the
    /// floor's, or on a snow floor toward ice's by the steep material's
    /// share there (`under`); and that share. **On a remade sheet** under
    /// `material` (ADR 0200's *On the remade sheets*; `sheet` gives the
    /// sheet's slope where the foot stands on one, `1 - n_y`): the floor's
    /// moved toward rock's scuff by the rock the sheet draws there
    /// ([`SHEET_ROCK_DEGREES`]), that share the third; the relief ground's
    /// steep material, under the sheet, is not read. On a sheet under
    /// `floor` and `material` alike, the look by [`SHEET_LOOK`]'s gains.
    fn look_at(
        &self,
        x: f32,
        z: f32,
        height: f32,
        under: &dyn Fn(f32, f32) -> [f32; 2],
        sheet: &dyn Fn(f32, f32, f32) -> Option<f32>,
    ) -> (Look, f32, Option<f32>) {
        let floor = self.look.unwrap_or(Look {
            depth: 0.0,
            shade: 0.0,
            bend: 0.0,
        });
        // On a sheet each of the three scaled by `SHEET_LOOK` (lane
        // prints2), under `floor` and `material` alike.
        let gain = self.sheet_look.unwrap_or(SHEET_LOOK);
        let on_sheet = |look: Look| Look {
            depth: look.depth * gain.depth,
            shade: (look.shade * gain.shade).min(1.0),
            bend: look.bend * gain.bend,
        };
        if self.sheets() != Sheets::Off
            && let Some(slope) = sheet(x, z, height)
        {
            if self.sheets() == Sheets::Material
                && let Some(rock) = self.rock
            {
                let band = SHEET_ROCK_DEGREES.map(|d| 1.0 - d.to_radians().cos());
                let share = steep_share(slope, band, 0.0);
                return (on_sheet(floor.toward(rock, share)), share, Some(share));
            }
            return (on_sheet(floor), 0.0, Some(0.0));
        }
        match self.steep {
            Some(steep) => {
                let [slope, rock] = under(x, z);
                let share = steep_share(slope, steep.band, rock);
                (floor.toward(steep.look, share), share, None)
            }
            None => (floor, 0.0, None),
        }
    }

    /// **A foot came down**: `walker`'s leg `leg` planted this frame, posed
    /// by `pose` on `model` (the walk's: the archive's, or the archive's
    /// moved to the remade hinges), its drawn origin `origin` (the feet's
    /// place) and heading. Its sole is made the first time from
    /// `triangles` (the leg's foot, rest model space: the remade package's
    /// where drawn remade). `ground` is the walk's ground; `wet` says a
    /// place is under water, where none is pressed; `under` gives the
    /// relief ground's material at a place, `[slope, rock]` (`1 - n_y` of
    /// the normal its steep material is chosen by, and the variety's
    /// ridgeline rock: [`steep_share`]), read only on a snow floor; `sheet`
    /// the slope of a remade terrain sheet the foot stands on at a place and
    /// height (`1 - n_y`), `None` off one, read only where the sheets draw
    /// the prints ([`SHEETS_LEVER`]).
    #[allow(clippy::too_many_arguments)]
    pub fn plant(
        &mut self,
        walker: Walker,
        chassis: &str,
        remade: bool,
        leg: usize,
        pose: &Pose,
        origin: [f32; 3],
        heading_degrees: f32,
        time: f64,
        triangles: &dyn Fn() -> Vec<(usize, [[f32; 3]; 3])>,
        ground: &dyn Fn(f32, f32) -> f32,
        wet: &dyn Fn([f32; 3]) -> bool,
        under: &dyn Fn(f32, f32) -> [f32; 2],
        sheet: &dyn Fn(f32, f32, f32) -> Option<f32>,
    ) {
        if !self.on && !self.treads {
            return;
        }
        let Some((slot, at, along)) = self.posed(
            chassis,
            remade,
            leg,
            pose,
            origin,
            heading_degrees,
            triangles,
        ) else {
            return;
        };
        #[allow(clippy::cast_possible_truncation)]
        let (x, z) = (at[0] as f32, at[1] as f32);
        let height = ground(x, z);
        if wet([x, height, z]) {
            return;
        }
        let half = self.masks[usize::from(slot)].half;
        let seed = self.seed(walker);
        let (look, share, _) = self.look_at(x, z, height, under, sheet);
        let print = Print {
            at,
            height,
            along,
            radius: half[0].hypot(half[1]),
            mask: slot,
            seed,
            born: time,
            look,
            out: None,
            drag: [0.0, 0.0],
            id: self.pressed,
        };
        if self.treads {
            self.trodden.push(Trodden {
                at,
                along,
                half,
                time,
            });
        }
        // The foot is known; no print where the floor takes none.
        if !self.on {
            return;
        }
        self.hold(walker, print, time);
        if self.trace {
            let list = &self.prints[&walker];
            println!(
                "footprints: {chassis} {:?} leg {leg} pressed at ({:.1}, {:.1}) m, ground {:.2} m, along ({:.3}, {:.3}), heading {heading_degrees:.1} deg, t {time:.2} s, ice {share:.2}, {:.1} cm deep; its Mech holds {} ({} fading out)",
                walker,
                x / 100.0,
                z / 100.0,
                height / 100.0,
                along[0],
                along[1],
                look.depth,
                list.len(),
                list.iter().filter(|p| p.out.is_some()).count(),
            );
            // Where the sheets draw the prints, whether this one lies on a
            // remade sheet (its record's height its surface) or off one.
            if self.sheets() != Sheets::Off {
                let band = SHEET_ROCK_DEGREES.map(|d| 1.0 - d.to_radians().cos());
                println!(
                    "footprints: the print at ({:.1}, {:.1}) m {}",
                    x / 100.0,
                    z / 100.0,
                    sheet(x, z, height).map_or_else(
                        || "lies off any terrain sheet (the floor's or a structure's)".to_owned(),
                        |slope| format!(
                            "lies on a terrain sheet's surface at {:.2} m, its slope {:.1} deg, the sheet's rock {:.2} there",
                            height / 100.0,
                            (1.0 - slope).clamp(-1.0, 1.0).acos().to_degrees(),
                            steep_share(slope, band, 0.0)
                        )
                    )
                );
            }
            if let Some(steep) = self.steep.filter(|_| !self.surveyed) {
                self.surveyed = true;
                survey(x, z, steep.band, under);
            }
        }
        self.pressed += 1;
        // The cost run's instrument: at the player's first print, `stress`
        // more of its sole on a grid ahead of it, 2 m apart across and
        // 2.5 m along from 6 m out, kept whatever the cap.
        if walker == Walker::Player && self.stress > 0 && !self.stressed {
            self.stressed = true;
            let (sin, cos) = f64::from(heading_degrees).to_radians().sin_cos();
            let (fwd, right) = ([sin, cos], [cos, -sin]);
            let mut grid = VecDeque::with_capacity(self.stress);
            for k in 0..self.stress {
                let (row, column) = ((k / 8) as f64, (k % 8) as f64 - 3.5);
                let ahead = 600.0 + 250.0 * row;
                let at = [
                    f64::from(origin[0]) + fwd[0] * ahead + right[0] * 200.0 * column,
                    f64::from(origin[2]) + fwd[1] * ahead + right[1] * 200.0 * column,
                ];
                #[allow(clippy::cast_possible_truncation)]
                let height = ground(at[0] as f32, at[1] as f32);
                grid.push_back(Print {
                    at,
                    height,
                    seed: print.seed ^ (k as u32).wrapping_mul(0x85eb_ca6b),
                    ..print
                });
            }
            println!(
                "footprints: {} stress prints pressed on a grid ahead of the player ({STRESS_LEVER})",
                grid.len()
            );
            self.prints.insert(Walker::Actor(usize::MAX), grid);
        }
    }

    /// Whether the feet that come down are kept for the foliage, which
    /// lies flat under them: so a foot is followed with the prints off.
    #[must_use]
    pub fn treads(&self) -> bool {
        self.treads
    }

    /// The feet that came down since this was last asked, oldest first.
    pub fn take_trodden(&mut self) -> Vec<Trodden> {
        std::mem::take(&mut self.trodden)
    }

    /// **A foot the skate drags** (ADR 0200's *Scrapes*): `walker`'s leg
    /// `leg` held down while its walk skates this frame, posed as
    /// [`Self::plant`] takes it. Its scrape goes on from where it was last
    /// read: the piece being lengthened swept from where it began to the
    /// sole's middle now; past [`PIECE`], a new piece begun there. Under
    /// water none, and the scrape ends.
    #[allow(clippy::too_many_arguments)]
    pub fn drag(
        &mut self,
        walker: Walker,
        chassis: &str,
        remade: bool,
        leg: usize,
        pose: &Pose,
        origin: [f32; 3],
        heading_degrees: f32,
        time: f64,
        triangles: &dyn Fn() -> Vec<(usize, [[f32; 3]; 3])>,
        ground: &dyn Fn(f32, f32) -> f32,
        wet: &dyn Fn([f32; 3]) -> bool,
        under: &dyn Fn(f32, f32) -> [f32; 2],
        sheet: &dyn Fn(f32, f32, f32) -> Option<f32>,
    ) {
        if !self.scrapes() {
            return;
        }
        let Some((slot, at, along)) = self.posed(
            chassis,
            remade,
            leg,
            pose,
            origin,
            heading_degrees,
            triangles,
        ) else {
            self.lift(walker, leg);
            return;
        };
        #[allow(clippy::cast_possible_truncation)]
        let (x, z) = (at[0] as f32, at[1] as f32);
        if wet([x, ground(x, z), z]) {
            self.lift(walker, leg);
            return;
        }
        let half = self.masks[usize::from(slot)].half;
        let corner = half[0].hypot(half[1]);
        let key = (walker, leg);
        let going = self
            .dragged
            .get(&key)
            .copied()
            .filter(|d| time - d.read <= SCRAPE_GAP);
        let Some(mut dragged) = going else {
            if let Some(gone) = self.dragged.remove(&key) {
                self.finish(walker, &gone);
                self.ended(walker, leg, gone);
            }
            let piece = self.piece(walker, slot, at, along, corner, time, ground, under, sheet);
            self.dragged.insert(
                key,
                Dragged {
                    piece,
                    from: at,
                    along,
                    read: time,
                    pieces: 1,
                    done: 0.0,
                    length: 0.0,
                    began: time,
                    drawn: 0.0,
                    at,
                    corner,
                },
            );
            if self.trace {
                println!(
                    "footprints: {chassis} {walker:?} leg {leg} scrape began at ({:.1}, {:.1}) m, t {time:.2} s",
                    x / 100.0,
                    z / 100.0
                );
            }
            return;
        };
        let way = [at[0] - dragged.from[0], at[1] - dragged.from[1]];
        let length = way[0].hypot(way[1]);
        dragged.read = time;
        dragged.length = dragged.done + length;
        dragged.at = at;
        if length - dragged.drawn < SCRAPE_STRIDE && length < f64::from(PIECE) {
            self.dragged.insert(key, dragged);
            return;
        }
        dragged.drawn = length;
        // The piece swept from where it began to here, in its sole's axes.
        let middle = [
            dragged.from[0] + way[0] * 0.5,
            dragged.from[1] + way[1] * 0.5,
        ];
        let a = dragged.along.map(f64::from);
        #[allow(clippy::cast_possible_truncation)]
        let swept = [
            ((way[0] * a[1] - way[1] * a[0]) * 0.5) as f32,
            ((way[0] * a[0] + way[1] * a[1]) * 0.5) as f32,
        ];
        #[allow(clippy::cast_possible_truncation)]
        let height = ground(middle[0] as f32, middle[1] as f32);
        let found = self
            .prints
            .get_mut(&walker)
            .and_then(|list| list.iter_mut().rev().find(|p| p.id == dragged.piece));
        // Past the longest piece, or its piece gone (faded out, a long
        // skate's tail), a new piece begins here.
        let begin = match found {
            Some(p) => {
                p.at = middle;
                p.drag = swept;
                #[allow(clippy::cast_possible_truncation)]
                let reach = corner + (length * 0.5) as f32;
                p.radius = reach;
                p.height = height;
                length >= f64::from(PIECE)
            }
            None => true,
        };
        if begin {
            dragged.piece = self.piece(walker, slot, at, along, corner, time, ground, under, sheet);
            dragged.from = at;
            dragged.along = along;
            dragged.pieces += 1;
            dragged.done = dragged.length;
            dragged.drawn = 0.0;
        }
        self.dragged.insert(key, dragged);
    }

    /// **The piece being lengthened drawn to where the sole is now**, its
    /// last stride ([`SCRAPE_STRIDE`]) as the scrape ends.
    fn finish(&mut self, walker: Walker, dragged: &Dragged) {
        let way = [
            dragged.at[0] - dragged.from[0],
            dragged.at[1] - dragged.from[1],
        ];
        let length = way[0].hypot(way[1]);
        if length <= dragged.drawn {
            return;
        }
        let a = dragged.along.map(f64::from);
        #[allow(clippy::cast_possible_truncation)]
        let swept = [
            ((way[0] * a[1] - way[1] * a[0]) * 0.5) as f32,
            ((way[0] * a[0] + way[1] * a[1]) * 0.5) as f32,
        ];
        if let Some(p) = self
            .prints
            .get_mut(&walker)
            .and_then(|list| list.iter_mut().rev().find(|p| p.id == dragged.piece))
        {
            p.at = [
                dragged.from[0] + way[0] * 0.5,
                dragged.from[1] + way[1] * 0.5,
            ];
            p.drag = swept;
            #[allow(clippy::cast_possible_truncation)]
            let reach = dragged.corner + (length * 0.5) as f32;
            p.radius = reach;
        }
    }

    /// **A foot no longer dragged**: `walker`'s leg `leg` lifted or its
    /// walk no longer skating; its scrape ends where it was last read.
    pub fn lift(&mut self, walker: Walker, leg: usize) {
        if let Some(gone) = self.dragged.remove(&(walker, leg)) {
            self.finish(walker, &gone);
            self.ended(walker, leg, gone);
        }
    }

    /// The trace's line for a scrape ended.
    fn ended(&self, walker: Walker, leg: usize, gone: Dragged) {
        if !self.trace {
            return;
        }
        let (held, fading) = self.prints.get(&walker).map_or((0, 0), |list| {
            (list.len(), list.iter().filter(|p| p.out.is_some()).count())
        });
        println!(
            "footprints: {walker:?} leg {leg} scrape ended: {} pieces, {:.1} m in {:.2} s from t {:.2} s; its Mech holds {held} ({fading} fading out)",
            gone.pieces,
            gone.length / 100.0,
            gone.read - gone.began,
            gone.began
        );
    }

    /// **A scrape's new piece** at `at`, its sole's way `along`: pressed
    /// as a print is (its look by the floor where it begins), one of
    /// `walker`'s prints; its number.
    #[allow(clippy::too_many_arguments)]
    fn piece(
        &mut self,
        walker: Walker,
        slot: u16,
        at: [f64; 2],
        along: [f32; 2],
        corner: f32,
        time: f64,
        ground: &dyn Fn(f32, f32) -> f32,
        under: &dyn Fn(f32, f32) -> [f32; 2],
        sheet: &dyn Fn(f32, f32, f32) -> Option<f32>,
    ) -> u64 {
        #[allow(clippy::cast_possible_truncation)]
        let (x, z) = (at[0] as f32, at[1] as f32);
        let height = ground(x, z);
        let (look, _, _) = self.look_at(x, z, height, under, sheet);
        let id = self.pressed;
        let print = Print {
            at,
            height,
            along,
            radius: corner,
            mask: slot,
            seed: self.seed(walker),
            born: time,
            look,
            out: None,
            drag: [0.0, 0.0],
            id,
        };
        self.hold(walker, print, time);
        self.pressed += 1;
        self.pieces += 1;
        id
    }

    /// **The prints as drawn at `time`** (seconds of simulation): each its
    /// look scaled by how much of it is left, in [`FADE_STEPS`] steps, and
    /// a print fading out ([`TAIL`]) by how much of that is left, in
    /// [`OUT_STEPS`]; those faded wholly go.
    pub fn fade_to(&mut self, time: f64) {
        self.drawn.clear();
        if self.look.is_none() || !self.on {
            return;
        }
        let fade = f64::from(self.fade);
        let out = f64::from(self.out);
        let steps = self.out_steps.max(1.0);
        let mut borns = Vec::new();
        for (walker, list) in &mut self.prints {
            list.retain(|p| time - p.born < fade && p.out.is_none_or(|o| time - o < out));
            if *walker == Walker::Player && self.full {
                self.held.frames += 1;
                self.held.prints += list.len() as u64;
                self.held.fading += list.iter().filter(|p| p.out.is_some()).count() as u64;
                self.held.most = self.held.most.max(list.len());
            }
            for p in list.iter() {
                #[allow(clippy::cast_possible_truncation)]
                let left = (1.0 - ((time - p.born).max(0.0) / fade)) as f32;
                let mut left = (left * FADE_STEPS).ceil() / FADE_STEPS;
                if let Some(o) = p.out {
                    #[allow(clippy::cast_possible_truncation)]
                    let going = (1.0 - ((time - o).max(0.0) / out)) as f32;
                    left *= (going * steps).ceil() / steps;
                }
                if left <= 0.0 {
                    continue;
                }
                let look = p.look;
                self.drawn.push(TerrainCrater {
                    at: p.at,
                    height: p.height,
                    radius: p.radius,
                    depth: look.depth * left,
                    seed: p.seed,
                    scorch: 0.0,
                    bend: look.bend,
                    cavity: look.shade * left,
                    dirt: 0.0,
                    print: Some(SolePrint {
                        mask: p.mask,
                        along: p.along,
                        drag: p.drag,
                    }),
                });
                borns.push(p.born);
            }
        }
        // **Past the buffer's prints, the newest first** (ADR 0200's *Snow
        // and ice*): with 96 a Mech more than ten walking Mechs' trails
        // pass `PRINTS_MOST`, and the words keep the first records listed
        // (`craters::pack`), so the oldest prints go, whoever's they are,
        // rather than a whole Mech's in the map's order. Under it the order
        // is as before.
        if self.drawn.len() > crate::hardware::craters::PRINTS_MOST {
            let mut order: Vec<usize> = (0..self.drawn.len()).collect();
            order.sort_by(|&a, &b| borns[b].total_cmp(&borns[a]));
            self.drawn = order.into_iter().map(|k| self.drawn[k]).collect();
        }
    }

    /// **The craters and the prints together**, as the relief ground draws
    /// them: the craters first, so the buffer's cap leaves them all.
    #[must_use]
    pub fn with_craters<'a>(&'a self, craters: &'a [TerrainCrater]) -> Cow<'a, [TerrainCrater]> {
        if self.drawn.is_empty() {
            Cow::Borrowed(craters)
        } else if craters.is_empty() {
            Cow::Borrowed(&self.drawn)
        } else {
            Cow::Owned(craters.iter().chain(&self.drawn).copied().collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box's twelve triangles, `[x0, y0, z0]` to `[x1, y1, z1]`.
    fn cuboid(part: usize, lo: [f32; 3], hi: [f32; 3]) -> Vec<(usize, [[f32; 3]; 3])> {
        let c = |i: usize| {
            [
                if i & 1 == 0 { lo[0] } else { hi[0] },
                if i & 2 == 0 { lo[1] } else { hi[1] },
                if i & 4 == 0 { lo[2] } else { hi[2] },
            ]
        };
        let faces = [
            [0, 1, 3, 2],
            [4, 6, 7, 5],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
        ];
        faces
            .iter()
            .flat_map(|f| {
                [
                    (part, [c(f[0]), c(f[1]), c(f[2])]),
                    (part, [c(f[0]), c(f[2]), c(f[3])]),
                ]
            })
            .collect()
    }

    /// **A slab's sole is a rectangle**, as long and as wide as the slab,
    /// whole in the middle and bare in the margin; the ankle above the
    /// band leaves nothing.
    #[test]
    fn a_slab_reads_as_its_rectangle() {
        let mut feet = cuboid(4, [-60.0, 0.0, -150.0], [60.0, 40.0, 150.0]);
        // The ankle's post: higher than the band, narrower; not the sole.
        feet.extend(cuboid(3, [-20.0, 45.0, -20.0], [20.0, 200.0, 20.0]));
        let sole = make_sole(&feet).expect("a sole");
        assert_eq!(sole.part, 4);
        assert!((sole.mask.half[0] * (1.0 - MARGIN) - 150.0).abs() < 0.01);
        assert!((sole.mask.half[1] * (1.0 - MARGIN) - 60.0).abs() < 0.01);
        assert_eq!(sole.middle, [0.0, 0.0, 0.0]);
        let s = SOLE_MASK_SIDE;
        assert_eq!(sole.mask.texels[(s / 2) * s + s / 2], 255);
        assert_eq!(sole.mask.texels[0], 0);
        // The covered share is the slab's over the mask's.
        let covered: f32 = sole.mask.texels.iter().map(|&b| f32::from(b) / 255.0).sum();
        let share = covered / (s * s) as f32;
        let expected = (1.0 - MARGIN) * (1.0 - MARGIN);
        assert!((share - expected).abs() < 0.01, "{share} {expected}");
    }

    /// **A seam between a foot's parts is closed**: a toe and a heel 3 cm
    /// apart (the Atlas's sole has such a sliver) read as one sole, whole
    /// across the seam's row.
    #[test]
    fn a_seam_between_parts_is_closed() {
        let mut feet = cuboid(4, [-60.0, 0.0, 0.0], [60.0, 30.0, 150.0]);
        feet.extend(cuboid(5, [-60.0, 0.0, -150.0], [60.0, 30.0, -3.0]));
        let sole = make_sole(&feet).expect("a sole");
        let s = SOLE_MASK_SIDE;
        let j = s / 2;
        let row: Vec<u8> = (s / 2 - 8..s / 2 + 8)
            .map(|i| sole.mask.texels[j * s + i])
            .collect();
        let column: Vec<u8> = (s / 2 - 4..s / 2 + 4)
            .map(|j| sole.mask.texels[j * s + s / 2])
            .collect();
        assert!(
            row.iter().chain(&column).all(|&b| b > 200),
            "{row:?} {column:?}"
        );
    }

    /// **A bird foot reads as its toes**: three toes forward and a spur
    /// behind leave the texels between them bare, and the rows run along
    /// the foot (the long toe toward the last rows).
    #[test]
    fn a_bird_foot_reads_as_its_toes() {
        let mut feet = Vec::new();
        // The middle toe, long, forward (+z).
        feet.extend(cuboid(7, [-15.0, 0.0, 0.0], [15.0, 20.0, 200.0]));
        // Two side toes splayed (as boxes off to each side).
        feet.extend(cuboid(7, [-120.0, 0.0, 40.0], [-90.0, 20.0, 160.0]));
        feet.extend(cuboid(7, [90.0, 0.0, 40.0], [120.0, 20.0, 160.0]));
        // The spur behind.
        feet.extend(cuboid(8, [-12.0, 0.0, -80.0], [12.0, 20.0, 0.0]));
        let sole = make_sole(&feet).expect("a sole");
        assert_eq!(sole.part, 7);
        let s = SOLE_MASK_SIDE;
        let at = |x: f32, z: f32| {
            let half = sole.mask.half;
            let i = ((x - sole.middle[0]) / half[1] * 0.5 + 0.5) * s as f32;
            let j = ((z - sole.middle[2]) / half[0] * 0.5 + 0.5) * s as f32;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let k = (j as usize).min(s - 1) * s + (i as usize).min(s - 1);
            sole.mask.texels[k]
        };
        assert_eq!(at(0.0, 150.0), 255, "the middle toe");
        assert_eq!(at(-105.0, 100.0), 255, "a side toe");
        assert_eq!(at(0.0, -60.0), 255, "the spur");
        assert_eq!(at(-50.0, 100.0), 0, "between the toes");
        assert_eq!(at(60.0, -50.0), 0, "beside the spur");
    }

    /// **Where a print lies and which way it points**: the sole's middle
    /// carried by its part's pose and the Mech's heading onto the drawn
    /// origin; a Mech facing `+x` (90 degrees) points its print along `+x`.
    #[test]
    fn a_print_lies_under_its_posed_foot() {
        let mut prints = Footprints {
            on: true,
            look: look_of(Some("snow")),
            keep: 2,
            fade: 60.0,
            ..Footprints::default()
        };
        let feet = cuboid(0, [-60.0, 0.0, 0.0], [60.0, 30.0, 300.0]);
        let pose = Pose {
            transforms: vec![mercs_formats::bwd_scene::Matrix4::IDENTITY],
        };
        for k in 0..3 {
            prints.plant(
                Walker::Actor(5),
                "atlas",
                false,
                0,
                &pose,
                [1_000.0, 0.0, 2_000.0 + 10.0 * k as f32],
                90.0,
                f64::from(k),
                &|| feet.clone(),
                &|_, _| 12.0,
                &|_| false,
                &|_, _| [0.0, 0.0],
                &|_, _, _| None,
            );
        }
        prints.fade_to(2.0);
        // The newest two kept.
        assert_eq!(prints.drawn.len(), 2);
        let p = prints.drawn[1];
        // The sole's middle is 150 along the model's +z: along +x here.
        assert!((p.at[0] - 1_150.0).abs() < 0.01, "{:?}", p.at);
        assert!((p.at[1] - 2_020.0).abs() < 0.01, "{:?}", p.at);
        assert_eq!(p.height, 12.0);
        let along = p.print.expect("a print").along;
        assert!(
            (along[0] - 1.0).abs() < 1e-5 && along[1].abs() < 1e-5,
            "{along:?}"
        );
        // Faded by a step: a second of sixty is in the first of six steps.
        let deep = look_of(Some("snow")).expect("snow's look").depth;
        assert!((p.depth - deep).abs() < 1e-4, "{}", p.depth);
        prints.fade_to(32.0);
        // Thirty seconds of sixty: half left, the third of six steps.
        assert!((prints.drawn[1].depth - deep * 3.0 / 6.0).abs() < 1e-4);
        prints.fade_to(100.0);
        assert!(prints.drawn.is_empty());
        // One mask made, for both of its prints.
        assert_eq!(prints.masks().len(), 1);
    }

    /// **The soles' sheet** (ADR 0200: look at the shapes before using
    /// them): each chassis named in `FOOTPRINTS_CHASSIS` (a comma list, a
    /// dozen by default), its left and right soles from the archive's model
    /// and, where it has a package, the remade one's, drawn at one scale (a
    /// pixel 2 cm, a tile 6 m) into `FOOTPRINTS_SHEET` (a PNG path; unset,
    /// `soles-sheet.png` under `MERCS_RENDER_OUT`, the archive suite's
    /// render folder): the sole white, the ridge about it orange, the mask's
    /// bounds grey, the toe upward. Prints each sole's size.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ and FOOTPRINTS_SHEET or MERCS_RENDER_OUT"]
    fn the_soles_sheet() {
        use mercs_campaign::ruleset::{MechGait, MechModels};
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let out = std::env::var("FOOTPRINTS_SHEET")
            .or_else(|_| {
                std::env::var("MERCS_RENDER_OUT").map(|folder| {
                    std::path::Path::new(&folder)
                        .join("soles-sheet.png")
                        .to_string_lossy()
                        .into_owned()
                })
            })
            .expect("FOOTPRINTS_SHEET or MERCS_RENDER_OUT names where the sheet goes");
        let names = std::env::var("FOOTPRINTS_CHASSIS").unwrap_or_else(|_| {
            "catapult,atlas,crab,timbrwlf,commando,isjenner,maddog,kitfox,centurion,panther,awesome,stalker,raven,urbanMec".to_owned()
        });
        let bytes = std::fs::read(&path).expect("the archive");
        const TILE: u32 = 300;
        const CM: f32 = 2.0;
        let mut tiles: Vec<(String, Vec<Option<SoleMask>>)> = Vec::new();
        for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let mut row = Vec::new();
            let mut row_chassis = None;
            for remade in [false, true] {
                let mut ruleset = crate::campaign::resolved_ruleset(None);
                ruleset.presentation.mech_gait = MechGait::Planted;
                ruleset.presentation.mech_models = if remade {
                    MechModels::Remade
                } else {
                    MechModels::Archive
                };
                crate::campaign::pin_ruleset(Some(ruleset));
                let built = crate::build_mission(
                    &bytes,
                    &path,
                    &["bet1scn1".to_owned()],
                    Some(name.to_owned()),
                    None,
                    crate::audio::SoundHost::null(&bytes),
                );
                crate::campaign::pin_ruleset(None);
                let Some(crate::MissionBuild { mut client, .. }) = built else {
                    panic!("bet1scn1 with {name} should build")
                };
                let chassis = client.player_chassis.clone();
                if tiles.iter().any(|(seen, _)| *seen == chassis) {
                    println!("{name}: flown as {chassis}, already drawn");
                    break;
                }
                row_chassis = Some(chassis.clone());
                let drawn = client
                    .remade
                    .as_ref()
                    .is_some_and(|mission| mission.draws(&chassis));
                if remade && !drawn {
                    continue;
                }
                let (Some(model), Some(animation)) = (
                    client.models.get(&chassis).cloned(),
                    client.animations.get(&chassis).cloned(),
                ) else {
                    println!("{name}: no model or cycle");
                    continue;
                };
                let hinges = client
                    .remade
                    .as_ref()
                    .filter(|_| remade)
                    .and_then(|mission| mission.gait_hinges(&chassis));
                let gait = client
                    .remade
                    .as_ref()
                    .filter(|_| remade)
                    .and_then(|mission| mission.gait_settings(&chassis));
                let Some(rig) = client
                    .mech_gaits
                    .rig(&chassis, &model, &animation, hinges, gait)
                else {
                    println!("{name}: no rig");
                    continue;
                };
                for leg in 0..2 {
                    let below = &rig.rig.legs[leg].below_knee;
                    let triangles = client
                        .remade
                        .as_ref()
                        .filter(|_| remade)
                        .and_then(|mission| mission.foot_triangles(&chassis, below))
                        .unwrap_or_else(|| archive_triangles(rig.model(&model), &rig.rig, leg));
                    let sole = make_sole(&triangles);
                    match &sole {
                        Some(sole) => println!(
                            "{chassis}{} leg {leg}: {:.0} by {:.0} cm, part {} ({}), {} triangles below the knee",
                            if remade { " remade" } else { "" },
                            2.0 * sole.mask.half[0] * (1.0 - MARGIN),
                            2.0 * sole.mask.half[1] * (1.0 - MARGIN),
                            sole.part,
                            model.part_names.get(sole.part).map_or("?", String::as_str),
                            triangles.len()
                        ),
                        None => println!(
                            "{chassis}{} leg {leg}: no sole",
                            if remade { " remade" } else { "" }
                        ),
                    }
                    row.push(sole.map(|s| s.mask));
                }
            }
            if !row.is_empty() {
                tiles.push((row_chassis.unwrap_or_else(|| name.to_owned()), row));
            }
        }
        let columns = tiles.iter().map(|(_, r)| r.len()).max().unwrap_or(1) as u32;
        let mut sheet = image::RgbaImage::from_pixel(
            columns * TILE,
            tiles.len() as u32 * TILE,
            image::Rgba([24, 24, 28, 255]),
        );
        let side = SOLE_MASK_SIDE as f32;
        for (r, (_, row)) in tiles.iter().enumerate() {
            for (c, mask) in row.iter().enumerate() {
                let Some(mask) = mask else { continue };
                let profile = crate::hardware::craters::profile(&mask.texels);
                let (x0, y0) = (c as u32 * TILE, r as u32 * TILE);
                for py in 0..TILE {
                    for px in 0..TILE {
                        // World from the tile's middle, the toe up.
                        let wx = (px as f32 - TILE as f32 * 0.5) * CM;
                        let wz = (TILE as f32 * 0.5 - py as f32) * CM;
                        let i = (wx / mask.half[1] * 0.5 + 0.5) * side;
                        let j = (wz / mask.half[0] * 0.5 + 0.5) * side;
                        let colour = if i < 0.0 || j < 0.0 || i >= side || j >= side {
                            continue;
                        } else {
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            let s = profile[j as usize * SOLE_MASK_SIDE + i as usize];
                            if s > 0.0 {
                                let v = (60.0 + 195.0 * s) as u8;
                                [v, v, v]
                            } else if s < -0.01 {
                                let v = (-s / crate::hardware::craters::PRINT_RIM * 255.0) as u8;
                                [v, v / 2, 0]
                            } else {
                                [48, 48, 56]
                            }
                        };
                        sheet.put_pixel(
                            x0 + px,
                            y0 + py,
                            image::Rgba([colour[0], colour[1], colour[2], 255]),
                        );
                    }
                }
            }
        }
        if let Some(folder) = std::path::Path::new(&out).parent() {
            std::fs::create_dir_all(folder).expect("the sheet's folder");
        }
        sheet.save(&out).expect("the sheet written");
        let rows: Vec<&str> = tiles.iter().map(|(c, _)| c.as_str()).collect();
        println!(
            "the soles' sheet: {out} ({} rows: {})",
            tiles.len(),
            rows.join(", ")
        );
    }

    /// **The floors**: a paved floor takes none, snow the deepest; and the
    /// control: off, or Classic's look, presses nothing.
    #[test]
    fn the_floor_decides_the_print() {
        assert!(look_of(Some("flat")).is_none());
        let depth = |c| look_of(Some(c)).expect("a look").depth;
        assert!(depth("snow") > depth("sand"));
        assert!(depth("sand") > depth("dirt"));
        assert!(depth("dirt") > depth("grass"));
        assert!(depth("grass") > depth("rock"));
        let mut off = Footprints::new(false, "iva1scn1");
        assert!(!off.on());
        let pose = Pose { transforms: vec![] };
        off.plant(
            Walker::Player,
            "atlas",
            false,
            0,
            &pose,
            [0.0; 3],
            0.0,
            0.0,
            &Vec::new,
            &|_, _| 0.0,
            &|_| false,
            &|_, _| [0.0, 0.0],
            &|_, _, _| None,
        );
        off.fade_to(1.0);
        assert_eq!(off.pressed(), 0);
        assert!(off.with_craters(&[]).is_empty());
    }

    /// **Snow deeper, ice a scuff, every other floor as it was** (ADR
    /// 0200's *Snow and ice*): the table's rows pinned as checklist 22 flew
    /// them but snow's, 1.5 times; ice rock's; and every scene of G1's
    /// table that is not snow takes the look it took before
    /// (`mercs_dressing::scatter::floor_class`'s class), with no steep
    /// material read as ice.
    #[test]
    fn snow_is_deeper_ice_a_scuff_and_the_other_floors_unchanged() {
        let row = |c: Option<&str>| look_of(c).map(|l| (l.depth, l.shade, l.bend));
        assert_eq!(row(Some("snow")), Some((1.5 * SNOW_BEFORE, 0.2, 1.0)));
        assert_eq!(row(Some("sand")), Some((8.0, 0.2, 1.8)));
        assert_eq!(row(Some("grass")), Some((5.0, 0.3, 2.0)));
        assert_eq!(row(Some("rock")), Some((1.5, 0.12, 1.5)));
        assert_eq!(row(Some("dirt")), Some((7.0, 0.28, 2.5)));
        assert_eq!(row(None), Some((7.0, 0.28, 2.5)));
        assert_eq!(row(Some("flat")), None);
        assert_eq!(row(Some(ICE)), row(Some("rock")));
        let (mut snow, mut others, mut ice) = (Vec::new(), 0, Vec::new());
        for (scene, class) in mercs_dressing::scatter::floor_rows() {
            let prints = Footprints::new(true, scene);
            let (word, _) = floor_of(scene).expect("a floor row");
            if word == ICE {
                // A floor of ice is ice's look throughout.
                ice.push(scene);
                assert!(prints.steep.is_none(), "{scene}");
                let scuff = look_of(Some("rock")).map(|l| Look {
                    depth: l.depth * SUBTLER.depth,
                    shade: (l.shade * SUBTLER.shade).min(1.0),
                    bend: l.bend * SUBTLER.bend,
                });
                assert_eq!(prints.look, scuff, "{scene}");
            } else if class == "snow" {
                snow.push(scene);
                assert!(prints.steep.is_some(), "{scene}");
                let s = prints.steep.expect("ice");
                assert_eq!(s.look, Footprints::new(true, "spa1scn1").look.expect("ice"));
            } else {
                others += 1;
                assert!(prints.steep.is_none(), "{scene}");
                // The class its image is drawn as, for the prints
                // (`DRAWN_AS`: sol5scn1's and sol6scn1's `MCC1ROCK`, sand).
                let (_, image) = floor_of(scene).expect("a floor row");
                let class = drawn_as(image).unwrap_or(class);
                let before = look_of(Some(class)).map(|l| Look {
                    depth: l.depth * SUBTLER.depth,
                    shade: (l.shade * SUBTLER.shade).min(1.0),
                    bend: l.bend * SUBTLER.bend,
                });
                assert_eq!(prints.look, before, "{scene} ({class})");
            }
        }
        // The census (ADR 0200's *Snow and ice*): Ivanovo's five, fre5 and
        // their planets on `IVA1GROU`; one floor of ice, the station's.
        assert_eq!(ice, ["spa1scn1"]);
        assert_eq!(
            snow,
            [
                "fre5scn1",
                "iva1scn1",
                "iva2scn1",
                "iva3scn1",
                "iva4scn1",
                "iva5scn1",
                "random:iva1plt1",
                "random:iva2plt1",
                "random:iva3plt1",
                "random:iva4plt1",
                "random:iva5plt1",
            ]
        );
        assert!(others > 50, "{others}");
    }

    /// **A snow floor's print by the ground where the foot lands**: snow's
    /// on the open snow, ice's where the steep material is whole (past the
    /// band, or the variety's ridgeline rock), between on the band.
    #[test]
    fn a_snow_print_reads_the_ice_under_the_foot() {
        let mut prints = Footprints::new(true, "iva1scn1");
        let steep = prints.steep.expect("iva1's steep material");
        let snow = prints.look.expect("snow");
        assert!((snow.depth - 1.5 * SNOW_BEFORE * SUBTLER.depth).abs() < 1e-4);
        assert!((steep.look.depth - 1.5 * SUBTLER.depth).abs() < 1e-4);
        // The relief ground's band (T5's default, 5 to 12 degrees).
        let slope = |d: f32| 1.0 - d.to_radians().cos();
        assert!(
            (steep.band[0] - slope(5.0)).abs() < 1e-6,
            "{:?}",
            steep.band
        );
        assert!(
            (steep.band[1] - slope(12.0)).abs() < 1e-6,
            "{:?}",
            steep.band
        );
        assert_eq!(steep_share(slope(2.0), steep.band, 0.0), 0.0);
        assert_eq!(steep_share(slope(20.0), steep.band, 0.0), 1.0);
        assert_eq!(steep_share(slope(2.0), steep.band, 0.75), 0.75);
        let mid = steep_share(slope(8.5), steep.band, 0.0);
        assert!(mid > 0.3 && mid < 0.7, "{mid}");
        let feet = cuboid(0, [-60.0, 0.0, 0.0], [60.0, 30.0, 300.0]);
        let pose = Pose {
            transforms: vec![mercs_formats::bwd_scene::Matrix4::IDENTITY],
        };
        // Three prints: on snow, on ice, on the band's middle.
        let ground = [slope(1.0), slope(30.0), slope(8.5)];
        for (k, &s) in ground.iter().enumerate() {
            prints.plant(
                Walker::Player,
                "atlas",
                false,
                0,
                &pose,
                [0.0, 0.0, 1_000.0 * k as f32],
                0.0,
                k as f64,
                &|| feet.clone(),
                &|_, _| 0.0,
                &|_| false,
                &|_, _| [s, 0.0],
                &|_, _, _| None,
            );
        }
        prints.fade_to(3.0);
        let depths: Vec<f32> = prints.drawn.iter().map(|p| p.depth).collect();
        assert_eq!(depths.len(), 3);
        assert!((depths[0] - snow.depth).abs() < 1e-4, "{depths:?}");
        assert!((depths[1] - steep.look.depth).abs() < 1e-4, "{depths:?}");
        assert!(depths[2] < depths[0] && depths[2] > depths[1], "{depths:?}");
        // Another floor never reads it: sig2's dirt on its own steep rock.
        let mut dirt = Footprints::new(true, "sig2scn1");
        assert!(dirt.steep.is_none());
        dirt.plant(
            Walker::Player,
            "atlas",
            false,
            0,
            &pose,
            [0.0; 3],
            0.0,
            0.0,
            &|| feet.clone(),
            &|_, _| 0.0,
            &|_| false,
            &|_, _| panic!("read only on a snow floor"),
            &|_, _, _| None,
        );
        dirt.fade_to(0.5);
        assert_eq!(dirt.drawn[0].depth, dirt.look.expect("dirt").depth);
    }

    /// **gra's floor takes a firm print, more than rock's scuff** (the
    /// owner, 2026-12-06: "a little bit more than just a scuff"): `FIRM`'s
    /// depth lies between rock's and dirt's, its shade and bend past
    /// rock's (at or past dirt's: the edges that make the sole read);
    /// gra1scn1 to gra5scn1 press it on the floor and on a sheet's gentle
    /// ground (by the sheet's gains), and a sheet's steep rock still takes
    /// rock's scuff by the band; `MERCS_FOOTPRINTS_FLOOR=rock` names the
    /// scuff (the before) for a flight.
    #[test]
    fn gra_takes_a_firm_print_more_than_a_scuff() {
        let row = |c: &str| look_of(Some(c)).map(|l| (l.depth, l.shade, l.bend));
        assert_eq!(row(FIRM), Some((3.5, 0.3, 3.5)));
        let (firm, rock, dirt) = (
            look_of(Some(FIRM)).expect("firm"),
            look_of(Some("rock")).expect("rock"),
            look_of(Some("dirt")).expect("dirt"),
        );
        assert!(rock.depth < firm.depth && firm.depth < dirt.depth);
        assert!(firm.shade > rock.shade && firm.bend > rock.bend);
        assert_eq!(floor_word(Some(" Firm ")), Some(FIRM));
        assert_eq!(floor_word(Some("rock")), Some("rock"));
        let drawn = |l: Look| Look {
            depth: l.depth * SUBTLER.depth,
            shade: (l.shade * SUBTLER.shade).min(1.0),
            bend: l.bend * SUBTLER.bend,
        };
        for scene in ["gra1scn1", "gra2scn1", "gra3scn1", "gra4scn1", "gra5scn1"] {
            assert_eq!(floor_of(scene).map(|f| f.1), Some("GRA1GRO1"), "{scene}");
            let prints = Footprints::new(true, scene);
            assert_eq!(prints.look, Some(drawn(firm)), "{scene}");
            assert!(prints.steep.is_none(), "{scene}");
            // On a sheet: gentle ground the firm print by the gains, steep
            // rock (past the band) rock's scuff by the same gains.
            let slope = |d: f32| 1.0 - d.to_radians().cos();
            let gain = |l: Look| Look {
                depth: l.depth * SHEET_LOOK.depth,
                shade: (l.shade * SHEET_LOOK.shade).min(1.0),
                bend: l.bend * SHEET_LOOK.bend,
            };
            for (degrees, want) in [(10.0, drawn(firm)), (50.0, drawn(rock))] {
                let (look, ..) = prints.look_at(0.0, 0.0, 0.0, &|_, _| [0.0, 0.0], &|_, _, _| {
                    Some(slope(degrees))
                });
                let want = gain(want);
                assert!(
                    (look.depth - want.depth).abs() < 1e-5
                        && (look.shade - want.shade).abs() < 1e-5
                        && (look.bend - want.bend).abs() < 1e-5,
                    "{scene} at {degrees} degrees: {look:?} against {want:?}"
                );
            }
        }
    }

    /// **The lever on the remade sheets** (ADR 0200's *On the remade
    /// sheets*): its words, off unless the prints are drawn at all (Classic,
    /// `MERCS_FOOTPRINTS=off`); `off` and `floor` press a print on a sheet
    /// as on the floor, the sheet never read; `material` moves it toward
    /// rock's scuff by the sheet's slope over the mountains' band, and a
    /// print off any sheet keeps the floor's (and on a snow floor the ice's
    /// reading, as before).
    #[test]
    fn a_print_on_a_sheet_takes_the_lever_s_look() {
        assert_eq!(SHEETS, Sheets::Material);
        assert_eq!(sheets_of(None), SHEETS);
        assert_eq!(sheets_of(Some("")), SHEETS);
        assert_eq!(sheets_of(Some(" Floor ")), Sheets::Floor);
        assert_eq!(sheets_of(Some("material")), Sheets::Material);
        assert_eq!(sheets_of(Some("off")), Sheets::Off);
        // Classic (or the prints off): none on a sheet, whatever the word.
        assert_eq!(sheets_in_force_of(false, Some("material")), Sheets::Off);
        assert_eq!(sheets_in_force_of(true, Some("floor")), Sheets::Floor);
        // A flight's class in place of the floor's.
        assert_eq!(floor_word(Some(" Sand ")), Some("sand"));
        assert_eq!(floor_word(Some("ice")), Some(ICE));
        assert_eq!(floor_word(Some("paved")), None);
        assert_eq!(floor_word(None), None);
        // A floor drawn as another class than filed, for the prints alone
        // (lane prints2): sol's `MCC1ROCK` takes sand's; gra's rock the
        // firm print (lane wr4-defaults), buz's rock the scuff.
        assert_eq!(drawn_as("mcc1rock"), Some("sand"));
        assert_eq!(drawn_as("GRA1GRO1"), Some(FIRM));
        assert_eq!(drawn_as("BUZ1GRO1"), None);
        assert_eq!(floor_of("sol5scn1").map(|f| f.0), Some("rock"));
        let sand = look_of(Some("sand")).expect("sand");
        for scene in ["sol5scn1", "sol6scn1"] {
            let look = Footprints::new(true, scene).look.expect(scene);
            assert!(
                (look.depth - sand.depth * SUBTLER.depth).abs() < 1e-5,
                "{scene}"
            );
        }
        let rock_look = look_of(Some("rock")).expect("rock");
        let buz = Footprints::new(true, "buz1scn1").look.expect("buz1scn1");
        assert!((buz.depth - rock_look.depth * SUBTLER.depth).abs() < 1e-5);
        // The gains' lever.
        assert_eq!(sheet_look_of(None), SHEET_LOOK);
        assert_eq!(sheet_look_of(Some("x")), SHEET_LOOK);
        assert_eq!(
            sheet_look_of(Some("2")),
            Look {
                depth: 2.0,
                shade: 2.0,
                bend: 2.0
            }
        );
        assert_eq!(
            sheet_look_of(Some("1.5, 2,3")),
            Look {
                depth: 1.5,
                shade: 2.0,
                bend: 3.0
            }
        );
        // The slope over a sole's reach: level, and a plane at 30 degrees.
        assert_eq!(slope_over([5.0, 5.0], [5.0, 5.0], 200.0), 0.0);
        let rise = 400.0 * 30f32.to_radians().tan();
        let s30 = slope_over([0.0, rise], [7.0, 7.0], 200.0);
        assert!(
            (s30 - (1.0 - 30f32.to_radians().cos())).abs() < 1e-5,
            "{s30}"
        );
        let slope = |d: f32| 1.0 - d.to_radians().cos();
        let feet = cuboid(0, [-60.0, 0.0, 0.0], [60.0, 30.0, 300.0]);
        let pose = Pose {
            transforms: vec![mercs_formats::bwd_scene::Matrix4::IDENTITY],
        };
        // On a sheet at 10, 28 and 40 degrees, then off any sheet.
        let sheet_at = [
            Some(slope(10.0)),
            Some(slope(34.0)),
            Some(slope(41.0)),
            None,
        ];
        let pressed = |sheets: Sheets| {
            let mut prints = Footprints::new(true, "tra1scn1");
            prints.sheets = Some(sheets);
            for (k, &s) in sheet_at.iter().enumerate() {
                prints.plant(
                    Walker::Player,
                    "atlas",
                    false,
                    0,
                    &pose,
                    [0.0, 0.0, 1_000.0 * k as f32],
                    0.0,
                    k as f64,
                    &|| feet.clone(),
                    &|_, _| 900.0,
                    &|_| false,
                    &|_, _| panic!("read only on a snow floor"),
                    &|_, _, _| {
                        assert_ne!(sheets, Sheets::Off, "the sheet read with the lever off");
                        s
                    },
                );
            }
            prints.fade_to(4.0);
            (
                prints.drawn.iter().map(|p| p.depth).collect::<Vec<f32>>(),
                prints.look.expect("dirt"),
                prints.rock.expect("rock"),
            )
        };
        let (off, dirt, rock) = pressed(Sheets::Off);
        assert!(off.iter().all(|d| (d - dirt.depth).abs() < 1e-5), "{off:?}");
        // On a sheet each print by the sheet's gain (`SHEET_LOOK`), off one
        // the floor's.
        let g = SHEET_LOOK.depth;
        let (floor, ..) = pressed(Sheets::Floor);
        assert!(
            floor[..3].iter().all(|d| (d - dirt.depth * g).abs() < 1e-4),
            "{floor:?}"
        );
        assert!((floor[3] - dirt.depth).abs() < 1e-5, "{floor:?}");
        let (material, ..) = pressed(Sheets::Material);
        // Below the band (28 to 40 degrees) the floor's, above it rock's,
        // between the two.
        assert!((material[0] - dirt.depth * g).abs() < 1e-4, "{material:?}");
        assert!(
            material[1] < dirt.depth * g && material[1] > rock.depth * g,
            "{material:?}"
        );
        assert!((material[2] - rock.depth * g).abs() < 1e-4, "{material:?}");
        assert!((material[3] - dirt.depth).abs() < 1e-5, "{material:?}");
        // Each print's record on the walk's ground, a sheet's or not.
        let mut prints = Footprints::new(true, "tra1scn1");
        prints.sheets = Some(Sheets::Floor);
        prints.plant(
            Walker::Player,
            "atlas",
            false,
            0,
            &pose,
            [0.0; 3],
            0.0,
            0.0,
            &|| feet.clone(),
            &|_, _| 1_234.0,
            &|_| false,
            &|_, _| [0.0, 0.0],
            &|_, _, _| Some(0.0),
        );
        prints.fade_to(0.5);
        assert_eq!(prints.drawn[0].height, 1_234.0);
    }

    /// **A walk of `seconds`**, a print every `every` seconds, drawn at 60
    /// frames a second with the tail fading out over `out` (0: the
    /// before): the player's prints held, and the most of its look a print
    /// had the frame before it went.
    fn walked(every: f64, seconds: f64, out: f32) -> (Held, f32) {
        let look = look_of(Some("dirt")).expect("dirt");
        let mut prints = Footprints {
            on: true,
            look: Some(look),
            keep: KEEP,
            fade: FADE,
            tail: TAIL,
            out,
            out_steps: OUT_STEPS,
            ..Footprints::default()
        };
        let mut last: HashMap<u32, f32> = HashMap::new();
        let mut popped = 0.0f32;
        let mut next = 0.0;
        let mut k = 0u32;
        for frame in 0..(seconds * 60.0) as u64 {
            let time = frame as f64 / 60.0;
            while next <= time {
                let print = Print {
                    at: [f64::from(k) * 100.0, 0.0],
                    height: 0.0,
                    along: [0.0, 1.0],
                    radius: 150.0,
                    mask: 0,
                    seed: k,
                    born: next,
                    look,
                    out: None,
                    drag: [0.0, 0.0],
                    id: u64::from(k),
                };
                prints.hold(Walker::Player, print, next);
                k += 1;
                next += every;
            }
            prints.fade_to(time);
            let now: HashMap<u32, f32> = prints
                .drawn
                .iter()
                .map(|p| (p.seed, p.depth / look.depth))
                .collect();
            for (seed, share) in &last {
                if !now.contains_key(seed) {
                    popped = popped.max(*share);
                }
            }
            last = now;
        }
        (prints.held().expect("the trail filled"), popped)
    }

    /// **The oldest fade out** (the owner, checklist 23: "10 oldest
    /// footsteps gradually fade away (over 10 seconds) rather than
    /// disappearing abruptly"): at a walk's print a second a Mech holds
    /// about [`KEEP`] on average, about ten of them fading; none goes from
    /// more than a step of its look. The before (`pop`) holds 96 and drops
    /// the oldest from half its look; a run's faster prints hold more.
    #[test]
    fn the_oldest_fade_out_and_the_count_holds() {
        let (walk, gone) = walked(0.95, 400.0, OUT);
        assert!((95.0..98.0).contains(&walk.mean()), "{walk:?}");
        assert!((9.5..11.5).contains(&walk.mean_fading()), "{walk:?}");
        assert!(walk.most <= KEEP + 1, "{walk:?}");
        // The last step's look: a fifth of what the age's fade left (at
        // most half at a walk's 86th print).
        assert!(gone <= 1.0 / OUT_STEPS + 1e-4, "{gone}");
        let (before, popped) = walked(0.95, 400.0, 0.0);
        assert!((before.mean() - KEEP as f64).abs() < 0.01, "{before:?}");
        assert_eq!(before.fading, 0);
        assert!(popped >= 0.45, "{popped}");
        // Twice as fast: twice as many fading, past the 96 for as long.
        let (run, _) = walked(0.475, 400.0, OUT);
        assert!(run.mean() > 100.0 && run.most > KEEP, "{run:?}");
    }

    /// **A skate's scrape** (the owner, checklist 23; ADR 0200's
    /// *Scrapes*): a foot dragged 10 m along its sole's length over a
    /// second leaves three pieces (4, 4 and 2 m), each the sole swept along
    /// the way it went, joining its Mech's prints; lifted, the scrape ends,
    /// its last piece drawn to the end, and the next drag begins another.
    /// With the lever off, none.
    #[test]
    fn a_dragged_sole_leaves_a_scrape_in_pieces() {
        let feet = cuboid(0, [-60.0, 0.0, 0.0], [60.0, 30.0, 300.0]);
        let pose = Pose {
            transforms: vec![mercs_formats::bwd_scene::Matrix4::IDENTITY],
        };
        let skate = |prints: &mut Footprints, from: f32, frames: u32, start: f64| {
            for k in 0..=frames {
                prints.drag(
                    Walker::Actor(5),
                    "atlas",
                    false,
                    0,
                    &pose,
                    [from + 1_000.0 * k as f32 / 60.0, 0.0, 2_000.0],
                    90.0,
                    start + f64::from(k) / 60.0,
                    &|| feet.clone(),
                    &|_, _| 12.0,
                    &|_| false,
                    &|_, _| [0.0, 0.0],
                    &|_, _, _| None,
                );
            }
        };
        let new = |scrapes: bool| Footprints {
            on: true,
            look: look_of(Some("dirt")),
            keep: KEEP,
            fade: FADE,
            tail: TAIL,
            out: OUT,
            out_steps: OUT_STEPS,
            scrapes,
            ..Footprints::default()
        };
        let mut prints = new(true);
        skate(&mut prints, 1_000.0, 60, 1.0);
        assert!(prints.dragging(Walker::Actor(5)));
        // Lifted, the piece being lengthened is drawn to the sole's last
        // place (it is redrawn every `SCRAPE_STRIDE` while dragged).
        prints.lift(Walker::Actor(5), 0);
        assert!(!prints.dragging(Walker::Actor(5)));
        prints.fade_to(2.0);
        assert_eq!(prints.pieces(), 3);
        assert_eq!(prints.pressed(), 3);
        let half = prints.masks()[0].half;
        let corner = half[0].hypot(half[1]);
        // The sole's middle is 150 along its length (+x here), so the
        // pieces run from 1,150 to 1,550, 1,950 and 2,150; each its drag
        // along the sole, none across, its reach the corners' and the half
        // of its length.
        for (p, (middle, run)) in
            prints
                .drawn
                .iter()
                .zip([(1_350.0, 200.0), (1_750.0, 200.0), (2_050.0, 100.0)])
        {
            let print = p.print.expect("a print");
            assert!((p.at[0] - middle).abs() < 0.01, "{:?}", p.at);
            assert!((p.at[1] - 2_000.0).abs() < 0.01, "{:?}", p.at);
            assert!(print.drag[0].abs() < 1e-3, "{:?}", print.drag);
            assert!((print.drag[1] - run).abs() < 1e-3, "{:?}", print.drag);
            assert!((p.radius - (corner + run)).abs() < 1e-3, "{}", p.radius);
            assert_eq!(p.depth, look_of(Some("dirt")).expect("dirt").depth);
        }
        // Dragged again: another scrape, its first piece.
        skate(&mut prints, 5_000.0, 6, 3.0);
        assert_eq!(prints.pieces(), 4);
        // The lever off: none.
        let mut off = new(false);
        skate(&mut off, 1_000.0, 60, 1.0);
        off.fade_to(2.0);
        assert_eq!((off.pieces(), off.drawn.len()), (0, 0));
    }

    /// **The trail and the cap** (the owner, checklist 22: 96 a Mech, 180
    /// s): twelve Mechs' whole trails pass the buffer's prints, and the
    /// newest are listed first, so the oldest are the ones left out.
    #[test]
    fn past_the_buffer_the_oldest_prints_go() {
        assert_eq!(KEEP, 96);
        assert!((FADE - 180.0).abs() < f32::EPSILON);
        let look = look_of(Some("dirt"));
        let mut prints = Footprints {
            on: true,
            look,
            keep: KEEP,
            fade: FADE,
            ..Footprints::default()
        };
        let print = |born: f64| Print {
            at: [0.0, 0.0],
            height: 0.0,
            along: [0.0, 1.0],
            radius: 300.0,
            mask: 0,
            seed: 0,
            born,
            look: look.expect("dirt"),
            out: None,
            drag: [0.0, 0.0],
            id: 0,
        };
        for mech in 0..12 {
            let trail = (0..KEEP)
                .map(|k| print((k * 12 + mech) as f64 * 0.1))
                .collect();
            prints.prints.insert(Walker::Actor(mech), trail);
        }
        prints.fade_to(120.0);
        let most = crate::hardware::craters::PRINTS_MOST;
        assert_eq!(prints.drawn.len(), 12 * KEEP);
        assert!(prints.drawn.len() > most);
        // In the step a print's age is drawn at, the first `most` are the
        // newest: none listed after them is younger.
        let left = |p: &TerrainCrater| p.depth;
        let kept_least = prints.drawn[..most]
            .iter()
            .map(left)
            .fold(f32::MAX, f32::min);
        let dropped_most = prints.drawn[most..].iter().map(left).fold(0.0, f32::max);
        assert!(kept_least >= dropped_most, "{kept_least} {dropped_most}");
        // Under the cap the order is the map's, as before.
        prints
            .prints
            .retain(|w, _| matches!(w, Walker::Actor(m) if *m < 10));
        prints.fade_to(120.0);
        assert_eq!(prints.drawn.len(), 10 * KEEP);
    }
}

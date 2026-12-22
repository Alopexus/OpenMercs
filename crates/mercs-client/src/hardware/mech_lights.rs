//! **Lights on the remade Mechs** (ADR 0261; the go-live plan's item 4; the
//! owner's glow plan): a `lights` block a chassis, each entry a part's name,
//! a place on it, a colour, a size, a shape (a disc or a bar) and a state
//! (always, or while the reactor runs). **Drawn as the Atlas's eyes are**
//! (ADR 0233): an emissive term patched into the remade shader, picked up
//! by the bloom's glow where the bloom feeds it; no light in the picker, and
//! nothing lit by it.
//!
//! **No chassis carries a block and no shipped package gains one.** The
//! block comes from a file [`LEVER`] names, `{"<chassis>": {"lights":
//! [...]}}`, the inner object the same as a package's `remake.json` would
//! carry it later. Unset, nothing here is read: the shader's text is today's
//! (the patch is not applied) and every draw's glow row keeps its last cell
//! 0, which the unpatched shader does not read.
//!
//! `MERCS_MECH_LIGHTS=candidates` is the still tool's ([`propose`]): every
//! chassis loaded gets its **candidate spots**, found by one rule from its
//! part names and its mesh, numbered, all lit in [`MARKER`], and printed
//! (`mech lights:` lines, one JSON block a chassis) so a pick file is made
//! from the numbers he gives.
//!
//! **A place** is in the frame the client reads a package's parts in
//! (`remake::Part::positions`: archive units, a hundredth of a metre, `y`
//! up, the Mech facing `-z`; not `remake.json`'s `axes`, whose Mech faces
//! `+z`): the part's place at rest, which its own pose carries (the torso's
//! twist, an arm, a leg). A light is drawn on its part's triangles alone, so
//! it goes with the part when the part is shot off, and is dark on a wreck.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

/// **`MERCS_MECH_LIGHTS=<file>|candidates`**: the lights' file, or the still
/// tool's candidates; unset (or empty, or `off`) none.
pub const LEVER: &str = "MERCS_MECH_LIGHTS";

/// [`LEVER`]'s word for the candidates ([`propose`]).
pub const CANDIDATES: &str = "candidates";

/// The linear light a light's core gives, times its colour: over the
/// frame's white, so it reads as a lamp without the bloom (the Atlas's eye
/// lights' 2, ADR 0233, a little more for a lamp in a housing).
pub const RADIANCE: f32 = 2.5;

/// The soft light round a light's core on the surface it sits in, a share
/// of the core's at the core's edge, falling by e over one radius.
pub const HALO: f32 = 0.12;

/// The candidates' colour, sRGB: a cyan no Mech's paint carries.
pub const MARKER: [u8; 3] = [60, 255, 255];

/// A light's colour where an entry gives none, sRGB: a lamp amber.
pub const DEFAULT_COLOUR: [u8; 3] = [255, 170, 60];

/// A light's size where an entry gives none, archive units (a disc's
/// radius, a bar's half thickness).
pub const DEFAULT_SIZE: f32 = 10.0;

/// The most lights one chassis takes (the shader's terms are unrolled, one
/// branch a light).
pub const MOST_A_CHASSIS: usize = 64;

/// The most candidates' numbers a chassis is given: five bits, so the
/// review's passes name each by five frames.
pub const MOST_NUMBERS: u32 = 31;

/// A light's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A round spot `size` in radius.
    Disc,
    /// A bar `length` long along `along`, `size` its half thickness.
    Bar,
}

/// When a light shines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// While the Mech lives, its reactor running or not.
    Always,
    /// While its reactor runs: dark while it is shut down, by the heat or
    /// the pilot.
    Reactor,
}

/// **One entry of a `lights` block.**
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// The still tool's number; mirrored spots share one.
    pub number: Option<u32>,
    /// The archive part's name it sits on (`AT1_HEAD`).
    pub part: String,
    /// Its middle, the package's frame.
    pub at: [f32; 3],
    /// sRGB.
    pub colour: [u8; 3],
    /// A disc's radius, a bar's half thickness, archive units.
    pub size: f32,
    pub shape: Shape,
    /// A bar's direction, the package's frame.
    pub along: [f32; 3],
    /// A bar's length, archive units.
    pub length: f32,
    pub state: State,
}

fn three(value: Option<&serde_json::Value>) -> Option<[f32; 3]> {
    let list = value?.as_array()?;
    if list.len() != 3 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let v: Vec<f32> = list
        .iter()
        .filter_map(|x| Some(x.as_f64()? as f32))
        .collect();
    (v.len() == 3 && v.iter().all(|x| x.is_finite())).then(|| [v[0], v[1], v[2]])
}

fn colour(value: Option<&serde_json::Value>) -> Option<[u8; 3]> {
    let list = value?.as_array()?;
    let v: Vec<u8> = list
        .iter()
        .filter_map(|x| u8::try_from(x.as_u64()?).ok())
        .collect();
    <[u8; 3]>::try_from(v).ok()
}

/// **A `lights` block** (`{"lights": [...]}`, as a package's `remake.json`
/// would carry it): each entry's `part` and `at` are needed; `colour`
/// ([`DEFAULT_COLOUR`]), `size` ([`DEFAULT_SIZE`]), `shape` (`disc`, or
/// `bar` with `along` and `length`), `state` (`reactor`, or `always`) and
/// `number` may be left out. An entry it cannot read is the error.
pub fn block_of(value: &serde_json::Value) -> Result<Vec<Light>, String> {
    let Some(list) = value.get("lights").and_then(serde_json::Value::as_array) else {
        return Err("no \"lights\" list".to_owned());
    };
    list.iter()
        .enumerate()
        .map(|(k, entry)| {
            let part = entry
                .get("part")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("light {k}: no part"))?;
            let at = three(entry.get("at")).ok_or_else(|| format!("light {k}: no at"))?;
            let word = |name: &str| entry.get(name).and_then(serde_json::Value::as_str);
            let shape = match word("shape") {
                None | Some("disc") => Shape::Disc,
                Some("bar") => Shape::Bar,
                Some(other) => return Err(format!("light {k}: shape {other:?}")),
            };
            let state = match word("state") {
                None | Some("reactor") => State::Reactor,
                Some("always") => State::Always,
                Some(other) => return Err(format!("light {k}: state {other:?}")),
            };
            #[allow(clippy::cast_possible_truncation)]
            let number = |name: &str, default: f32| {
                entry
                    .get(name)
                    .and_then(serde_json::Value::as_f64)
                    .map_or(default, |v| v as f32)
            };
            let size = number("size", DEFAULT_SIZE);
            if !(size.is_finite() && size > 0.0) {
                return Err(format!("light {k}: size {size}"));
            }
            Ok(Light {
                number: entry
                    .get("number")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
                part: part.to_owned(),
                at,
                colour: match entry.get("colour") {
                    None => DEFAULT_COLOUR,
                    some => colour(some).ok_or_else(|| format!("light {k}: colour"))?,
                },
                size,
                shape,
                along: three(entry.get("along")).unwrap_or([1.0, 0.0, 0.0]),
                length: number("length", size * 4.0).max(0.0),
                state,
            })
        })
        .collect()
}

/// **A lights file**: `{"<chassis>": {"lights": [...]}, ...}`, the chassis
/// keys as the packages' folders (`atlas`, `timbrwlf`), any case; a key
/// starting `_` is a note and is skipped.
pub fn file_of(text: &str) -> Result<BTreeMap<String, Vec<Light>>, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let Some(object) = value.as_object() else {
        return Err("not an object of chassis".to_owned());
    };
    object
        .iter()
        .filter(|(key, _)| !key.starts_with('_'))
        .map(|(key, block)| {
            Ok((
                key.to_ascii_lowercase(),
                block_of(block).map_err(|e| format!("{key}: {e}"))?,
            ))
        })
        .collect()
}

/// A light as JSON, as [`block_of`] reads it.
#[must_use]
pub fn entry_json(light: &Light) -> serde_json::Value {
    let mut entry = serde_json::json!({
        "part": light.part,
        "at": light.at.map(|v| (v * 10.0).round() / 10.0),
        "colour": light.colour,
        "size": (light.size * 10.0).round() / 10.0,
        "shape": match light.shape { Shape::Disc => "disc", Shape::Bar => "bar" },
        "state": match light.state { State::Always => "always", State::Reactor => "reactor" },
    });
    if light.shape == Shape::Bar {
        entry["along"] = serde_json::json!(light.along.map(|v| (v * 1000.0).round() / 1000.0));
        entry["length"] = serde_json::json!((light.length * 10.0).round() / 10.0);
    }
    if let Some(number) = light.number {
        entry["number"] = serde_json::json!(number);
    }
    entry
}

/// What [`LEVER`] asks.
#[derive(Debug)]
pub enum Asked {
    Off,
    File(BTreeMap<String, Vec<Light>>),
    Candidates,
    Beacons,
}

fn asked_of(word: Option<&str>, read: impl Fn(&str) -> Result<String, String>) -> Asked {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return Asked::Off;
    };
    if word.eq_ignore_ascii_case("off") {
        return Asked::Off;
    }
    if word.eq_ignore_ascii_case("beacons") {
        return Asked::Beacons;
    }
    if word.eq_ignore_ascii_case(CANDIDATES) {
        return Asked::Candidates;
    }
    match read(word).and_then(|text| file_of(&text)) {
        Ok(file) => {
            println!("mech lights: {} chassis from {word} (ADR 0261)", file.len());
            Asked::File(file)
        }
        Err(e) => {
            println!("mech lights: {word} not read ({e}); no lights");
            Asked::Off
        }
    }
}

/// [`LEVER`] read once.
pub fn asked() -> &'static Asked {
    static ASKED: OnceLock<Asked> = OnceLock::new();
    ASKED.get_or_init(|| {
        asked_of(std::env::var(LEVER).ok().as_deref(), |path| {
            std::fs::read_to_string(path).map_err(|e| e.to_string())
        })
    })
}

/// Whether any lights are asked: the remade shader then takes the terms.
#[must_use]
pub fn on() -> bool {
    !matches!(asked(), Asked::Off)
}

/// **A light placed for the shader**: the device model's light set, the
/// slots of its part (a cockpit variant's too), its middle and a bar's ends
/// in the device's vertex space, its radius, its colour as linear light.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub set: u32,
    pub slots: Vec<u32>,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub radius: f32,
    pub light: [f32; 3],
    pub always: bool,
    pub number: u32,
}

/// The package's frame to the device's vertex space (`model_of`).
fn vertex(p: [f32; 3]) -> [f32; 3] {
    [-p[0], p[1], -p[2]]
}

fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// **A chassis's lights placed**: each entry on every slot whose part is
/// named as it names (`part_of_slot`, the archive part's name a slot); an
/// entry naming no part of the chassis is said and left out.
#[must_use]
pub fn place(chassis: &str, set: u32, lights: &[Light], part_of_slot: &[&str]) -> Vec<Placed> {
    lights
        .iter()
        .take(MOST_A_CHASSIS)
        .filter_map(|light| {
            let slots: Vec<u32> = part_of_slot
                .iter()
                .enumerate()
                .filter(|(_, name)| name.eq_ignore_ascii_case(&light.part))
                .filter_map(|(slot, _)| u32::try_from(slot).ok())
                .collect();
            if slots.is_empty() {
                println!(
                    "mech lights: {chassis}: no part {} for a light; left out",
                    light.part
                );
                return None;
            }
            let half = match light.shape {
                Shape::Disc => 0.0,
                Shape::Bar => light.length * 0.5,
            };
            let length = light.along.iter().map(|v| v * v).sum::<f32>().sqrt();
            let along = if length > 1e-6 {
                light.along.map(|v| v / length)
            } else {
                [1.0, 0.0, 0.0]
            };
            let end = |s: f32| vertex(std::array::from_fn(|k| light.at[k] + along[k] * s));
            Some(Placed {
                set,
                slots,
                from: end(-half),
                to: end(half),
                radius: light.size,
                light: light.colour.map(|c| linear(c) * RADIANCE),
                always: light.state == State::Always,
                number: light.number.unwrap_or(0),
            })
        })
        .collect()
}

/// A sparse preview independent of the full candidate numbering. In the
/// part's own frame take two forward support points, one each side, in
/// the upper half of the body. A translation (the archive node origin)
/// moves both points unchanged. A DropShip uses its own mesh frame, so
/// undo the vertex conversion before feeding the same placement path.
pub fn beacons(part: &str, positions: &[[f32; 3]], ship: bool) -> Vec<Light> {
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for p in positions {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    let mid = std::array::from_fn::<_, 3, _>(|i| (low[i] + high[i]) * 0.5);
    let mut lamps = Vec::new();
    for (number, side) in [(1, -1.0), (2, 1.0)] {
        let score = |p: &[f32; 3]| side * p[0] * 0.65 + p[1] * 0.25 - p[2];
        let Some(&p) = positions
            .iter()
            .filter(|p| p[1] >= mid[1] && (p[0] - mid[0]) * side > (high[0] - low[0]) * 0.15)
            .max_by(|a, b| score(a).total_cmp(&score(b)))
        else {
            continue;
        };
        lamps.push(Light {
            part: part.to_owned(),
            at: if ship { vertex(p) } else { p },
            number: Some(number),
            colour: DEFAULT_COLOUR,
            size: if ship { 42.0 } else { 9.0 },
            shape: Shape::Disc,
            along: [1.0, 0.0, 0.0],
            length: 0.0,
            state: State::Reactor,
        });
    }
    lamps
}

/// The device models that draw each light set ([`who`]).
static SETS: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());

/// Each chassis's height at rest, vertex units, by its key (the review's
/// turnaround).
static HEIGHTS: Mutex<BTreeMap<String, f32>> = Mutex::new(BTreeMap::new());

/// **Note a mission's light sets** as it is uploaded: device model to set
/// (a chassis's own model and its dark face's alike), the old forgotten.
pub fn note_sets(sets: &[(u32, u32)]) {
    if let Ok(mut held) = SETS.lock() {
        *held = sets.iter().copied().collect();
    }
}

/// Note a chassis's height at rest, vertex units.
pub fn note_height(chassis: &str, height: f32) {
    if let Ok(mut held) = HEIGHTS.lock() {
        held.insert(chassis.to_ascii_lowercase(), height);
    }
}

/// A chassis's height at rest as noted, vertex units.
#[must_use]
pub fn height_of(chassis: &str) -> Option<f32> {
    HEIGHTS
        .lock()
        .ok()
        .and_then(|held| held.get(&chassis.to_ascii_lowercase()).copied())
}

/// **The review's choice of lights** ([`select`]): 0 as flown, 1 none, 2
/// all, `3 + k` those whose number has bit `k`.
static SELECT: AtomicU32 = AtomicU32::new(0);

/// The lights as flown.
pub const AS_FLOWN: u32 = 0;
/// No light (the review's plain frame).
pub const NONE: u32 = 1;
/// Every light, whatever its state.
pub const ALL: u32 = 2;
/// The first bit's pass: `BIT + k` lights those whose number has bit `k`.
pub const BIT: u32 = 3;

/// Set the review's choice of lights for the frames that follow.
pub fn select(choice: u32) {
    SELECT.store(choice.min(BIT + 4), Ordering::Relaxed);
}

/// **A draw's light word** (the glow row's last cell, `Draw::glow.w` in the
/// patched shader): 0 for no light (a model with no set, a wreck, the
/// review's [`NONE`]), else its set plus 64 times the review's choice,
/// negative while its reactor is down.
#[must_use]
pub fn who(model: u32, running: bool, wreck: bool) -> f32 {
    let choice = SELECT.load(Ordering::Relaxed);
    let set = SETS
        .lock()
        .ok()
        .and_then(|held| held.get(&model).copied())
        .unwrap_or(0);
    word(set, running, wreck, choice)
}

fn word(set: u32, running: bool, wreck: bool, choice: u32) -> f32 {
    if set == 0 || wreck || choice == NONE {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let code = (set + 64 * choice) as f32;
    if running { code } else { -code }
}

fn v3(p: [f32; 3]) -> String {
    format!("vec3<f32>({:?}, {:?}, {:?})", p[0], p[1], p[2])
}

/// **The remade shader with the lights** (over `mech_glow::patched`'s text,
/// which gives `Draw` its glow row): the part's slot handed to the fragment,
/// the lights' term added beside the Mech's own light in the frame and in
/// `fs_glow`. `None` where the text has not the lines this stands in for.
#[must_use]
pub fn patched(source: &str, lights: &[Placed]) -> Option<String> {
    const VARYING: &str = "    @location(7) hull: vec3<f32>,\n}\n";
    const SLOT: &str = "    out.section = (v.part >> SECTION_SHIFT) & 0xFFu;\n";
    const LIT: &str = "mech_glow(in.glass, orm.b, geometry, in.position, in.hull));\n";
    const GLOW: &str =
        "    let glow = mech_glow(in.glass, orm.b, in.normal, in.position, in.hull);\n";
    if [VARYING, SLOT, LIT, GLOW]
        .iter()
        .any(|anchor| source.matches(anchor).count() != 1)
    {
        return None;
    }
    let mut out = source
        .replacen(
            VARYING,
            "    @location(7) hull: vec3<f32>,\n    // The part's slot, for its lights (ADR 0261).\n    @location(8) @interpolate(flat) slot: u32,\n}\n",
            1,
        )
        .replacen(
            SLOT,
            "    out.section = (v.part >> SECTION_SHIFT) & 0xFFu;\n    out.slot = v.part & PART_MASK;\n",
            1,
        )
        .replacen(
            LIT,
            "mech_glow(in.glass, orm.b, geometry, in.position, in.hull) + mech_lights(in.slot, in.hull));\n",
            1,
        )
        .replacen(
            GLOW,
            "    let glow = mech_glow(in.glass, orm.b, in.normal, in.position, in.hull) + mech_lights(in.slot, in.hull);\n",
            1,
        );
    let mut terms = String::new();
    for light in lights {
        let slots = light
            .slots
            .iter()
            .map(|s| format!("slot == {s}u"))
            .collect::<Vec<_>>()
            .join(" || ");
        terms.push_str(&format!(
            "    if light_set == {set}u && ({slots}) && (running || {always}) && lit_number(choice, {number}u) {{\n        light += {colour} * light_shape(hull, {from}, {to}, {radius:?});\n    }}\n",
            set = light.set,
            always = light.always,
            number = light.number,
            colour = v3(light.light),
            from = v3(light.from),
            to = v3(light.to),
            radius = light.radius,
        ));
    }
    out.push_str(&format!(
        "
// **The lights on the remade Mechs** (ADR 0261, `hardware/mech_lights.rs`):
// emissive spots on their parts, by the draw's light word (its glow row's
// last cell: the light set plus 64 times the review's choice, negative while
// the reactor is down, 0 for none); linear light.
const LIGHT_HALO: f32 = {halo:?};
// A vertex-space point in the hull's frame, as `vs_main` makes `out.hull`.
fn light_hull(v: vec3<f32>) -> vec3<f32> {{
    return vec3<f32>(-v.x - draw.hull.x, v.z - draw.hull.y, v.y - draw.hull.z) * 0.01;
}}
// A disc (`p0` and `p1` one point) or a bar's light at `hull`: 1 inside
// its radius, soft at the edge, its halo falling off outside.
fn light_shape(hull: vec3<f32>, p0: vec3<f32>, p1: vec3<f32>, radius: f32) -> f32 {{
    let a = light_hull(p0);
    let ab = light_hull(p1) - a;
    let t = clamp(dot(hull - a, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
    let d = distance(hull, a + ab * t);
    let r = radius * 0.01;
    let core = 1.0 - smoothstep(r * 0.55, r, d);
    let halo = LIGHT_HALO * exp(-max(d - r, 0.0) / r);
    return max(core, halo);
}}
// Whether the review's choice lights the light numbered `number`.
fn lit_number(choice: u32, number: u32) -> bool {{
    return choice < 3u || ((number >> (choice - 3u)) & 1u) == 1u;
}}
fn mech_lights(slot: u32, hull: vec3<f32>) -> vec3<f32> {{
    let who = i32(round(draw.glow.w));
    if who == 0 {{
        return vec3<f32>(0.0);
    }}
    let running = who > 0;
    let code = u32(abs(who));
    let light_set = code % 64u;
    let choice = code / 64u;
    var light = vec3<f32>(0.0);
{terms}    return light;
}}
",
        halo = HALO,
    ));
    Some(out)
}

// ---------------------------------------------------------------------------
// The candidates.

/// One part of a package as the rule reads it: the archive part's name, the
/// glass and cockpit marks, its corners in the package's frame, their
/// normals and texels, its triangles.
pub struct PartMesh<'a> {
    pub name: &'a str,
    pub glass: bool,
    pub cockpit: bool,
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub indices: &'a [u32],
}

/// Where on a Mech a part is, by its name past the chassis's three letters
/// (`AT1_HEAD`, `AT1LULEG`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Region {
    /// `_HEAD`: the upper body, the cockpit's housing, the back's exhausts.
    Body,
    /// `_HIPS` (`_LHIP`).
    Hips,
    /// `_LARM`, `_RARM`.
    Arm,
    /// `LULEG`: the thigh, its knee housing low on it.
    Thigh,
    /// `LLLEG`: the shin, the knee high on it and the ankle low.
    Shin,
}

/// [`Region`] of a part name, and its side (`Some('L')`, `Some('R')`, or
/// `None` on the middle); `None` for a part no light sits on (the feet,
/// the toes, the decal plates, the glass).
#[must_use]
pub fn region_of(name: &str) -> Option<(Region, Option<char>)> {
    let upper = name.to_ascii_uppercase();
    let rest = upper.get(3..)?;
    let side = |at: usize| match rest.as_bytes().get(at) {
        Some(b'L') => Some('L'),
        Some(b'R') => Some('R'),
        _ => None,
    };
    if rest.contains("DECL") || rest.contains("DECAL") || rest.contains("WINSH") {
        return None;
    }
    if rest.contains("HEAD") {
        return Some((Region::Body, None));
    }
    if rest.contains("HIPS") {
        return Some((Region::Hips, None));
    }
    if rest.contains("HIP") {
        return Some((Region::Hips, side(1)));
    }
    if rest.contains("ARM") {
        return Some((Region::Arm, side(1)));
    }
    if rest.ends_with("ULEG") {
        return Some((Region::Thigh, side(0)));
    }
    if rest.ends_with("LLEG") {
        return Some((Region::Shin, side(0)));
    }
    None
}

/// The other side's part name: the side's letter swapped.
fn mirrored_name(name: &str) -> Option<String> {
    let (_, side) = region_of(name)?;
    let side = side?;
    let upper = name.to_ascii_uppercase();
    let at = if upper.as_bytes().get(3) == Some(&b'_') {
        4
    } else {
        3
    };
    let other = if side == 'L' { "R" } else { "L" };
    let mut out = upper.clone();
    out.replace_range(at..=at, other);
    Some(out)
}

/// How many numbers each region may be given.
fn quota(region: Region) -> usize {
    match region {
        Region::Body => 6,
        Region::Hips => 2,
        Region::Arm => 3,
        Region::Thigh => 1,
        Region::Shin => 2,
    }
}

/// A flat patch of a part's triangles.
#[derive(Clone, Debug)]
struct Patch {
    part: usize,
    area: f32,
    centre: [f32; 3],
    normal: [f32; 3],
    /// Its extents along its long and short axes in its plane, and the long
    /// axis.
    long: f32,
    short: f32,
    axis: [f32; 3],
    /// How far the triangles round it stand out in front of it, a share of
    /// its size (positive: set in).
    inset: f32,
    /// Its texels' light and colour against its part's.
    bright: f32,
    vivid: f32,
    score: f32,
    why: String,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let l = dot(v, v).sqrt();
    (l > 1e-9).then(|| v.map(|c| c / l))
}

/// A texel's light (0 to 1) and colourfulness (its channels' spread).
fn texel(albedo: &image::RgbaImage, uv: [f32; 2]) -> (f32, f32) {
    let (w, h) = albedo.dimensions();
    if w == 0 || h == 0 {
        return (0.0, 0.0);
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let at = |t: f32, n: u32| ((t.rem_euclid(1.0) * n as f32) as u32).min(n - 1);
    let p = albedo.get_pixel(at(uv[0], w), at(uv[1], h)).0;
    let c = [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0);
    let most = c.iter().copied().fold(0.0f32, f32::max);
    let least = c.iter().copied().fold(1.0f32, f32::min);
    (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2], most - least)
}

/// **A part's flat patches**: its triangles joined across a shared edge
/// (corners welded to a tenth of a unit) where their planes lie within
/// [`FLAT_DEGREES`] of each other.
#[allow(clippy::too_many_lines)]
fn patches_of(index: usize, part: &PartMesh<'_>, albedo: &image::RgbaImage) -> Vec<Patch> {
    #[allow(clippy::cast_possible_truncation)]
    let key = |p: [f32; 3]| p.map(|v| (v * 10.0).round() as i64);
    let mut welded: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    let mut corner = Vec::with_capacity(part.positions.len());
    for p in part.positions {
        let next = welded.len();
        corner.push(*welded.entry(key(*p)).or_insert(next));
    }
    let triangles: Vec<[usize; 3]> = part
        .indices
        .chunks_exact(3)
        .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
        .filter(|t| t.iter().all(|&i| i < part.positions.len()))
        .collect();
    let mut planes = Vec::with_capacity(triangles.len());
    for t in &triangles {
        let [a, b, c] = t.map(|i| part.positions[i]);
        let n = cross(sub(b, a), sub(c, a));
        let area = dot(n, n).sqrt() * 0.5;
        let mut n = unit(n).unwrap_or([0.0, 1.0, 0.0]);
        // Facing as the corners' own normals do, whatever the winding.
        let own = part.normals.get(t[0]).copied().unwrap_or(n);
        if dot(n, own) < 0.0 {
            n = n.map(|v| -v);
        }
        planes.push((n, area));
    }
    let mut edges: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (k, t) in triangles.iter().enumerate() {
        for e in 0..3 {
            let (a, b) = (corner[t[e]], corner[t[(e + 1) % 3]]);
            edges.entry((a.min(b), a.max(b))).or_default().push(k);
        }
    }
    let flat = FLAT_DEGREES.to_radians().cos();
    let mut patch_of = vec![usize::MAX; triangles.len()];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for start in 0..triangles.len() {
        if patch_of[start] != usize::MAX {
            continue;
        }
        let id = groups.len();
        let mut members = vec![start];
        patch_of[start] = id;
        let mut k = 0;
        while k < members.len() {
            let t = members[k];
            k += 1;
            for e in 0..3 {
                let (a, b) = (corner[triangles[t][e]], corner[triangles[t][(e + 1) % 3]]);
                for &other in &edges[&(a.min(b), a.max(b))] {
                    if patch_of[other] == usize::MAX && dot(planes[t].0, planes[other].0) >= flat {
                        patch_of[other] = id;
                        members.push(other);
                    }
                }
            }
        }
        groups.push(members);
    }
    // The part's own texels, for the patches' contrast.
    let (mut part_bright, mut part_area) = (0.0f32, 0.0f32);
    let centroid = |t: &[usize; 3]| -> [f32; 3] {
        let [a, b, c] = t.map(|i| part.positions[i]);
        std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0)
    };
    let uv_mid = |t: &[usize; 3]| -> [f32; 2] {
        let [a, b, c] = t.map(|i| part.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
        [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]
    };
    let texels: Vec<(f32, f32)> = triangles.iter().map(|t| texel(albedo, uv_mid(t))).collect();
    for (k, (bright, _)) in texels.iter().enumerate() {
        part_bright += bright * planes[k].1;
        part_area += planes[k].1;
    }
    let part_bright = part_bright / part_area.max(1e-6);
    groups
        .iter()
        .enumerate()
        .filter_map(|(id, members)| {
            let area: f32 = members.iter().map(|&t| planes[t].1).sum();
            if area <= 0.0 {
                return None;
            }
            let mut centre = [0.0f32; 3];
            let mut normal = [0.0f32; 3];
            let (mut bright, mut vivid) = (0.0f32, 0.0f32);
            for &t in members {
                let (n, a) = planes[t];
                let c = centroid(&triangles[t]);
                centre = std::array::from_fn(|k| centre[k] + c[k] * a);
                normal = std::array::from_fn(|k| normal[k] + n[k] * a);
                bright += texels[t].0 * a;
                vivid += texels[t].1 * a;
            }
            let centre = centre.map(|v| v / area);
            let normal = unit(normal)?;
            let reference = if normal[1].abs() > 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let u = unit(cross(normal, reference))?;
            let v = cross(normal, u);
            let span = |axis: [f32; 3]| {
                let (lo, hi) = members
                    .iter()
                    .flat_map(|&t| triangles[t])
                    .map(|i| dot(sub(part.positions[i], centre), axis))
                    .fold((f32::MAX, f32::MIN), |(lo, hi), s| (lo.min(s), hi.max(s)));
                hi - lo
            };
            let (su, sv) = (span(u), span(v));
            let (long, short, axis) = if su >= sv { (su, sv, u) } else { (sv, su, v) };
            // Set in: the triangles across its edges, how far their far
            // corners stand in front of its plane.
            let (mut rise, mut count) = (0.0f32, 0usize);
            for &t in members {
                for e in 0..3 {
                    let (a, b) = (corner[triangles[t][e]], corner[triangles[t][(e + 1) % 3]]);
                    for &other in &edges[&(a.min(b), a.max(b))] {
                        if patch_of[other] == id {
                            continue;
                        }
                        let far = triangles[other]
                            .iter()
                            .map(|&i| part.positions[i])
                            .map(|p| dot(sub(p, centre), normal))
                            .fold(f32::MIN, f32::max);
                        rise += far;
                        count += 1;
                    }
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let inset = if count == 0 {
                0.0
            } else {
                rise / count as f32 / area.sqrt().max(1e-3)
            };
            Some(Patch {
                part: index,
                area,
                centre,
                normal,
                long,
                short,
                axis,
                inset,
                bright: bright / area - part_bright,
                vivid: vivid / area,
                score: 0.0,
                why: String::new(),
            })
        })
        .collect()
}

/// Two triangles' planes within this many degrees are one flat patch.
pub const FLAT_DEGREES: f32 = 12.0;

/// **A patch's score** in its region, and the words for why; `None` for a
/// patch no light would sit in (too big or too small for the Mech, facing
/// up or down, or facing where its region's lamps do not). `front` is the
/// sign of `z` the Mech faces (the parts' frame faces `-z`; [`propose`]
/// reads it from the glass).
fn scored(patch: &Patch, region: Region, height: f32, front: f32) -> Option<(f32, String)> {
    let s = height / 1000.0;
    let (least, most) = (150.0 * s * s, 9000.0 * s * s);
    if patch.area < least || patch.area > most || patch.short < 8.0 * s {
        return None;
    }
    let n = patch.normal;
    let (facing, toward) = if n[2] * front > 0.55 {
        (1.0, "front")
    } else if n[2] * front < -0.55 {
        (0.8, "back")
    } else if n[0].abs() > 0.6 {
        (0.4, "side")
    } else {
        return None;
    };
    let weight = match (region, toward) {
        (Region::Body | Region::Arm, "front") | (Region::Thigh | Region::Shin, "front") => 1.0,
        (Region::Body, "back") | (Region::Hips, _) => 0.8,
        (Region::Body | Region::Arm, "side") => 0.5,
        _ => return None,
    } * facing;
    let inset = patch.inset.clamp(0.0, 1.5);
    let lamp = (patch.bright.max(0.0) * 3.0).min(1.0) + (patch.vivid - 0.3).clamp(0.0, 0.5) * 2.0;
    let score = weight * (1.0 + 1.5 * inset + 1.2 * lamp);
    let why = format!(
        "{toward}-facing flat {:.0}x{:.0}, set in {:.2}, texels {:+.2} lighter, colour {:.2}",
        patch.long, patch.short, patch.inset, patch.bright, patch.vivid
    );
    Some((score, why))
}

/// **The candidate spots of a chassis**, by one rule over its part names
/// and its mesh (ADR 0261): the glass's middle (a pane each side, one
/// number); then on the body, the hips, the arms, the thighs and the shins
/// ([`region_of`]), the small flat patches ([`FLAT_DEGREES`]) of a lamp's
/// size for the Mech's height, facing out the way the region's lamps face
/// (the body front, back and sides; the hips front and back; the arms front
/// and sides; the legs front; the thighs low, the shins at the knee or the
/// ankle), scored up where the triangles round them stand in front of them
/// (set into a housing) and where their texels are lighter or more
/// colourful than their part's (painted as a lamp); the best of a region,
/// kept apart, to its quota. A spot whose mirror (across `x`, on the other
/// side's part) is also a patch takes one number for both. Each a disc, or
/// a bar along a patch three times as long as it is wide. Numbered in
/// order down the Mech, at most [`MOST_NUMBERS`].
#[must_use]
pub fn propose(parts: &[PartMesh<'_>], albedo: &image::RgbaImage) -> Vec<(Light, String)> {
    propose_by(parts, albedo, RULE)
}

/// **How the candidates' rule reads a Mech** (ADR 0261, amended
/// 2026-12-09): where its front is, and whether a spot that would light
/// its plate's far face is left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// Where the rule reads the front from.
    pub front: FrontBy,
    /// The most a spot may light its part's faces turned away from it
    /// ([`behind`]); `None` the first rule's, which let the Centurion's
    /// shoulder plates, arms and knees show their spots from behind.
    pub behind_limit: Option<f32>,
    /// A glass spot on the glass's nearest outward face, not at its panes'
    /// middle (inside a curved canopy, the Catapult's 5).
    pub glass_on_surface: bool,
    /// A spot left out unless a sight line from it along the way it is
    /// said to face (or 30 degrees off it) clears the Mech's own triangles
    /// ([`seen_from`]): a patch whose corners' normals are turned inward is
    /// said to face the other way (the Jenner's thighs, 13, read from
    /// behind), and one deep in a claw or a housing is seen from nowhere.
    pub seen_from_its_side: bool,
}

/// The rule as it stands.
pub const RULE: Rule = Rule {
    front: FrontBy::Frame,
    behind_limit: Some(BEHIND_LIMIT),
    glass_on_surface: true,
    seen_from_its_side: true,
};

/// The first rule (lane wr8-mechlights), kept for the table of fronts.
#[cfg(test)]
pub const RULE_BEFORE: Rule = Rule {
    front: FrontBy::Place,
    behind_limit: None,
    glass_on_surface: false,
    seen_from_its_side: false,
};

/// **Where a Mech's front is read from.** The two readings from the glass
/// are kept for the table of fronts (the test), not flown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum FrontBy {
    /// The parts' frame's own `-z` ([`FRAME_FRONT`]): the archive's world
    /// axes, which every package is validated onto (`remake::load`), and in
    /// which every chassis faces the one way the simulation walks and aims
    /// it. Right on all nine remade chassis.
    Frame,
    /// The first rule's: the side of the box's middle the glass's mean
    /// place lies on ([`Facing::by_place`]). Wrong on the Commando, the
    /// Crab and the Panther, whose glass sits behind the middle (their
    /// arms and guns reach forward).
    Place,
    /// The glass's mean outward normal ([`Facing::by_normals`]), the mend
    /// named in 2026-12-08: wrong on the Catapult, whose glass's corner
    /// normals turn one side's panes inward (its mean normal is mostly
    /// `+x`).
    Normals,
}

/// The sign of `z` every chassis faces in the parts' frame.
pub const FRAME_FRONT: f32 = -1.0;

/// [`Rule::behind_limit`]: a spot whose light on its part's far faces
/// passes this share of its core's is left out (a halo's 0.12 at the
/// core's edge, 0.03 at two radii out).
pub const BEHIND_LIMIT: f32 = 0.03;

/// **What a chassis's glass says of its front** ([`FrontBy::Place`],
/// [`FrontBy::Normals`]), and the figures it is read from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facing {
    /// The sign of `z` of the glass's mean outward normal (its triangles'
    /// planes turned as their corners' normals, by area), or
    /// [`FRAME_FRONT`] where the glass is missing or faces neither way.
    pub by_normals: f32,
    /// The first rule's: `+1` where the glass's mean place lies at or past
    /// the box's middle in `z`, else `-1`.
    pub by_place: f32,
    /// The glass's mean outward normal, unit.
    pub glass_normal: Option<[f32; 3]>,
    /// The box's middle in `z` and the glass's mean place.
    pub middle_z: f32,
    pub glass_z: Option<f32>,
}

/// The glass's triangles' normals turned as their corners' normals are:
/// each with its area and middle.
fn outward(part: &PartMesh<'_>) -> Vec<([f32; 3], f32, [f32; 3])> {
    part.indices
        .chunks_exact(3)
        .filter_map(|t| oriented(part, t))
        .collect()
}

/// One triangle's outward normal, area and middle.
fn oriented(part: &PartMesh<'_>, t: &[u32]) -> Option<([f32; 3], f32, [f32; 3])> {
    let c: Vec<[f32; 3]> = t
        .iter()
        .map(|&i| part.positions.get(i as usize).copied())
        .collect::<Option<_>>()?;
    let n = cross(sub(c[1], c[0]), sub(c[2], c[0]));
    let area = dot(n, n).sqrt() * 0.5;
    let mut n = unit(n)?;
    let own = t.iter().fold([0.0f32; 3], |sum, &i| {
        let m = part.normals.get(i as usize).copied().unwrap_or(n);
        [sum[0] + m[0], sum[1] + m[1], sum[2] + m[2]]
    });
    if dot(n, own) < 0.0 {
        n = n.map(|v| -v);
    }
    let mid = std::array::from_fn(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0);
    Some((n, area, mid))
}

/// **A chassis's [`Facing`]**, from its glass (`*WINSH`, not a cockpit
/// variant).
#[must_use]
pub fn facing(parts: &[PartMesh<'_>]) -> Facing {
    let (z_lo, z_hi) = parts
        .iter()
        .filter(|p| !p.cockpit)
        .flat_map(|p| p.positions)
        .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p[2]), hi.max(p[2]))
        });
    let middle_z = (z_lo + z_hi) * 0.5;
    let glass: Vec<f32> = parts
        .iter()
        .filter(|p| p.glass && !p.cockpit)
        .flat_map(|p| p.positions)
        .map(|p| p[2])
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let glass_z = (!glass.is_empty()).then(|| glass.iter().sum::<f32>() / glass.len() as f32);
    let by_place = match glass_z {
        Some(z) if z >= middle_z => 1.0,
        _ => -1.0,
    };
    let sum = parts
        .iter()
        .filter(|p| p.glass && !p.cockpit)
        .flat_map(outward)
        .fold([0.0f32; 3], |sum, (n, a, _)| {
            std::array::from_fn(|k| sum[k] + n[k] * a)
        });
    let glass_normal = unit(sum);
    let by_normals = match glass_normal {
        Some(n) if n[2].abs() >= 0.05 => n[2].signum(),
        _ => FRAME_FRONT,
    };
    Facing {
        by_normals,
        by_place,
        glass_normal,
        middle_z,
        glass_z,
    }
}

/// A light's shape at a distance `d` from its disc's middle or its bar's
/// line, the package's frame (`light_shape` in the patched shader).
fn shape_at(light: &Light, d: f32) -> f32 {
    let r = light.size;
    let e = ((d - r * 0.55) / (r * 0.45)).clamp(0.0, 1.0);
    let core = 1.0 - e * e * (3.0 - 2.0 * e);
    let halo = HALO * (-(d - r).max(0.0) / r).exp();
    core.max(halo)
}

/// The point of the triangle `a b c` nearest `p` (Ericson's, *Real-Time
/// Collision Detection* 5.1.5).
fn nearest_on_triangle(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let at =
        |o: [f32; 3], u: [f32; 3], s: f32| -> [f32; 3] { std::array::from_fn(|k| o[k] + u[k] * s) };
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(a, ab, d1 / (d1 - d3));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return at(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let total = va + vb + vc;
    if total.abs() < 1e-12 {
        return a;
    }
    let (v, w) = (vb / total, vc / total);
    std::array::from_fn(|k| a[k] + ab[k] * v + ac[k] * w)
}

/// **How much a spot lights its part's faces turned away from it** (a
/// plate's far face, where the plate is thinner than the light's reach):
/// the most of its shape over each triangle of its part whose outward
/// normal lies more than 105 degrees from `normal`, at the triangle's
/// point nearest the light (a disc's middle, or nine points along a bar:
/// a large triangle's corners alone miss the Atlas's knees, 14).
#[must_use]
pub fn behind(part: &PartMesh<'_>, light: &Light, normal: [f32; 3]) -> f32 {
    let away = -(15.0f32.to_radians().sin());
    let along = unit(light.along).unwrap_or([1.0, 0.0, 0.0]);
    let samples: Vec<[f32; 3]> = match light.shape {
        Shape::Disc => vec![light.at],
        #[allow(clippy::cast_precision_loss)]
        Shape::Bar => (0..9)
            .map(|k| {
                let s = (k as f32 / 8.0 - 0.5) * light.length;
                std::array::from_fn(|i| light.at[i] + along[i] * s)
            })
            .collect(),
    };
    part.indices
        .chunks_exact(3)
        .filter_map(|t| oriented(part, t).map(|o| (t, o)))
        .filter(|(_, (n, _, _))| dot(*n, normal) < away)
        .filter_map(|(t, _)| {
            let c: Vec<[f32; 3]> = t
                .iter()
                .map(|&i| part.positions.get(i as usize).copied())
                .collect::<Option<_>>()?;
            let d = samples
                .iter()
                .map(|&p| {
                    let q = sub(p, nearest_on_triangle(p, c[0], c[1], c[2]));
                    dot(q, q).sqrt()
                })
                .fold(f32::MAX, f32::min);
            Some(shape_at(light, d))
        })
        .fold(0.0f32, f32::max)
}

/// Where a ray from `o` along `d` meets the triangle `a b c` (Moller and
/// Trumbore's), as its distance along `d`.
fn ray_meets(o: [f32; 3], d: [f32; 3], [a, b, c]: &[[f32; 3]; 3]) -> Option<f32> {
    let (e1, e2) = (sub(*b, *a), sub(*c, *a));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-9 {
        return None;
    }
    let t0 = sub(o, *a);
    let u = dot(t0, p) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(t0, e1);
    let v = dot(d, q) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(e2, q) / det;
    (t > 0.0).then_some(t)
}

/// **Whether a spot is seen from the way it faces**: a sight line from just
/// off it, along `toward` or 30 degrees to either side or above it, that
/// meets none of the Mech's triangles (`solid`, every part's at rest).
#[must_use]
pub fn seen_from(
    solid: &[[[f32; 3]; 3]],
    at: [f32; 3],
    normal: [f32; 3],
    toward: [f32; 3],
) -> bool {
    let up = [0.0, 1.0, 0.0];
    let across = unit(cross(up, toward)).unwrap_or([1.0, 0.0, 0.0]);
    let (c, s) = (30.0f32.to_radians().cos(), 30.0f32.to_radians().sin());
    let o: [f32; 3] = std::array::from_fn(|k| at[k] + normal[k] * 1.5);
    [
        toward,
        std::array::from_fn(|k| toward[k] * c + across[k] * s),
        std::array::from_fn(|k| toward[k] * c - across[k] * s),
        std::array::from_fn(|k| toward[k] * c + up[k] * s),
    ]
    .iter()
    .any(|d| {
        solid
            .iter()
            .all(|t| ray_meets(o, *d, t).is_none_or(|h| h < 0.5))
    })
}

/// [`propose`] by a [`Rule`].
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn propose_by(
    parts: &[PartMesh<'_>],
    albedo: &image::RgbaImage,
    rule: Rule,
) -> Vec<(Light, String)> {
    let (low, high) = parts
        .iter()
        .filter(|p| !p.cockpit)
        .flat_map(|p| p.positions)
        .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p[1]), hi.max(p[1]))
        });
    if low > high {
        return Vec::new();
    }
    let height = (high - low).max(1.0);
    let s = height / 1000.0;
    let front = match rule.front {
        FrontBy::Frame => FRAME_FRONT,
        FrontBy::Place => facing(parts).by_place,
        FrontBy::Normals => facing(parts).by_normals,
    };
    let marker = |part: &str, at: [f32; 3], size: f32| Light {
        number: None,
        part: part.to_owned(),
        at,
        colour: MARKER,
        size,
        shape: Shape::Disc,
        along: [1.0, 0.0, 0.0],
        length: 0.0,
        state: State::Always,
    };
    // Numbered groups: each one or two spots, with the rule's words, and
    // its height for the order.
    let mut groups: Vec<(f32, Vec<Light>, String)> = Vec::new();
    // The glass: a pane each side of the middle, or its middle.
    for part in parts.iter().filter(|p| p.glass && !p.cockpit) {
        let mut sides = [([0.0f32; 3], 0.0f32); 2];
        for t in part.indices.chunks_exact(3) {
            let Some(c) = t
                .iter()
                .map(|&i| part.positions.get(i as usize).copied())
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let n = cross(sub(c[1], c[0]), sub(c[2], c[0]));
            let a = dot(n, n).sqrt() * 0.5;
            let mid: [f32; 3] = std::array::from_fn(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0);
            let side = usize::from(mid[0] < 0.0);
            for (sum, m) in sides[side].0.iter_mut().zip(mid) {
                *sum += m * a;
            }
            sides[side].1 += a;
        }
        let total = sides[0].1 + sides[1].1;
        if total <= 0.0 {
            continue;
        }
        let both = sides.iter().all(|(_, a)| *a > total * 0.25);
        // On the glass itself: the middle of its nearest triangle facing
        // out to the front (a curved canopy's panes' middle is inside it).
        let faces: Vec<[f32; 3]> = outward(part)
            .into_iter()
            .filter(|(n, _, _)| n[2] * front > 0.0)
            .map(|(_, _, mid)| mid)
            .collect();
        let on_glass = |p: [f32; 3]| -> [f32; 3] {
            if !rule.glass_on_surface {
                return p;
            }
            faces
                .iter()
                .copied()
                .filter(|m| (m[0] < 0.0) == (p[0] < 0.0) || p[0].abs() < 1.0)
                .min_by(|a, b| {
                    let (da, db) = (sub(*a, p), sub(*b, p));
                    dot(da, da).total_cmp(&dot(db, db))
                })
                .unwrap_or(p)
        };
        let spots: Vec<Light> = if both {
            sides
                .iter()
                .map(|(sum, a)| marker(part.name, on_glass(sum.map(|v| v / a)), 10.0 * s.max(0.5)))
                .collect()
        } else {
            let mid: [f32; 3] = std::array::from_fn(|k| (sides[0].0[k] + sides[1].0[k]) / total);
            vec![marker(part.name, on_glass(mid), 10.0 * s.max(0.5))]
        };
        let y = spots[0].at[1];
        groups.push((
            y,
            spots,
            if rule.glass_on_surface {
                "the glass: on its face nearest its panes' middles (the eyes)"
            } else {
                "the glass: its panes' middles (the eyes)"
            }
            .to_owned(),
        ));
    }
    // The patches of every part a light sits on.
    let mut pool: Vec<(Patch, Region, Option<char>)> = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if part.glass || part.cockpit {
            continue;
        }
        let Some((region, side)) = region_of(part.name) else {
            continue;
        };
        let (bottom, top) = part
            .positions
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                (lo.min(p[1]), hi.max(p[1]))
            });
        for mut patch in patches_of(index, part, albedo) {
            let Some((score, mut why)) = scored(&patch, region, height, front) else {
                continue;
            };
            // The legs' joints: the thigh low, the shin high or low.
            let along = (patch.centre[1] - bottom) / (top - bottom).max(1.0);
            match region {
                Region::Thigh if along > 0.4 => continue,
                Region::Shin if (0.3..0.7).contains(&along) => continue,
                Region::Thigh | Region::Shin => {
                    why.push_str(if along < 0.3 {
                        ", low on the leg"
                    } else {
                        ", at the knee"
                    });
                }
                _ => {}
            }
            patch.score = score;
            patch.why = why;
            pool.push((patch, region, side));
        }
    }
    pool.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
    // Every part's triangles at rest, for the sight lines.
    let solid: Vec<[[f32; 3]; 3]> = if rule.seen_from_its_side {
        parts
            .iter()
            .filter(|p| !p.cockpit)
            .flat_map(|p| {
                p.indices.chunks_exact(3).filter_map(|t| {
                    let c = |i: u32| p.positions.get(i as usize).copied();
                    Some([c(t[0])?, c(t[1])?, c(t[2])?])
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    let apart = 0.09 * height;
    let mut taken: Vec<[f32; 3]> = Vec::new();
    let mut given: BTreeMap<Region, usize> = BTreeMap::new();
    let mut used = vec![false; pool.len()];
    let spot = |patch: &Patch| -> Light {
        let name = parts[patch.part].name;
        let size = (0.35 * patch.short).clamp(6.0 * s.max(0.5), 22.0 * s.max(0.5));
        if patch.long > 3.0 * patch.short {
            Light {
                shape: Shape::Bar,
                along: patch.axis,
                length: patch.long * 0.7,
                ..marker(name, patch.centre, (0.3 * patch.short).max(5.0 * s))
            }
        } else {
            marker(name, patch.centre, size)
        }
    };
    for k in 0..pool.len() {
        if used[k] {
            continue;
        }
        let (patch, region, side) = &pool[k];
        if given.get(region).copied().unwrap_or(0) >= quota(*region)
            || taken
                .iter()
                .any(|t| dot(sub(*t, patch.centre), sub(*t, patch.centre)).sqrt() < apart)
        {
            continue;
        }
        // A spot that would light its plate's far face is left out.
        let through = behind(&parts[patch.part], &spot(patch), patch.normal);
        if rule.behind_limit.is_some_and(|limit| through > limit) {
            continue;
        }
        // Seen from the way its words say it faces.
        if rule.seen_from_its_side {
            let toward = if patch.why.starts_with("front") {
                [0.0, 0.0, front]
            } else if patch.why.starts_with("back") {
                [0.0, 0.0, -front]
            } else {
                [patch.normal[0].signum(), 0.0, 0.0]
            };
            if !seen_from(&solid, patch.centre, patch.normal, toward) {
                continue;
            }
        }
        used[k] = true;
        // Its mirror: across `x`, on the other side's part (or its own, on
        // the middle), facing mirrored, of a like size.
        let mirror_part = match side {
            Some(_) => mirrored_name(parts[patch.part].name),
            None => Some(parts[patch.part].name.to_ascii_uppercase()),
        };
        let want = [-patch.centre[0], patch.centre[1], patch.centre[2]];
        let mirror = (patch.centre[0].abs() > 0.02 * height)
            .then_some(())
            .and(mirror_part)
            .and_then(|name| {
                (0..pool.len())
                    .filter(|&j| !used[j] && j != k)
                    .filter(|&j| parts[pool[j].0.part].name.eq_ignore_ascii_case(&name))
                    .filter(|&j| {
                        let m = &pool[j].0;
                        let d = sub(m.centre, want);
                        dot(d, d).sqrt() < 0.04 * height
                            && m.normal[0] * patch.normal[0] <= 0.05
                            && (0.6..1.67).contains(&(m.area / patch.area))
                    })
                    .min_by(|&a, &b| {
                        let da = sub(pool[a].0.centre, want);
                        let db = sub(pool[b].0.centre, want);
                        dot(da, da).total_cmp(&dot(db, db))
                    })
            });
        let mut spots = vec![spot(patch)];
        let mut why = format!("{:?}: {}, behind {through:.2}", region, patch.why);
        if let Some(j) = mirror {
            used[j] = true;
            spots.push(spot(&pool[j].0));
            taken.push(pool[j].0.centre);
            why.push_str(", mirrored");
        }
        taken.push(patch.centre);
        *given.entry(*region).or_default() += 1;
        groups.push((patch.centre[1], spots, why));
    }
    // Down the Mech: the highest first.
    groups.sort_by(|a, b| b.0.total_cmp(&a.0));
    groups
        .into_iter()
        .take(MOST_NUMBERS as usize)
        .zip(1u32..)
        .flat_map(|((_, spots, why), number)| {
            spots.into_iter().map(move |mut light| {
                light.number = Some(number);
                (light, why.clone())
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_beacons_on_the_shipped_meshes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/remake");
        for name in [
            "atlas",
            "catapult",
            "centurio",
            "commando",
            "crab",
            "isjenner",
            "kitfox",
            "panther",
            "timbrwlf",
            "statics/v_bdrope",
        ] {
            let dir = root.join(name);
            let manifest: serde_json::Value =
                serde_json::from_slice(&std::fs::read(dir.join("remake.json")).unwrap()).unwrap();
            let ship = name.starts_with("statics/");
            let meshes =
                crate::remake::glb_meshes(&std::fs::read(dir.join("model.glb")).unwrap()).unwrap();
            let (part, mesh) = meshes
                .iter()
                .find(|(part, _)| {
                    if ship {
                        part.as_str() == manifest["node"].as_str().unwrap()
                    } else {
                        part.ends_with("_HEAD")
                    }
                })
                .unwrap();
            let mut points = mesh.positions.clone();
            if !ship {
                // Before the archive node translation, in the loader's axes.
                points.iter_mut().for_each(|p| *p = vertex(*p));
            }
            let lights = beacons(part, &points, ship);
            let placed = place(name, 1, &lights, &[part]);
            assert_eq!(placed.len(), 2, "{name}");
            for lamp in placed {
                assert!(mesh.positions.contains(&lamp.from));
                assert_eq!(lamp.slots, [0]);
                assert!(!lamp.always);
                println!(
                    "beacon {name} {part} {} mesh-local {:?}",
                    lamp.number, lamp.from
                );
            }
            assert!(place(name, 1, &lights, &[]).is_empty());
            assert_eq!(word(1, true, true, AS_FLOWN), 0.0);
            assert!(word(1, false, false, AS_FLOWN) < 0.0);
        }
    }

    fn validate(source: &str, what: &str) {
        let module = wgpu::naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
    }

    /// **A block is read, placed and drawn by a patch that validates**;
    /// nothing asked is no patch and no light word; a draw's word carries
    /// its set, the reactor's state and the review's choice; the rule names
    /// regions and sides.
    #[test]
    fn a_block_is_read_placed_and_patched_and_unset_is_nothing() {
        // The lever.
        let never = |_: &str| -> Result<String, String> { panic!("no file is read") };
        assert!(matches!(asked_of(None, never), Asked::Off));
        assert!(matches!(asked_of(Some(" off "), never), Asked::Off));
        assert!(matches!(asked_of(Some(""), never), Asked::Off));
        assert!(matches!(
            asked_of(Some("candidates"), never),
            Asked::Candidates
        ));
        let text = r#"{"_note": "his pick", "Atlas": {"lights": [
            {"part": "AT1_HEAD", "at": [10, 1500, 120], "colour": [255, 40, 20], "size": 8, "state": "always", "number": 3},
            {"part": "AT1_LARM", "at": [300, 1100, 80], "shape": "bar", "along": [0, 2, 0], "length": 60},
            {"part": "AT1_NONE", "at": [0, 0, 0]}
        ]}}"#;
        let file = file_of(text).expect("the file reads");
        let atlas = &file["atlas"];
        assert_eq!(file.len(), 1, "a note is skipped");
        assert_eq!(atlas[0].state, State::Always);
        assert_eq!(
            (atlas[1].state, atlas[1].colour, atlas[1].shape),
            (State::Reactor, DEFAULT_COLOUR, Shape::Bar)
        );
        assert_eq!(
            block_of(
                &entry_json(&atlas[0])
                    .as_object()
                    .map(|_| serde_json::json!({"lights": [entry_json(&atlas[0])]}))
                    .unwrap()
            )
            .unwrap()[0],
            atlas[0],
            "written as read"
        );
        assert!(file_of(r#"{"atlas": {"lights": [{"part": "X"}]}}"#).is_err());
        assert!(asked_of(Some("x.json"), |_| Ok("{".to_owned())).eq_off());
        // Placed on every slot of its part, in vertex space; the unnamed
        // part's left out.
        let slots = ["AT1_HEAD", "AT1_LARM", "AT1_HEAD"];
        let placed = place("atlas", 2, atlas, &slots);
        assert_eq!(placed.len(), 2);
        assert_eq!(placed[0].slots, vec![0, 2]);
        assert_eq!(placed[0].from, [-10.0, 1500.0, -120.0]);
        assert_eq!(placed[0].from, placed[0].to, "a disc is one point");
        assert_eq!(
            (placed[1].from[1], placed[1].to[1]),
            (1070.0, 1130.0),
            "a bar along its axis"
        );
        // The word.
        assert_eq!(word(0, true, false, AS_FLOWN), 0.0, "no set");
        assert_eq!(word(2, true, true, AS_FLOWN), 0.0, "a wreck");
        assert_eq!(word(2, true, false, NONE), 0.0);
        assert_eq!(word(2, true, false, AS_FLOWN), 2.0);
        assert_eq!(word(2, false, false, AS_FLOWN), -2.0, "the reactor down");
        assert_eq!(word(2, true, false, BIT + 1), 2.0 + 64.0 * 4.0);
        // The patch: on the glow patch's text alone; it validates.
        let source = crate::hardware::remade::filled_for_tests();
        assert_eq!(patched(&source, &placed), None, "not without the glow row");
        let glow = super::super::mech_glow::patched(
            &source,
            &super::super::mech_glow::levers_of(|_| None, None),
            None,
        )
        .expect("the glow patch");
        let lit = patched(&glow, &placed).expect("the lights' patch");
        assert!(lit.contains("if light_set == 2u && (slot == 0u || slot == 2u) && (running || true) && lit_number(choice, 3u)"));
        validate(&lit, "the lights' patch");
        validate(
            &patched(&glow, &[]).expect("no lights"),
            "the patch with none",
        );
        if let Some(welded) = super::super::remade::weld_patched(&lit) {
            validate(&welded, "the lights' patch welded");
        }
        // The rule's names.
        assert_eq!(region_of("AT1_HEAD"), Some((Region::Body, None)));
        assert_eq!(region_of("AT1_LARM"), Some((Region::Arm, Some('L'))));
        assert_eq!(region_of("KF1_RHIP"), Some((Region::Hips, Some('R'))));
        assert_eq!(region_of("AT1RULEG"), Some((Region::Thigh, Some('R'))));
        assert_eq!(region_of("AT1LLLEG"), Some((Region::Shin, Some('L'))));
        assert_eq!(region_of("AT1WINSH"), None);
        assert_eq!(region_of("AT1LFTOE"), None);
        assert_eq!(mirrored_name("AT1_LARM").as_deref(), Some("AT1_RARM"));
        assert_eq!(mirrored_name("AT1RLLEG").as_deref(), Some("AT1LLLEG"));
    }

    /// **Every remade chassis's front, a row each** (ADR 0261 amended): the
    /// front as the turnaround's views show it, `-z` on all nine, is the
    /// rule's ([`FrontBy::Frame`]); beside it what the first rule read (the
    /// glass's side of the box's middle: wrong on the Commando, the Crab and
    /// the Panther) and what the glass's normals read (wrong on the
    /// Catapult), with the figures; and each rule's candidates printed (their
    /// facing words and how much each lights its plate's far face). The rule
    /// as it stands proposes no spot past [`BEHIND_LIMIT`] behind.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn every_remade_chassis_faces_its_frames_way() {
        // (chassis, the front's sign as the views show it, the first rule's
        // reading, the glass's normals' reading)
        const TABLE: [(&str, f32, f32, f32); 9] = [
            ("atlas", -1.0, -1.0, -1.0),
            ("catapult", -1.0, -1.0, 1.0),
            ("centurio", -1.0, -1.0, -1.0),
            ("commando", -1.0, 1.0, -1.0),
            ("crab", -1.0, 1.0, -1.0),
            ("isjenner", -1.0, -1.0, -1.0),
            ("kitfox", -1.0, -1.0, -1.0),
            ("panther", -1.0, 1.0, -1.0),
            ("timbrwlf", -1.0, -1.0, -1.0),
        ];
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let mut wrong = Vec::new();
        for (chassis, want, place, normals) in TABLE {
            let model = mercs_assets::chassis_model::geometry(&bytes, chassis, 1);
            let package =
                crate::remake::load(&crate::remake::root().join(chassis), chassis, &model).unwrap();
            let parts: Vec<PartMesh<'_>> = package
                .parts
                .iter()
                .map(|part| PartMesh {
                    name: model.part_names.get(part.index).map_or("", String::as_str),
                    glass: part.glass,
                    cockpit: part.cockpit,
                    positions: &part.positions,
                    normals: &part.normals,
                    uvs: &part.uvs,
                    indices: &part.indices,
                })
                .collect();
            let f = facing(&parts);
            println!(
                "front: {chassis:9} views {want:+.0} rule {FRAME_FRONT:+.0} first rule {:+.0} glass normals {:+.0} | glass normal {:?} | box middle z {:.0} glass z {:?}",
                f.by_place,
                f.by_normals,
                f.glass_normal
                    .map(|n| n.map(|v| (v * 100.0).round() / 100.0)),
                f.middle_z,
                f.glass_z.map(f32::round),
            );
            if (FRAME_FRONT, f.by_place, f.by_normals) != (want, place, normals) {
                wrong.push(chassis);
            }
            for (name, rule) in [("first", RULE_BEFORE), ("now", RULE)] {
                let proposed = propose_by(&parts, &package.albedo, rule);
                for (light, why) in &proposed {
                    println!(
                        "front: {chassis:9} {name:5} {:2} {:9} ({:.0}, {:.0}, {:.0}) {why}",
                        light.number.unwrap_or(0),
                        light.part,
                        light.at[0],
                        light.at[1],
                        light.at[2]
                    );
                    if name == "now" {
                        let behind: f32 = why
                            .rsplit("behind ")
                            .next()
                            .and_then(|v| v.split(',').next())
                            .and_then(|v| v.trim().parse().ok())
                            .unwrap_or(0.0);
                        assert!(behind <= BEHIND_LIMIT, "{chassis}: {why}");
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "a row differs: {wrong:?}");
    }

    impl Asked {
        fn eq_off(&self) -> bool {
            matches!(self, Asked::Off)
        }
    }
}

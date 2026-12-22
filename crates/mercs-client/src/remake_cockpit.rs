//! **A remade chassis's cockpit interior** (ADR 0044, step 4): read from its
//! package and validated, for [`crate::hardware::interior`] to hold.
//!
//! **Optional in a package**: `cockpit.json`, `cockpit.glb`,
//! `cockpit-ao.png` and `cockpit-decals.png` beside the Mech's own files,
//! written by `tools/remake/cockpit_bake.py`. A package without them has no
//! interior, and the cockpit keeps the archive's shell; one whose interior
//! fails validation says why once, and does the same.
//!
//! **About the eye, in the archive's model axes**, like the rest of the
//! package carrying no archive numbers: the runtime puts the eye where the
//! player's archive has it, as it does the shell's (`Client::cockpit_faces`).
//! The movers (the throttle's lever, the stick's grip) are in the model's
//! frame at rest, with the pivot and axis each turns about.
use crate::hardware::interior::{self as device, GlowCard, Practical, Surface, Vertex};
use crate::remake;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

pub const FORMAT: &str = "mercs-remake-cockpit/1";
/// An interior's ceilings: the owner's budget (about 70,000 triangles,
/// `docs/PLAN_COCKPIT_INTERIOR.md`), with room over the Catapult's 69,096.
const MAX_TRIANGLES: usize = 80_000;
/// The parts, in the device's order: the name each is exported under.
pub const PARTS: [&str; device::PARTS] = ["interior", "THROTTLE_lever", "STICK_grip", "glass"];

/// **The surfaces, as `cockpit_bake.py` numbers them**: `cockpit_kit.py`'s
/// paints in its names' order (linear colours: paint, bare metal, the
/// paint's roughness and metallic, wear, grime), then the lit kinds, which
/// the shader draws from the face's glow and the decals, then the Clan
/// family's clean finishes (the kit's `FINISHES`, in their names' order:
/// their colour over itself, no wear, no grime; the Timber Wolf's glass
/// cockpit). A package names its own surfaces and [`load`] reads them by
/// name, so one baked before the finishes, or using none, loads as it did.
/// A test holds this table to the kit's.
pub const SURFACES: [(&str, Surface); device::SURFACES] = [
    (
        "bezel",
        paint(
            [0.016, 0.017, 0.018],
            [0.30, 0.30, 0.31],
            0.42,
            0.5,
            0.5,
            0.5,
        ),
    ),
    (
        "grip",
        paint(
            [0.034, 0.035, 0.036],
            [0.16, 0.16, 0.16],
            0.78,
            0.0,
            0.35,
            0.7,
        ),
    ),
    (
        "guard",
        paint([0.20, 0.025, 0.018], [0.40, 0.40, 0.40], 0.5, 0.1, 1.0, 0.7),
    ),
    (
        "hazard",
        paint([0.30, 0.23, 0.035], [0.40, 0.40, 0.40], 0.55, 0.1, 1.0, 0.8),
    ),
    (
        "hose_blue",
        paint([0.025, 0.05, 0.12], [0.05, 0.08, 0.14], 0.6, 0.0, 0.2, 0.7),
    ),
    (
        "hose_grey",
        paint([0.20, 0.20, 0.19], [0.25, 0.25, 0.24], 0.6, 0.0, 0.2, 0.8),
    ),
    (
        "hose_red",
        paint([0.16, 0.03, 0.02], [0.2, 0.05, 0.04], 0.6, 0.0, 0.2, 0.7),
    ),
    (
        "hull",
        paint(
            [0.040, 0.043, 0.046],
            [0.42, 0.42, 0.43],
            0.55,
            0.25,
            0.9,
            0.8,
        ),
    ),
    (
        "panel",
        paint(
            [0.060, 0.064, 0.056],
            [0.40, 0.40, 0.40],
            0.62,
            0.1,
            0.7,
            0.9,
        ),
    ),
    (
        "rubber",
        paint(
            [0.013, 0.013, 0.014],
            [0.03, 0.03, 0.03],
            0.85,
            0.0,
            0.1,
            0.6,
        ),
    ),
    (
        "seat",
        paint(
            [0.030, 0.028, 0.026],
            [0.05, 0.05, 0.05],
            0.8,
            0.0,
            0.2,
            0.9,
        ),
    ),
    (
        "steel",
        paint([0.30, 0.30, 0.31], [0.55, 0.55, 0.56], 0.32, 1.0, 0.3, 0.6),
    ),
    (
        "webbing",
        paint(
            [0.050, 0.052, 0.042],
            [0.07, 0.07, 0.06],
            0.9,
            0.0,
            0.15,
            0.6,
        ),
    ),
    ("glow", LIT),
    ("decal", LIT),
    ("print", LIT),
    ("screen", LIT),
    ("brushed", clean([0.72, 0.73, 0.75], 0.24, 1.0)),
    ("fabric", clean([0.018, 0.019, 0.022], 0.85, 0.0)),
    ("gloss", clean([0.008, 0.009, 0.011], 0.12, 0.0)),
    ("harness", clean([0.034, 0.037, 0.045], 0.72, 0.0)),
    ("satin", clean([0.040, 0.043, 0.050], 0.36, 0.25)),
    ("signal red", clean([0.32, 0.018, 0.012], 0.2, 0.0)),
    ("signal yellow", clean([0.75, 0.48, 0.02], 0.3, 0.0)),
];
const LIT: Surface = paint([0.0; 3], [0.0; 3], 0.3, 0.0, 0.0, 0.0);

/// A clean finish: its colour over itself, no wear and no grime, which the
/// shader draws unmottled.
const fn clean(colour: [f32; 3], rough: f32, metallic: f32) -> Surface {
    paint(colour, colour, rough, metallic, 0.0, 0.0)
}

const fn paint(
    paint: [f32; 3],
    metal: [f32; 3],
    rough: f32,
    metallic: f32,
    wear: f32,
    grime: f32,
) -> Surface {
    Surface {
        paint,
        metal,
        rough,
        metallic,
        wear,
        grime,
    }
}

/// A part the runtime turns: about `pivot` (about the eye, the archive's
/// axes), about `axis`. Turned by `cockpit_instruments` (the plan's step 5).
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub pivot: [f32; 3],
    pub axis: [f32; 3],
}

/// A validated interior: its corners, its indices (the opaque parts first,
/// the glass from `glass_from`), its maps, and what the runtime drives.
pub struct Interior {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub glass_from: u32,
    pub triangles: usize,
    // What the runtime drives (`cockpit_instruments`, the plan's step 5):
    // the controls, the channels by name (a face's number is its place
    // here plus one) and each screen's rectangle of the decals.
    pub movers: BTreeMap<String, Mover>,
    pub channels: Vec<String>,
    pub screens: BTreeMap<String, [f32; 4]>,
    /// Each driven lamp's legend, by its channel's name: the rectangle of
    /// the decals its lens shows, which the runtime writes its words into.
    pub legends: BTreeMap<String, [f32; 4]>,
    pub occlusion: image::RgbaImage,
    pub decals: image::RgbaImage,
    /// The lights inside: its lit faces gathered ([`practicals`]) and the
    /// layout's own.
    pub practicals: Vec<Practical>,
    /// Every lit face's glow card.
    pub glows: Vec<GlowCard>,
    /// **Where the pilot's eye stands from the archive's**, archive units
    /// in the archive's axes (to the Mech's left, up, ahead; none where the
    /// package names none): the package is about that eye, and the cockpit
    /// view's camera stands there. `cockpit.json` names it as `eye_raise`,
    /// a height up alone (the Timber Wolf's 50, the owner, 2026-10-30: a
    /// level view out under its high canopy), or as `eye_offset`, all
    /// three (the owner, 2026-11-22: a remade head built lower than the
    /// archive's leaves the archive's eye outside it, the Panther's a unit
    /// ahead of its visor; and the Atlas's pilot sits behind one of its
    /// skull's eyes, not in the crown between them). The view's alone: the
    /// simulation aims from the archive's eye.
    pub eye_offset: [f32; 3],
    /// **The cockpit's family** (`cockpit.json`'s `style`, the Inner
    /// Sphere's where it names none): which pages its screens show, the
    /// screens keeping their names (the owner, 2026-10-31: the Clan switch,
    /// `"style": "clan"`, written by the layout).
    pub style: Style,
    /// **The target stays on the HUD** (`cockpit.json`'s `target_on_hud`,
    /// not where it names none): the cockpit's target display stands aside
    /// from the view ahead (the Jenner's, on its left wall; the owner,
    /// 2026-11-23), so the Active mode leaves the target's panel on the HUD
    /// and the left display shows the mission's pages
    /// (`cockpit_modes::Placement::of_cockpit`, `pages_for`).
    pub target_on_hud: bool,
    /// **The weapons table at the HUD's bottom left** (`cockpit.json`'s
    /// `weapons_low_left`, not where it names none): the cockpit's displays
    /// stand in the view's top right (the Atlas's column; the owner,
    /// 2026-11-24), where Active draws the HUD's weapons table, so Active
    /// draws it at the bottom left
    /// (`cockpit_modes::Placement::weapons_low_left`); Quiet as ever.
    pub weapons_low_left: bool,
    /// **The radio's readout dimmed** (`cockpit.json`'s `comms_level`, more
    /// than 0 and at most 1; 1 where it names none): the comms panel's
    /// screen drawn at that share of its alpha. The Centurion's, hung
    /// overhead under the HUD's weapons table (the owner, 2026-12-04: "dim
    /// the display of the radio a bit").
    pub comms_level: f32,
    /// **Parts of the own Mech not drawn from the seat** (`cockpit.json`'s
    /// `hidden_from_seat`, none where it names none): parts that turn
    /// against the cabin and pass through it. The Kit Fox's hip housings
    /// (the owner, 2026-12-01: "partially visible inside of the cockpit
    /// while looking to the sides and turning") stand beside the body 9
    /// under the eye, on the legs: from a torso twist of 25 degrees one
    /// enters the cabin, and it is within 20 of the eye by 90, as it passes
    /// through the torso itself in the archive's model. Hidden as the part
    /// that carries the eye is, while the interior is drawn.
    pub hidden_from_seat: Vec<String>,
    /// **Which display a Clan cockpit's three dash screens are**
    /// (`cockpit.json`'s `display`, the Timber Wolf's band where it names
    /// none): their pages are laid out for it (`clan_pages`).
    pub display: ClanDisplay,
    /// **The displays over a Clan cockpit's window** (`cockpit.json`'s
    /// `overhead`, none where it names none), by their design in the kit
    /// (`cockpit_kit.OVERHEAD`): their pages are laid out for it
    /// (`clan_pages::overhead`).
    pub overhead: Option<ClanOverhead>,
}

/// **A design of the displays over a Clan cockpit's window.** The kit holds
/// two more, `hoods` and `ribbon`, kept for other Mechs (the owner,
/// 2026-12-23: "They may well be handy in future"); they have no pages yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClanOverhead {
    /// The Warhawk's (`"overhead": "keystone"`): a wing for each arm and the
    /// scope between them, reaching down between the HUD's boxes.
    Keystone,
}

/// **A Clan cockpit's display**, for the pages its three dash screens show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ClanDisplay {
    /// The Timber Wolf's band: the large MFD and a wing either side of it.
    #[default]
    Band,
    /// The Kit Fox's brow strip (`"display": "brow"`; the owner,
    /// 2026-12-01: "a smaller curved top-mounted display that is better
    /// suited and sized to that specific role"): the scope and a pane
    /// either side of it, a third of the band's height.
    Brow,
}

/// **A cockpit's family**, for the pages its screens show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Style {
    /// The Inner Sphere's pages, as every cockpit had them before the
    /// Timber Wolf's (the Catapult's, the Commando's).
    #[default]
    InnerSphere,
    /// The Clan glass cockpit's (the Timber Wolf's band, its standby, its
    /// stack and keypad in the blue style).
    Clan,
}

/// The most a package may raise its pilot, archive units: a Mech's head is
/// about this tall.
const MAX_EYE_RAISE: f32 = 150.0;

/// The lit kinds, in [`SURFACES`]' numbering.
const GLOW: u32 = 13;
const DECAL: u32 = 14;
const SCREEN: u32 = 16;
/// Lit faces on the same channel, their centres within this of a light's
/// and facing within `PRACTICAL_FACING` (a cosine) of it, are one light: a
/// display's two triangles, a row of lamps.
const PRACTICAL_JOIN: f32 = 12.0;
const PRACTICAL_FACING: f32 = 0.7;
/// **A line of light, which gets no glow card and gives no light of its
/// own**: a lit piece not flat (its faces' mean normal, weighted as its
/// light is, shorter than `FLAT_PIECE`: 1 for a lens or a display, about 0
/// for a tube) and longer than `LINE_SPAN` across. The Timber Wolf's edge
/// light (2026-10-31): a tube's card lay in the plane of no normal in
/// particular and spread over its whole length (the frame's line round the
/// window: a blue haze across the view), and its facets, each facing its
/// own way, filled the practicals. It glows itself, as its faces' glow
/// draws it. Short and round, the stick's ready lamp keeps both; the Inner
/// Sphere cockpits' cards and lights are as they were.
const FLAT_PIECE: f32 = 0.5;
const LINE_SPAN: f32 = 12.0;
/// Glass whose triangle's centre lies within this of a lit face's is that
/// face's cover, not the canopy: on the Catapult 384 triangles, all within
/// two units, the canopy's nearest over fifteen.
const COVER_REACH: f32 = 2.5;
/// **A display's backlight**, the least a screen's image gives before its
/// strength, in its hue (`MERCS_COCKPIT_BACKLIGHT`, 0 for the image alone).
const SCREEN_BACKLIGHT: f32 = 0.1;

/// A face's centre, its normal (turned to agree with its corners') and its
/// area.
fn face(v: [&Vertex; 3]) -> ([f32; 3], [f32; 3], f32) {
    let [a, b, c] = v.map(|v| v.position);
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let mut n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let centre = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.0);
    if length <= f32::EPSILON {
        return (centre, [0.0; 3], 0.0);
    }
    n = n.map(|x| x / length);
    let corner = v[0].normal;
    if n[0] * corner[0] + n[1] * corner[1] + n[2] * corner[2] < 0.0 {
        n = n.map(|x| -x);
    }
    (centre, n, length / 2.0)
}

fn linear(byte: u8) -> f32 {
    let v = f32::from(byte) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// **The interior's lit faces, gathered into lights**: every face of a lit
/// kind, its colour its glow's (a lamp's) or its image's mean times its
/// strength (a legend, a screen: sixteen samples of the decals over the
/// face), then the strongest first, each joining a light on its channel
/// near it and facing its way or starting one; a light whose flux is a
/// thousandth of a unit or less is dropped. The lights, the brightest
/// [`device::MAX_PRACTICALS`] less `reserve`; and every one's glow card
/// (the rectangle its faces cover in their plane, its radiance).
pub fn practicals(
    vertices: &[Vertex],
    opaque: &[u32],
    decals: &image::RgbaImage,
    reserve: usize,
    backlight: f32,
) -> (Vec<Practical>, Vec<GlowCard>) {
    let (w, h) = (decals.width() as f32, decals.height() as f32);
    let mut lit = Vec::new();
    for tri in opaque.chunks_exact(3) {
        let v = [0, 1, 2].map(|k| &vertices[tri[k] as usize]);
        let surface = v[0].word & 0xFF;
        if ![GLOW, DECAL, SCREEN].contains(&surface) {
            continue;
        }
        let (centre, normal, area) = face(v);
        if area <= 0.0 {
            continue;
        }
        let colour = if surface == GLOW {
            [v[0].glow[0], v[0].glow[1], v[0].glow[2]]
        } else {
            let mut sum = [0.0f32; 3];
            let mut count = 0.0;
            for i in 0..4 {
                for j in 0..4 - i {
                    let (s, t) = ((i as f32 + 0.33) / 4.0, (j as f32 + 0.33) / 4.0);
                    let uv: [f32; 2] = std::array::from_fn(|k| {
                        v[0].decal[k] * (1.0 - s - t) + v[1].decal[k] * s + v[2].decal[k] * t
                    });
                    let x = (uv[0] * w).clamp(0.0, w - 1.0) as u32;
                    let y = (uv[1] * h).clamp(0.0, h - 1.0) as u32;
                    let p = decals.get_pixel(x, y);
                    for (k, total) in sum.iter_mut().enumerate() {
                        *total += linear(p[k]);
                    }
                    count += 1.0;
                }
            }
            let mean = sum.map(|c| c / count);
            // **A display's backlight**: however dark its image, a screen
            // gives the light of a lit display in its image's hue, as a
            // real one's backlight does (the owner, 2026-09-28: the screens
            // should throw light; the placeholders' means are about a
            // fiftieth of a lamp's). A legend's is its image's.
            let brightest = mean.iter().copied().fold(0.0f32, f32::max);
            let lit = if surface == SCREEN && brightest > 1e-4 && brightest < backlight {
                mean.map(|c| c / brightest * backlight)
            } else {
                mean
            };
            lit.map(|c| c * v[0].glow[0])
        };
        let corners = v.map(|v| v.position);
        // A screen's middle in the screen atlas, which its card finds its
        // display's state by.
        let screen: Option<[f32; 2]> = (surface == SCREEN).then(|| {
            std::array::from_fn(|k| (v[0].decal[k] + v[1].decal[k] + v[2].decal[k]) / 3.0)
        });
        lit.push((
            centre,
            normal,
            area,
            colour,
            v[0].word >> device::CHANNEL_SHIFT,
            corners,
            screen,
        ));
    }
    lit.sort_by(|a, b| (luminance(b.3) * b.2).total_cmp(&(luminance(a.3) * a.2)));
    /// A light's running sums: its position and normal weighted by flux.
    struct Gathered {
        at: [f32; 3],
        normal: [f32; 3],
        area: f32,
        flux: [f32; 3],
        weight: f32,
        channel: u32,
        corners: Vec<[f32; 3]>,
        /// Its screen faces' places in the screen atlas.
        screens: Vec<[f32; 2]>,
    }
    let unit = |n: [f32; 3]| {
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        n.map(|x| x / length)
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // Gathered into lights across channels, since each is paid for per
    // fragment (a gauge's 27 arc segments are one light, not 27); the plan's
    // step 5 powers a light by its strongest face's channel. The glow cards
    // are gathered apart, below, by the pieces the faces make; a line of
    // light's faces ([`FLAT_PIECE`]) give none.
    let gather = |line: &[bool]| {
        let mut lights: Vec<Gathered> = Vec::new();
        for (i, &(centre, normal, area, colour, channel, corners, screen)) in lit.iter().enumerate()
        {
            if line[i] {
                continue;
            }
            let weight = (luminance(colour) * area).max(1e-6);
            let joined = lights.iter_mut().find(|l| {
                distance(l.at.map(|x| x / l.weight), centre) < PRACTICAL_JOIN
                    && dot(unit(l.normal), normal) > PRACTICAL_FACING
            });
            let flux = colour.map(|c| c * area);
            match joined {
                Some(l) => {
                    for k in 0..3 {
                        l.at[k] += centre[k] * weight;
                        l.normal[k] += normal[k] * weight;
                        l.flux[k] += flux[k];
                    }
                    l.area += area;
                    l.weight += weight;
                    l.corners.extend(corners);
                    l.screens.extend(screen);
                }
                None => lights.push(Gathered {
                    at: centre.map(|x| x * weight),
                    normal: normal.map(|x| x * weight),
                    area,
                    flux,
                    weight,
                    channel,
                    corners: corners.to_vec(),
                    screens: screen.into_iter().collect(),
                }),
            }
        }
        lights.retain(|l| luminance(l.flux) > 1e-3);
        lights.sort_by(|a, b| luminance(b.flux).total_cmp(&luminance(a.flux)));
        lights
    };
    // **The glow cards, a piece each**: faces that share a corner are one
    // piece (a button's legend, a lamp's lens, a display), so two rows of
    // lamps side by side are two rows of halos, not one rectangle round both
    // (the owner, 2026-09-28, on `cockpit-inside6`).
    let key = |c: [f32; 3]| c.map(|x| (x * 20.0).round() as i64);
    let mut parent: Vec<usize> = (0..lit.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    // On one channel: displays butted edge to edge (the Timber Wolf's band,
    // its three screens sharing their edges) are each its own card.
    let mut first: std::collections::HashMap<([i64; 3], u32), usize> = Default::default();
    for (i, face) in lit.iter().enumerate() {
        for &c in &face.5 {
            let j = *first.entry((key(c), face.4)).or_insert(i);
            let (a, b) = (root(&mut parent, i), root(&mut parent, j));
            parent[a] = b;
        }
    }
    let mut pieces: std::collections::BTreeMap<usize, Gathered> = Default::default();
    for (i, &(centre, normal, area, colour, channel, corners, screen)) in lit.iter().enumerate() {
        let weight = (luminance(colour) * area).max(1e-6);
        let r = root(&mut parent, i);
        let g = pieces.entry(r).or_insert(Gathered {
            at: [0.0; 3],
            normal: [0.0; 3],
            area: 0.0,
            flux: [0.0; 3],
            weight: 0.0,
            channel,
            corners: Vec::new(),
            screens: Vec::new(),
        });
        for k in 0..3 {
            g.at[k] += centre[k] * weight;
            g.normal[k] += normal[k] * weight;
            g.flux[k] += colour[k] * area;
        }
        g.area += area;
        g.weight += weight;
        g.corners.extend(corners);
        g.screens.extend(screen);
    }
    let is_line = |l: &Gathered| {
        let n = l.normal;
        let flat = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() >= FLAT_PIECE * l.weight;
        let span = (0..3)
            .map(|k| {
                let (lo, hi) = l.corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| {
                    (lo.min(c[k]), hi.max(c[k]))
                });
                hi - lo
            })
            .fold(0.0f32, f32::max);
        !flat && span > LINE_SPAN
    };
    let line: Vec<bool> = (0..lit.len())
        .map(|i| is_line(&pieces[&root(&mut parent, i)]))
        .collect();
    let cards = pieces
        .values()
        .filter(|l| luminance(l.flux) > 1e-3 && !is_line(l))
        .map(|l| {
            let normal = unit(l.normal);
            let at = l.at.map(|x| x / l.weight);
            let helper = if normal[1].abs() < 0.9 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let right = unit([
                helper[1] * normal[2] - helper[2] * normal[1],
                helper[2] * normal[0] - helper[0] * normal[2],
                helper[0] * normal[1] - helper[1] * normal[0],
            ]);
            let up = [
                normal[1] * right[2] - normal[2] * right[1],
                normal[2] * right[0] - normal[0] * right[2],
                normal[0] * right[1] - normal[1] * right[0],
            ];
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for c in &l.corners {
                let d = [c[0] - at[0], c[1] - at[1], c[2] - at[2]];
                for (k, axis) in [right, up].into_iter().enumerate() {
                    let t = dot(d, axis);
                    lo[k] = lo[k].min(t);
                    hi[k] = hi[k].max(t);
                }
            }
            let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            GlowCard {
                centre: std::array::from_fn(|k| at[k] + right[k] * mid[0] + up[k] * mid[1]),
                right,
                up,
                normal,
                half: [(hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0],
                radiance: l.flux.map(|f| f / l.area),
                channel: l.channel,
                screen: middle(&l.screens),
            }
        })
        .collect();
    let mut out: Vec<Practical> = gather(&line)
        .into_iter()
        .map(|l| Practical {
            position: l.at.map(|x| x / l.weight),
            normal: unit(l.normal),
            flux: l.flux,
            area: l.area,
            channel: l.channel,
            placed: false,
            screen: middle(&l.screens),
        })
        .collect();
    out.truncate(device::MAX_PRACTICALS.saturating_sub(reserve));
    (out, cards)
}

/// The middle of places in the screen atlas, `None` for none: where a
/// light or a card gathered from a display finds that display's state.
fn middle(places: &[[f32; 2]]) -> Option<[f32; 2]> {
    if places.is_empty() {
        return None;
    }
    let n = places.len() as f32;
    Some(std::array::from_fn(|k| {
        places.iter().map(|p| p[k]).sum::<f32>() / n
    }))
}

/// **Which glass covers a lit face** (a display's, a lamp's), by
/// [`COVER_REACH`], rather than being the canopy: the vertices to mark.
fn covers(vertices: &[Vertex], opaque: &[u32], glass: &[u32]) -> Vec<u32> {
    let centres: Vec<[f32; 3]> = opaque
        .chunks_exact(3)
        .map(|t| [0, 1, 2].map(|k| &vertices[t[k] as usize]))
        .filter(|v| [GLOW, DECAL, SCREEN].contains(&(v[0].word & 0xFF)))
        .map(|v| face(v).0)
        .collect();
    glass
        .chunks_exact(3)
        .filter(|t| {
            let c = face([0, 1, 2].map(|k| &vertices[t[k] as usize])).0;
            centres.iter().any(|&l| distance(l, c) < COVER_REACH)
        })
        .flatten()
        .copied()
        .collect()
}

/// **The interior for a chassis**, read once and kept: `None` where its
/// package has none or it failed validation, which is said once.
pub fn interior(chassis: &str) -> Option<Arc<Interior>> {
    type Loaded = BTreeMap<String, Option<Arc<Interior>>>;
    static CACHE: OnceLock<Mutex<Loaded>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let chassis = chassis.to_ascii_lowercase();
    if let Some(found) = cache.lock().unwrap().get(&chassis) {
        return found.clone();
    }
    let loaded = match load(&remake::root().join(&chassis)) {
        Ok(Some(interior)) => {
            println!(
                "remake: {chassis}'s cockpit drawn from its package, {} triangles, {} lights inside ({} display covers' corners)",
                interior.triangles,
                interior.practicals.len(),
                interior
                    .vertices
                    .iter()
                    .filter(|v| v.word & device::COVER != 0)
                    .count()
            );
            if !interior.hidden_from_seat.is_empty() {
                println!(
                    "remake: {chassis}'s cockpit hides {} from the seat (they pass through the cabin as the torso turns)",
                    interior.hidden_from_seat.join(", ")
                );
            }
            if std::env::var("MERCS_COCKPIT_TRACE").is_ok() {
                for p in &interior.practicals {
                    println!("remake: a light inside {p:?}");
                }
            }
            Some(Arc::new(interior))
        }
        Ok(None) => None,
        Err(why) => {
            println!("remake: {chassis}'s cockpit keeps the archive's shell: {why}");
            None
        }
    };
    cache.lock().unwrap().insert(chassis, loaded.clone());
    loaded
}

/// **Named rectangles of the decals** (`screens`, `legends`), each
/// `[u0, v0, u1, v1]` inside them; none where the manifest has no such key.
fn rectangles(value: &Value, what: &str) -> Result<BTreeMap<String, [f32; 4]>, String> {
    let mut out = BTreeMap::new();
    for (name, rect) in value.as_object().into_iter().flatten() {
        let r: Vec<f32> = rect
            .as_array()
            .filter(|r| r.len() == 4)
            .ok_or(format!("the {what} {name} is not a rectangle"))?
            .iter()
            .filter_map(Value::as_f64)
            .map(|v| v as f32)
            .collect();
        if r.len() != 4 || r.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(format!("the {what} {name} is not in the decals"));
        }
        out.insert(name.clone(), [r[0], r[1], r[2], r[3]]);
    }
    Ok(out)
}

fn triple(value: &Value, what: &str) -> Result<[f32; 3], String> {
    let a = value
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or(format!("{what} is not three numbers"))?;
    let mut out = [0.0; 3];
    for (o, v) in out.iter_mut().zip(a) {
        *o = v.as_f64().ok_or(format!("{what} is not three numbers"))? as f32;
        if !o.is_finite() {
            return Err(format!("{what} is not finite"));
        }
    }
    Ok(out)
}

/// **Read and validate a package's interior**; `Ok(None)` where it has none.
pub fn load(dir: &Path) -> Result<Option<Interior>, String> {
    if !dir.join("cockpit.json").is_file() {
        return Ok(None);
    }
    let manifest: Value = serde_json::from_slice(&remake::read(dir, "cockpit.json", 1024 * 1024)?)
        .map_err(|e| format!("cockpit.json: {e}"))?;
    if manifest["format"] != FORMAT {
        return Err(format!("cockpit.json is not {FORMAT}"));
    }
    let names: Vec<&str> = manifest["surfaces"]
        .as_array()
        .ok_or("cockpit.json names no surfaces")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    // Each of the package's surfaces is the table's of its name.
    let surfaces: Vec<u32> = names
        .iter()
        .map(|name| {
            SURFACES
                .iter()
                .position(|(known, _)| known == name)
                .map(|i| i as u32)
                .ok_or_else(|| format!("cockpit.json's surface {name} is not the shader's"))
        })
        .collect::<Result<_, _>>()?;
    let channels: Vec<String> = manifest["channels"]
        .as_array()
        .ok_or("cockpit.json names no channels")?
        .iter()
        .map(|c| {
            c.as_str()
                .map(str::to_owned)
                .ok_or("a channel is not a name")
        })
        .collect::<Result<_, _>>()?;
    // A face's channel is its place plus one; the last is the warning
    // light's ([`device::WARNING_CHANNEL`]).
    if channels.len() >= device::WARNING_CHANNEL {
        return Err(format!(
            "cockpit.json names {} channels, the shader {}",
            channels.len(),
            device::WARNING_CHANNEL - 1
        ));
    }
    let screens = rectangles(&manifest["screens"], "screen")?;
    let legends = rectangles(&manifest["legends"], "legend")?;
    let mut movers = BTreeMap::new();
    for (name, mover) in manifest["movers"].as_object().into_iter().flatten() {
        if !PARTS.contains(&name.as_str()) {
            return Err(format!("{name} is not a part that moves"));
        }
        movers.insert(
            name.clone(),
            Mover {
                pivot: triple(&mover["pivot"], "a mover's pivot")?,
                axis: triple(&mover["axis"], "a mover's axis")?,
            },
        );
    }
    let meshes = remake::glb_meshes(&remake::read(dir, "cockpit.glb", 64 * 1024 * 1024)?)?;
    if let Some(stray) = meshes.keys().find(|name| !PARTS.contains(&name.as_str())) {
        return Err(format!("cockpit.glb carries {stray}, which is not a part"));
    }
    if !meshes.contains_key("interior") {
        return Err("cockpit.glb carries no interior".into());
    }
    let mut vertices = Vec::new();
    let mut opaque = Vec::new();
    let mut glass = Vec::new();
    for (part, name) in PARTS.iter().enumerate() {
        let Some(mesh) = meshes.get(*name) else {
            continue;
        };
        let first = vertices.len() as u32;
        let count = mesh.positions.len();
        let is_glass = *name == "glass";
        let attribute = |key: &str, width: usize| -> Result<Option<&Vec<f32>>, String> {
            match mesh.extra.get(key) {
                Some(values) if values.len() == count * width => Ok(Some(values)),
                Some(_) => Err(format!("{name}: {key} does not match its vertices")),
                None if is_glass => Ok(None),
                None => Err(format!("{name} carries no {key}")),
            }
        };
        let surface = attribute("_SURFACE", 1)?;
        let edge = attribute("_EDGE", 1)?;
        let channel = attribute("_CHANNEL", 1)?;
        let glow = attribute("_GLOW", 4)?;
        if !is_glass && mesh.uvs_1.len() != count {
            return Err(format!("{name} carries no decal UVs"));
        }
        for i in 0..count {
            let s = surface.map_or(0.0, |v| v[i]);
            let c = channel.map_or(0.0, |v| v[i]);
            if s < 0.0 || s as usize >= surfaces.len() || c < 0.0 || c as usize > channels.len() {
                return Err(format!("{name}: a corner names no surface or channel"));
            }
            let mut word = surfaces[s as usize]
                | (part as u32) << device::PART_SHIFT
                | (c as u32) << device::CHANNEL_SHIFT;
            if edge.is_some_and(|v| v[i] > 0.5) {
                word |= device::EDGE;
            }
            if is_glass {
                word |= device::GLASS;
            }
            vertices.push(Vertex {
                position: mesh.positions[i],
                normal: mesh.normals[i],
                uv: mesh.uvs[i],
                decal: mesh.uvs_1.get(i).copied().unwrap_or([0.0; 2]),
                glow: glow.map_or([0.0; 4], |v| {
                    [v[i * 4], v[i * 4 + 1], v[i * 4 + 2], v[i * 4 + 3]]
                }),
                word,
            });
        }
        let into = if is_glass { &mut glass } else { &mut opaque };
        into.extend(mesh.indices.iter().map(|i| i + first));
    }
    let triangles = (opaque.len() + glass.len()) / 3;
    if triangles > MAX_TRIANGLES {
        return Err(format!(
            "cockpit.glb has {triangles} triangles, over {MAX_TRIANGLES}"
        ));
    }
    // The layout's own lights: where, which way, its colour, strength and
    // area.
    let mut placed = Vec::new();
    for light in manifest["lights"].as_array().into_iter().flatten() {
        let number = |key: &str| {
            light[key]
                .as_f64()
                .map(|v| v as f32)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or(format!("a light's {key} is not a number"))
        };
        let toward = triple(&light["toward"], "a light's direction")?;
        let length = (toward[0] * toward[0] + toward[1] * toward[1] + toward[2] * toward[2]).sqrt();
        if length <= f32::EPSILON {
            return Err("a light faces no way".into());
        }
        let (strength, area) = (number("strength")?, number("area")?.max(1e-3));
        // **A light the game drives**: `"channel": "warning"` the red
        // warning light's, dark until lit; any other name is refused.
        let channel = match light["channel"].as_str() {
            None => 0,
            Some("warning") => device::WARNING_CHANNEL as u32,
            Some(other) => {
                return Err(format!(
                    "a light's channel {other:?} is not one the game drives"
                ));
            }
        };
        placed.push(Practical {
            position: triple(&light["at"], "a light's place")?,
            normal: toward.map(|c| c / length),
            flux: triple(&light["colour"], "a light's colour")?.map(|c| c * strength * area),
            area,
            channel,
            placed: true,
            screen: None,
        });
    }
    if placed.len() > device::MAX_PRACTICALS {
        return Err("cockpit.json names too many lights".into());
    }
    for i in covers(&vertices, &opaque, &glass) {
        vertices[i as usize].word |= device::COVER;
    }
    let decals = remake::map(dir, "cockpit-decals.png")?;
    let backlight = std::env::var("MERCS_COCKPIT_BACKLIGHT")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(SCREEN_BACKLIGHT, |v| v.clamp(0.0, 1.0));
    let (mut practicals, glows) = practicals(&vertices, &opaque, &decals, placed.len(), backlight);
    practicals.extend(placed);
    let eye_offset = eye_offset_of(&manifest)?;
    let style = style_of(&manifest)?;
    let target_on_hud = match &manifest["target_on_hud"] {
        Value::Null => false,
        Value::Bool(on) => *on,
        _ => return Err("cockpit.json's target_on_hud is not true or false".into()),
    };
    let weapons_low_left = match &manifest["weapons_low_left"] {
        Value::Null => false,
        Value::Bool(on) => *on,
        _ => return Err("cockpit.json's weapons_low_left is not true or false".into()),
    };
    let comms_level = comms_level_of(&manifest)?;
    let hidden_from_seat = hidden_from_seat_of(&manifest)?;
    let display = display_of(&manifest)?;
    let overhead = overhead_of(&manifest)?;
    let glows = if style == Style::Clan && !wing_glow_kept() {
        without_wing_glows(glows, &screens)
    } else {
        glows
    };
    if style == Style::Clan {
        band_light_by_its_bar(&mut practicals, &channels);
    }
    let glass_from = opaque.len() as u32;
    let mut indices = opaque;
    indices.extend(glass);
    Ok(Some(Interior {
        eye_offset,
        style,
        target_on_hud,
        weapons_low_left,
        comms_level,
        hidden_from_seat,
        display,
        overhead,
        vertices,
        indices,
        glass_from,
        triangles,
        movers,
        channels,
        screens,
        legends,
        occlusion: remake::map(dir, "cockpit-ao.png")?,
        decals,
        practicals,
        glows,
    }))
}

/// Where a package stands its pilot's eye from the archive's
/// (`Interior::eye_offset`): its `eye_offset`, three distances of at most
/// [`MAX_EYE_RAISE`] each (to the Mech's left, up, ahead), else its
/// `eye_raise` straight up, else none. A package naming both is refused:
/// which one its cabin was fitted about would be a guess.
fn eye_offset_of(manifest: &Value) -> Result<[f32; 3], String> {
    let raise = eye_raise_of(manifest)?;
    let named = &manifest["eye_offset"];
    if named.is_null() {
        return Ok([0.0, raise, 0.0]);
    }
    if !manifest["eye_raise"].is_null() {
        return Err("cockpit.json names both eye_raise and eye_offset".into());
    }
    let parts: Vec<f32> = named
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .map(|v| v as f32)
        .collect();
    // Three entries, every one a number (a count of the numbers alone would
    // pass four entries with one not a number).
    match (named.as_array().map(Vec::len), parts.as_slice()) {
        (Some(3), &[x, y, z]) if parts.iter().all(|v| v.abs() <= MAX_EYE_RAISE) => Ok([x, y, z]),
        _ => Err("cockpit.json's eye_offset is not three distances of at most 150".into()),
    }
}

/// A package's raise of its pilot (`cockpit.json`'s `eye_raise`): none where
/// it names none, else a height from 0 to [`MAX_EYE_RAISE`].
fn eye_raise_of(manifest: &Value) -> Result<f32, String> {
    match &manifest["eye_raise"] {
        Value::Null => Ok(0.0),
        v => v
            .as_f64()
            .map(|v| v as f32)
            .filter(|v| (0.0..=MAX_EYE_RAISE).contains(v))
            .ok_or_else(|| "cockpit.json's eye_raise is not a height up to 150".into()),
    }
}

/// **The Clan band's wings give no glow card** (the owner, 2026-11-01:
/// "with that glow circle on those two displays removed"). A display's card
/// is flat, in the plane of its faces' mean, lifted `GLOW_LIFT` off it
/// (`hardware::interior`); a wing is a sheet curved round the eye (24
/// degrees of a radius of 66), so its middle stands in front of the card
/// and its ends behind it, and the card shows only where it stands clear of
/// the screen: a large soft disc over the wing's middle. Measured by its
/// lever, `MERCS_CLAN_WING_GLOW=on` (the cards kept, the picture before),
/// against the default. The MFD keeps its card, the Inner Sphere's
/// cockpits theirs (they have no Clan style). A wing still throws its light
/// (its practical).
fn without_wing_glows(glows: Vec<GlowCard>, screens: &BTreeMap<String, [f32; 4]>) -> Vec<GlowCard> {
    let wings: Vec<[f32; 4]> = ["SCREEN_dash_left", "SCREEN_dash_right"]
        .iter()
        .filter_map(|name| screens.get(*name).copied())
        .collect();
    glows
        .into_iter()
        .filter(|card| {
            // The card's middle in the decals, rows down; the rectangles
            // Blender's, v up.
            !card.screen.is_some_and(|[u, v]| {
                wings
                    .iter()
                    .any(|r| u >= r[0] && u <= r[2] && 1.0 - v >= r[1] && 1.0 - v <= r[3])
            })
        })
        .collect()
}

/// **The Clan band's three screens' channels** (`cockpit_kit.clan_band`'s
/// `band`, placed as the band's middle and its wings).
const BAND_CHANNELS: [&str; 3] = ["dash_centre/band", "dash_left/band", "dash_right/band"];

/// **The band's light in the cabin goes by its light bar** (the owner,
/// 2026-11-01: the bar's colour "also tints the light the band throws into
/// the cabin, and that light fades with the bar at power-down"). The bar is
/// a line of light and throws none of its own ([`FLAT_PIECE`]); the band's
/// three screens throw the band's (their practicals). Each light powered by
/// a band screen's channel goes by the bar's (`clan_pages::BAR_CHANNEL`) in
/// its place: as authored while the bar is the band's blue (a screen's
/// channel is never set), so the cabin is as it was; its colour's saturated
/// part in the bar's red, amber or yellow (`device::powered`); and at the
/// bar's level as it fades. Each still gives what its picture gives
/// (`display_light`). A light gathered with a screen's faces but powered by
/// a key's keeps the key's (the first build moved those too, and the cabin
/// all clear came out brighter by a level); the screens' own faces and the
/// MFD's glow card keep their screen's channel.
fn band_light_by_its_bar(practicals: &mut [Practical], channels: &[String]) {
    let channel_of = |name: &str| {
        channels
            .iter()
            .position(|c| c == name)
            .map(|i| i as u32 + 1)
    };
    let Some(bar) = channel_of(crate::clan_pages::BAR_CHANNEL) else {
        return;
    };
    let band: Vec<u32> = BAND_CHANNELS.iter().filter_map(|c| channel_of(c)).collect();
    for p in practicals {
        if !p.placed && band.contains(&p.channel) {
            p.channel = bar;
        }
    }
}

/// `MERCS_CLAN_WING_GLOW=on` keeps the wings' glow cards
/// ([`without_wing_glows`]).
fn wing_glow_kept() -> bool {
    std::env::var("MERCS_CLAN_WING_GLOW").is_ok_and(|v| v.trim() == "on")
}

/// A package's display (`Interior::display`): the band where it names none,
/// else `"brow"`; any other word is refused.
fn display_of(manifest: &Value) -> Result<ClanDisplay, String> {
    match &manifest["display"] {
        Value::Null => Ok(ClanDisplay::Band),
        Value::String(s) if s == "brow" => Ok(ClanDisplay::Brow),
        v => Err(format!("cockpit.json's display {v} is not \"brow\"")),
    }
}

/// A package's displays over the window (`Interior::overhead`): none where
/// it names none, else `"keystone"`; any other word is refused, one of the
/// kit's designs that has no pages among them.
fn overhead_of(manifest: &Value) -> Result<Option<ClanOverhead>, String> {
    match &manifest["overhead"] {
        Value::Null => Ok(None),
        Value::String(s) if s == "keystone" => Ok(Some(ClanOverhead::Keystone)),
        v => Err(format!("cockpit.json's overhead {v} is not \"keystone\"")),
    }
}

/// The parts a package hides from the seat (`Interior::hidden_from_seat`):
/// none where it names none, else its list of part names; anything else is
/// refused, so a misspelt value does not pass for "none".
fn hidden_from_seat_of(manifest: &Value) -> Result<Vec<String>, String> {
    const REFUSED: &str = "cockpit.json's hidden_from_seat is not a list of part names";
    match &manifest["hidden_from_seat"] {
        Value::Null => Ok(Vec::new()),
        Value::Array(names) => names
            .iter()
            .map(|name| name.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| REFUSED.to_owned()),
        _ => Err(REFUSED.to_owned()),
    }
}

/// A package's family (`Interior::style`): the Inner Sphere's where it
/// names none, else `"clan"`; any other word is refused, so a misspelt
/// switch is not silently the Inner Sphere's.
fn style_of(manifest: &Value) -> Result<Style, String> {
    match &manifest["style"] {
        Value::Null => Ok(Style::InnerSphere),
        Value::String(s) if s == "clan" => Ok(Style::Clan),
        v => Err(format!("cockpit.json's style {v} is not \"clan\"")),
    }
}

/// A package's radio level (`Interior::comms_level`): 1 where it names
/// none, else a number more than 0 and at most 1; anything else is refused.
fn comms_level_of(manifest: &Value) -> Result<f32, String> {
    match &manifest["comms_level"] {
        Value::Null => Ok(1.0),
        Value::Number(n) => match n.as_f64() {
            Some(level) if level > 0.0 && level <= 1.0 => Ok(level as f32),
            _ => Err(format!(
                "cockpit.json's comms_level {n} is not more than 0 and at most 1"
            )),
        },
        v => Err(format!("cockpit.json's comms_level {v} is not a number")),
    }
}

/// The device's paints, in the table's order.
pub fn surfaces() -> Vec<Surface> {
    SURFACES.iter().map(|(_, s)| *s).collect()
}

/// **What each surface is under its paint**, the runtime's (the owner,
/// 2026-09-28: metal that reads as metal, plastic for the stick and
/// throttle, the buttons and the hoses): the roughness it is drawn at (0
/// keeps the kit's) and its kind. The kit's paints are not changed, so its
/// review renders still hold; a surface not named is metal as the kit has
/// it. `rubber` is the key caps and soft keys, and the seams, looms and
/// vent slats too; `guard` the warning caps and switch guards.
/// The Clan family's: gloss and the signal colours plastic at their own
/// roughness, fabric and the harness cloth; satin and brushed metal.
const FINISHES: [(&str, f32, f32); 13] = [
    ("grip", 0.42, device::FINISH_PLASTIC),
    ("guard", 0.35, device::FINISH_PLASTIC),
    ("rubber", 0.5, device::FINISH_PLASTIC),
    ("hose_blue", 0.4, device::FINISH_PLASTIC),
    ("hose_grey", 0.4, device::FINISH_PLASTIC),
    ("hose_red", 0.4, device::FINISH_PLASTIC),
    ("seat", 0.0, device::FINISH_CLOTH),
    ("webbing", 0.0, device::FINISH_CLOTH),
    ("gloss", 0.0, device::FINISH_PLASTIC),
    ("signal red", 0.0, device::FINISH_PLASTIC),
    ("signal yellow", 0.0, device::FINISH_PLASTIC),
    ("fabric", 0.0, device::FINISH_CLOTH),
    ("harness", 0.0, device::FINISH_CLOTH),
];

/// The device's finishes, in the table's order.
pub fn finishes() -> Vec<[f32; 2]> {
    SURFACES
        .iter()
        .map(|(name, _)| {
            FINISHES
                .iter()
                .find(|(n, _, _)| n == name)
                .map_or([0.0, device::FINISH_METAL], |&(_, rough, kind)| {
                    [rough, kind]
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The radio's level is a share or none**: 1 where `cockpit.json`
    /// names none, its own where it is more than 0 and at most 1, and
    /// refused otherwise (0 would hide the readout, not dim it).
    #[test]
    fn the_radio_level_is_a_share_or_none() {
        let level = |v: Value| comms_level_of(&serde_json::json!({ "comms_level": v }));
        assert_eq!(comms_level_of(&serde_json::json!({})), Ok(1.0));
        assert_eq!(level(serde_json::json!(0.6)), Ok(0.6));
        assert_eq!(level(serde_json::json!(1)), Ok(1.0));
        assert!(level(serde_json::json!(0)).is_err());
        assert!(level(serde_json::json!(1.2)).is_err());
        assert!(level(serde_json::json!("dim")).is_err());
    }

    /// **The table is the kit's**: every paint of `cockpit_kit.py`'s
    /// `SURFACES`, in its names' order as the bake numbers them, value for
    /// value; then the bake's lit kinds.
    #[test]
    fn the_surfaces_are_the_kits() {
        let kit = include_str!("../../../tools/remake/cockpit_kit.py");
        let start = kit.find("SURFACES = {").expect("the kit's surfaces");
        let body = &kit[start..start + kit[start..].find("\n}").expect("they end")];
        let mut found = BTreeMap::new();
        for line in body.lines().skip(1) {
            let line = line.trim();
            let Some((name, rest)) = line.split_once(':') else {
                continue;
            };
            let numbers: Vec<f32> = rest
                .split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().unwrap())
                .collect();
            assert_eq!(numbers.len(), 10, "{line}");
            found.insert(name.trim().trim_matches('"').to_owned(), numbers);
        }
        let paints: Vec<&(&str, Surface)> = SURFACES.iter().take(found.len()).collect();
        assert_eq!(
            paints
                .iter()
                .map(|(n, _)| (*n).to_owned())
                .collect::<Vec<_>>(),
            found.keys().cloned().collect::<Vec<_>>()
        );
        for (name, s) in paints {
            let n = &found[*name];
            let ours = [
                s.paint[0], s.paint[1], s.paint[2], s.metal[0], s.metal[1], s.metal[2], s.rough,
                s.metallic, s.wear, s.grime,
            ];
            assert_eq!(&ours[..], &n[..], "{name}");
        }
        let bake = include_str!("../../../tools/remake/cockpit_bake.py");
        assert!(
            bake.contains(
                r#"SURFACES = sorted(kit.SURFACES) + ["glow", "decal", "print", "screen"]"#
            )
        );
        assert_eq!(
            SURFACES[found.len()..found.len() + 4]
                .iter()
                .map(|(n, _)| *n)
                .collect::<Vec<_>>(),
            ["glow", "decal", "print", "screen"]
        );
        // Then the kit's clean finishes, in their names' order: (colour,
        // roughness, metallic, coat, anisotropy, sheen).
        let start = kit.find("FINISHES = {").expect("the kit's finishes");
        let body = &kit[start..start + kit[start..].find("\n}").expect("they end")];
        let mut finishes = BTreeMap::new();
        for line in body.lines().skip(1) {
            let Some((name, rest)) = line.trim().split_once(':') else {
                continue;
            };
            let numbers: Vec<f32> = rest
                .split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().unwrap())
                .collect();
            assert_eq!(numbers.len(), 8, "{line}");
            finishes.insert(name.trim().trim_matches('"').to_owned(), numbers);
        }
        let clean = &SURFACES[found.len() + 4..];
        assert_eq!(
            clean
                .iter()
                .map(|(n, _)| (*n).to_owned())
                .collect::<Vec<_>>(),
            finishes.keys().cloned().collect::<Vec<_>>()
        );
        for (name, s) in clean {
            let n = &finishes[*name];
            assert_eq!(
                [s.paint[0], s.paint[1], s.paint[2], s.rough, s.metallic],
                [n[0], n[1], n[2], n[3], n[4]],
                "{name}"
            );
            assert_eq!(s.metal, s.paint, "{name}");
            assert_eq!([s.wear, s.grime], [0.0, 0.0], "{name}");
        }
    }

    /// Audit step: 8 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn every_remade_interior_reads() {
        // the_catapults_interior_reads
        // **The Catapult's interior reads** from the committed package, as the
        // bake writes it: every part, within the budget, its glass last.
        {
            let dir = remake::root().join("catapult");
            let interior = load(&dir).expect("it validates").expect("it has one");
            assert!(
                interior.triangles > 60_000 && interior.triangles <= MAX_TRIANGLES,
                "the_catapults_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_catapults_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_catapults_interior_reads");
            assert_eq!(
                interior.eye_offset, [0.0; 3],
                "the_catapults_interior_reads: the pilot sits at the archive's eye"
            );
            assert_eq!(
                interior.style,
                Style::InnerSphere,
                "the_catapults_interior_reads"
            );
            assert!(
                !interior.channels.is_empty(),
                "the_catapults_interior_reads"
            );
            let parts: std::collections::BTreeSet<u32> = interior
                .vertices
                .iter()
                .map(|v| (v.word >> device::PART_SHIFT) & 3)
                .collect();
            assert_eq!(parts.len(), device::PARTS, "the_catapults_interior_reads");
            // About the eye: the tub reaches below and around it, not far.
            assert!(
                interior
                    .vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() < 200.0)),
                "the_catapults_interior_reads"
            );
        }
        // the_commandos_interior_reads
        {
            let dir = remake::root().join("commando");
            let interior = load(&dir).expect("it validates").expect("it has one");
            assert!(
                interior.triangles > 50_000 && interior.triangles <= MAX_TRIANGLES,
                "the_commandos_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_commandos_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_commandos_interior_reads");
            assert_eq!(
                interior.eye_offset, [0.0; 3],
                "the_commandos_interior_reads: the pilot sits at the archive's eye"
            );
            assert_eq!(
                interior.style,
                Style::InnerSphere,
                "the_commandos_interior_reads"
            );
            assert!(
                !interior.channels.is_empty(),
                "the_commandos_interior_reads"
            );
            let parts: std::collections::BTreeSet<u32> = interior
                .vertices
                .iter()
                .map(|v| (v.word >> device::PART_SHIFT) & 3)
                .collect();
            assert_eq!(parts.len(), device::PARTS, "the_commandos_interior_reads");
            assert!(
                interior
                    .vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() < 200.0)),
                "the_commandos_interior_reads"
            );
            // The ceiling: the archive's y is up.
            assert!(
                interior.vertices.iter().any(|v| v.position[1] > 30.0),
                "the_commandos_interior_reads"
            );
        }
        // the_jenners_interior_reads
        // **The Jenner's interior reads** (the fourth chassis, 2026-11-22): a
        // vault under its windscreen about the archive's eye, every part,
        // within the budget, its glass last, closed above the eye; and the
        // jump jets' bar gauge among its channels, the Jenner's own.
        {
            let dir = remake::root().join("isjenner");
            let interior = load(&dir).expect("it validates").expect("it has one");
            assert!(
                interior.triangles > 50_000 && interior.triangles <= MAX_TRIANGLES,
                "the_jenners_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_jenners_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_jenners_interior_reads");
            assert_eq!(
                interior.eye_offset, [0.0; 3],
                "the_jenners_interior_reads: the pilot sits at the archive's eye"
            );
            assert_eq!(
                interior.style,
                Style::InnerSphere,
                "the_jenners_interior_reads"
            );
            assert!(
                interior.channels.iter().any(|c| c == "jump/bar_0"),
                "the_jenners_interior_reads"
            );
            assert!(
                !interior.target_on_hud,
                "the_jenners_interior_reads: the target on its own display"
            );
            let parts: std::collections::BTreeSet<u32> = interior
                .vertices
                .iter()
                .map(|v| (v.word >> device::PART_SHIFT) & 3)
                .collect();
            assert_eq!(parts.len(), device::PARTS, "the_jenners_interior_reads");
            assert!(
                interior
                    .vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() < 200.0)),
                "the_jenners_interior_reads"
            );
            // The ceiling, 28 over the eye: the archive's y is up.
            assert!(
                interior.vertices.iter().any(|v| v.position[1] > 25.0),
                "the_jenners_interior_reads"
            );
        }
        // the_panthers_interior_reads
        // **The Panther's interior reads** (the fifth chassis, 2026-11-23): a
        // room behind its visor about an eye 45 back and 25 down from the
        // archive's (`eye_offset`, the archive's axes: left, up, ahead), every
        // part, within the budget, its glass last, closed above the eye; and
        // the PPC's charge gauge among its channels, the Panther's own.
        {
            let dir = remake::root().join("panther");
            let interior = load(&dir).expect("it validates").expect("it has one");
            assert!(
                interior.triangles > 50_000 && interior.triangles <= MAX_TRIANGLES,
                "the_panthers_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_panthers_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_panthers_interior_reads");
            assert_eq!(
                interior.eye_offset,
                [0.0, -25.0, -45.0],
                "the_panthers_interior_reads: the pilot sits behind the visor, back and down from the archive's eye"
            );
            assert_eq!(
                interior.style,
                Style::InnerSphere,
                "the_panthers_interior_reads"
            );
            assert!(!interior.target_on_hud, "the_panthers_interior_reads");
            assert!(!interior.weapons_low_left, "the_panthers_interior_reads");
            assert!(
                interior.channels.iter().any(|c| c == "ppc/bar_0"),
                "the_panthers_interior_reads"
            );
            assert!(
                interior.channels.iter().any(|c| c == "jump/bar_0"),
                "the_panthers_interior_reads"
            );
            let parts: std::collections::BTreeSet<u32> = interior
                .vertices
                .iter()
                .map(|v| (v.word >> device::PART_SHIFT) & 3)
                .collect();
            assert_eq!(parts.len(), device::PARTS, "the_panthers_interior_reads");
            assert!(
                interior
                    .vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() < 200.0)),
                "the_panthers_interior_reads"
            );
            // The ceiling, 32 over the eye: the archive's y is up.
            assert!(
                interior.vertices.iter().any(|v| v.position[1] > 28.0),
                "the_panthers_interior_reads"
            );
        }
        // the_atlas_interior_reads
        // **The Atlas's interior reads** (the sixth chassis, 2026-11-24): a
        // room about an eye behind the skull's left eye, 80 to the left of the
        // archive's and 78 under it (`eye_offset`), every part, within the
        // budget, its glass last; its displays stand in the view's top right,
        // so Active's weapons table goes to the HUD's bottom left
        // (`weapons_low_left`); its heading strip and comms readout among its
        // channels.
        {
            let dir = remake::root().join("atlas");
            let interior = load(&dir).expect("it validates").expect("it has one");
            assert!(
                interior.triangles > 50_000 && interior.triangles <= MAX_TRIANGLES,
                "the_atlas_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_atlas_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_atlas_interior_reads");
            assert_eq!(
                interior.eye_offset,
                [80.0, -78.0, 0.0],
                "the_atlas_interior_reads: the pilot sits behind the left eye, left and down from the archive's"
            );
            assert_eq!(
                interior.style,
                Style::InnerSphere,
                "the_atlas_interior_reads"
            );
            assert!(!interior.target_on_hud, "the_atlas_interior_reads");
            assert!(interior.weapons_low_left, "the_atlas_interior_reads");
            assert!(
                interior.channels.iter().any(|c| c.starts_with("heading/")),
                "the_atlas_interior_reads"
            );
            assert!(
                interior.channels.iter().any(|c| c.starts_with("comms/")),
                "the_atlas_interior_reads"
            );
            let parts: std::collections::BTreeSet<u32> = interior
                .vertices
                .iter()
                .map(|v| (v.word >> device::PART_SHIFT) & 3)
                .collect();
            assert_eq!(parts.len(), device::PARTS, "the_atlas_interior_reads");
            // The ceiling, 44 over the eye: the archive's y is up.
            assert!(
                interior.vertices.iter().any(|v| v.position[1] > 40.0),
                "the_atlas_interior_reads"
            );
        }
        // the_crabs_interior_reads
        // **The Crab's interior reads** (2026-12-02): a room in the small
        // cupola on the hull's top rear, about an eye 20 behind the archive's
        // (`eye_offset`: the cupola's front is 46 ahead of that eye and the
        // pedals stand 62 out), every part, within the budget, its glass last;
        // the Inner Sphere's pages on a panel raised into the view's foot (the
        // owner's pick at his gate, C), the target's and the Mech's own
        // displays either side of the large one; its ceiling the cupola's,
        // 26 over the eye.
        {
            let interior = load(&remake::root().join("crab"))
                .expect("it validates")
                .expect("it has one");
            assert!(
                interior.triangles > 50_000 && interior.triangles <= MAX_TRIANGLES,
                "the_crabs_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_crabs_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_crabs_interior_reads");
            assert_eq!(
                interior.eye_offset,
                [0.0, 0.0, -20.0],
                "the_crabs_interior_reads: the pilot sits 20 behind the archive's eye"
            );
            assert_eq!(
                interior.style,
                Style::InnerSphere,
                "the_crabs_interior_reads"
            );
            assert!(!interior.target_on_hud, "the_crabs_interior_reads");
            for screen in [
                "SCREEN_dash_centre",
                "SCREEN_dash_left",
                "SCREEN_dash_right",
            ] {
                assert!(
                    interior.screens.contains_key(screen),
                    "the_crabs_interior_reads: {screen}"
                );
            }
            assert!(
                interior.channels.iter().any(|c| c.starts_with("speed/")),
                "the_crabs_interior_reads"
            );
            assert!(
                interior
                    .vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() < 200.0)),
                "the_crabs_interior_reads"
            );
            let top = interior
                .vertices
                .iter()
                .map(|v| v.position[1])
                .fold(f32::MIN, f32::max);
            assert!(
                top > 24.0 && top < 32.0,
                "the_crabs_interior_reads: the ceiling 26 over the eye, the shell 4 deep: {top}"
            );
        }
        // the_centurions_interior_reads
        // **The Centurion's interior reads** (2026-12-04): a room in the head
        // block about an eye 38.6 under the archive's and 39.9 ahead of it, in
        // the slot's middle 40 behind its glass (the archive's stands 11 under
        // the remade head's roof, looking into it); every part, within the
        // budget, its glass last; the Inner Sphere's pages: the radar and the
        // Mech's own on the dash under the slot, the target, the compass and
        // the radio in a row over it (the owner's picks at his gate, B1 and
        // round 24), the radio dimmed to 0.65; its ceiling 30 over the eye.
        {
            let interior = load(&remake::root().join("centurio"))
                .expect("it validates")
                .expect("it has one");
            assert!(
                interior.triangles > 50_000 && interior.triangles <= MAX_TRIANGLES,
                "the_centurions_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_centurions_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_centurions_interior_reads");
            assert_eq!(
                interior.eye_offset,
                [0.0, -38.6, 39.9],
                "the_centurions_interior_reads: the pilot in the slot's middle, 40 behind its glass"
            );
            assert_eq!(
                interior.style,
                Style::InnerSphere,
                "the_centurions_interior_reads"
            );
            assert!(!interior.target_on_hud, "the_centurions_interior_reads");
            assert!(
                !interior.weapons_low_left,
                "the_centurions_interior_reads: the weapons table top right (the owner)"
            );
            assert!(
                (interior.comms_level - 0.65).abs() < 1e-6,
                "the_centurions_interior_reads"
            );
            for screen in [
                "SCREEN_dash_centre",
                "SCREEN_dash_left",
                "SCREEN_dash_right",
                "SCREEN_heading",
                "SCREEN_comms",
            ] {
                assert!(
                    interior.screens.contains_key(screen),
                    "the_centurions_interior_reads: {screen}"
                );
            }
            assert!(
                interior
                    .vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() < 200.0)),
                "the_centurions_interior_reads"
            );
            let top = interior
                .vertices
                .iter()
                .map(|v| v.position[1])
                .fold(f32::MIN, f32::max);
            assert!(
                top > 28.0 && top < 36.0,
                "the_centurions_interior_reads: the ceiling 30 over the eye, the shell 4 deep: {top}"
            );
        }
        // the_timber_wolfs_interior_reads
        // **The Timber Wolf's interior reads** (its glass cockpit, B): every
        // part, within the budget, its glass last, its pilot raised, and the
        // Clan family's clean finishes among its surfaces.
        {
            let dir = remake::root().join("timbrwlf");
            let interior = load(&dir).expect("it validates").expect("it has one");
            assert!(
                interior.triangles > 50_000 && interior.triangles <= MAX_TRIANGLES,
                "the_timber_wolfs_interior_reads"
            );
            assert!(
                interior.glass_from > 0 && (interior.glass_from as usize) < interior.indices.len(),
                "the_timber_wolfs_interior_reads"
            );
            assert_eq!(interior.movers.len(), 2, "the_timber_wolfs_interior_reads");
            assert_eq!(
                interior.eye_offset,
                [0.0, 50.0, 0.0],
                "the_timber_wolfs_interior_reads: the pilot raised for a level view out"
            );
            assert_eq!(
                interior.style,
                Style::Clan,
                "the_timber_wolfs_interior_reads: the Clan switch"
            );
            assert!(!interior.target_on_hud, "the_timber_wolfs_interior_reads");
            assert!(
                !interior.channels.is_empty(),
                "the_timber_wolfs_interior_reads"
            );
            let parts: std::collections::BTreeSet<u32> = interior
                .vertices
                .iter()
                .map(|v| (v.word >> device::PART_SHIFT) & 3)
                .collect();
            assert_eq!(
                parts.len(),
                device::PARTS,
                "the_timber_wolfs_interior_reads"
            );
            let gloss = SURFACES.iter().position(|(n, _)| *n == "gloss").unwrap() as u32;
            assert!(
                interior.vertices.iter().any(|v| v.word & 0xFF == gloss),
                "the_timber_wolfs_interior_reads"
            );
            // About the raised eye: the cabin runs about 200 ahead to the
            // windscreen's foot, not further.
            assert!(
                interior
                    .vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() < 260.0)),
                "the_timber_wolfs_interior_reads"
            );
            assert!(
                interior.vertices.iter().any(|v| v.position[1] > 30.0),
                "the_timber_wolfs_interior_reads"
            );
        }
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_package_s_cockpit_fields_read() {
        // a_package_raises_its_pilot_only_within_reason
        // **The Commando's interior reads** (the plan's step 10, the second
        // chassis): every part, within the budget, its glass last. Its eye is
        // enclosed by the head, so its cabin is a room, closed above the eye
        // as well as round and below it.
        // **The pilot's raise** reads as none where a package names none,
        // and a package naming one past a head's height, or not a number, is
        // refused.
        {
            let raise = |text: &str| eye_raise_of(&serde_json::from_str(text).unwrap());
            assert_eq!(
                raise("{}"),
                Ok(0.0),
                "a_package_raises_its_pilot_only_within_reason"
            );
            assert_eq!(
                raise(r#"{"eye_raise": 50}"#),
                Ok(50.0),
                "a_package_raises_its_pilot_only_within_reason"
            );
            assert_eq!(
                raise(r#"{"eye_raise": 0.0}"#),
                Ok(0.0),
                "a_package_raises_its_pilot_only_within_reason"
            );
            assert!(
                raise(r#"{"eye_raise": -5}"#).is_err(),
                "a_package_raises_its_pilot_only_within_reason"
            );
            assert!(
                raise(r#"{"eye_raise": 151}"#).is_err(),
                "a_package_raises_its_pilot_only_within_reason"
            );
            assert!(
                raise(r#"{"eye_raise": "high"}"#).is_err(),
                "a_package_raises_its_pilot_only_within_reason"
            );
        }
        // a_package_places_its_pilots_eye_by_a_raise_or_an_offset
        // **The eye's place** reads from either name: a raise is straight up,
        // an offset is the three distances as written (the Panther's eye back
        // and down behind its visor, the Atlas's down and to its left eye), and
        // a package naming both, a distance past a head's height, or anything
        // but three numbers is refused.
        {
            let offset = |text: &str| eye_offset_of(&serde_json::from_str(text).unwrap());
            assert_eq!(
                offset("{}"),
                Ok([0.0; 3]),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert_eq!(
                offset(r#"{"eye_raise": 50}"#),
                Ok([0.0, 50.0, 0.0]),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert_eq!(
                offset(r#"{"eye_offset": [0, -25, -45]}"#),
                Ok([0.0, -25.0, -45.0]),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert_eq!(
                offset(r#"{"eye_offset": [66, -78, 0]}"#),
                Ok([66.0, -78.0, 0.0]),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert!(
                offset(r#"{"eye_raise": 50, "eye_offset": [0, 50, 0]}"#).is_err(),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert!(
                offset(r#"{"eye_offset": [0, -151, 0]}"#).is_err(),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert!(
                offset(r#"{"eye_offset": [0, 50]}"#).is_err(),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert!(
                offset(r#"{"eye_offset": [0, "low", 0]}"#).is_err(),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert!(
                offset(r#"{"eye_offset": 50}"#).is_err(),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
            assert!(
                offset(r#"{"eye_raise": 151}"#).is_err(),
                "a_package_places_its_pilots_eye_by_a_raise_or_an_offset"
            );
        }
        // a_package_names_its_display_or_carries_the_band
        // **The display** is the band's where a package names none, the
        // brow's for `"brow"`, and any other word is refused.
        {
            let display = |text: &str| display_of(&serde_json::from_str(text).unwrap());
            assert_eq!(
                display("{}"),
                Ok(ClanDisplay::Band),
                "a_package_names_its_display_or_carries_the_band"
            );
            assert_eq!(
                display(r#"{"display": "brow"}"#),
                Ok(ClanDisplay::Brow),
                "a_package_names_its_display_or_carries_the_band"
            );
            assert!(
                display(r#"{"display": "strip"}"#).is_err(),
                "a_package_names_its_display_or_carries_the_band"
            );
            assert!(
                display(r#"{"display": true}"#).is_err(),
                "a_package_names_its_display_or_carries_the_band"
            );
        }
        // a_package_names_the_parts_it_hides_from_the_seat
        // **The parts hidden from the seat** are none where a package names
        // none and its list where it names one; a value that is no list of
        // names is refused.
        {
            let hidden = |text: &str| hidden_from_seat_of(&serde_json::from_str(text).unwrap());
            assert_eq!(
                hidden("{}"),
                Ok(Vec::new()),
                "a_package_names_the_parts_it_hides_from_the_seat"
            );
            assert_eq!(
                hidden(r#"{"hidden_from_seat": ["KF1_LHIP", "KF1_RHIP"]}"#),
                Ok(vec!["KF1_LHIP".to_owned(), "KF1_RHIP".to_owned()]),
                "a_package_names_the_parts_it_hides_from_the_seat"
            );
            assert!(
                hidden(r#"{"hidden_from_seat": true}"#).is_err(),
                "a_package_names_the_parts_it_hides_from_the_seat"
            );
            assert!(
                hidden(r#"{"hidden_from_seat": ["KF1_LHIP", 3]}"#).is_err(),
                "a_package_names_the_parts_it_hides_from_the_seat"
            );
        }
        // a_package_names_its_style_or_is_the_inner_spheres
        // **The Clan switch** reads as the Inner Sphere's where a package
        // names no style, the Clan's for `"clan"`, and anything else is
        // refused.
        {
            let style = |text: &str| style_of(&serde_json::from_str(text).unwrap());
            assert_eq!(
                style("{}"),
                Ok(Style::InnerSphere),
                "a_package_names_its_style_or_is_the_inner_spheres"
            );
            assert_eq!(
                style(r#"{"style": "clan"}"#),
                Ok(Style::Clan),
                "a_package_names_its_style_or_is_the_inner_spheres"
            );
            assert!(
                style(r#"{"style": "Clan"}"#).is_err(),
                "a_package_names_its_style_or_is_the_inner_spheres"
            );
            assert!(
                style(r#"{"style": "inner sphere"}"#).is_err(),
                "a_package_names_its_style_or_is_the_inner_spheres"
            );
            assert!(
                style(r#"{"style": 1}"#).is_err(),
                "a_package_names_its_style_or_is_the_inner_spheres"
            );
        }
    }

    /// **A line of light gets no card and no light** ([`FLAT_PIECE`], the
    /// Timber Wolf's edge light): its widest card is its large display's,
    /// none spread along a line round the window; and the Inner Sphere
    /// cockpits keep the cards and lights they had before the rule (and
    /// before cards were kept to a channel): the Catapult's 222 and 35, the
    /// Commando's 231 and 32. (The Catapult's lights were 32 until the
    /// owner's Blender pass of 2026-11-30: his dash and stick moves set two
    /// pairs of faint lamp faces by the centre display, and one of the
    /// stick's, past [`PRACTICAL_JOIN`] of the light each had joined; its
    /// cards are 222 as before.)
    #[test]
    fn a_line_of_light_gets_no_card() {
        let widest = |interior: &Interior| {
            interior
                .glows
                .iter()
                .map(|g| g.half[0].max(g.half[1]))
                .fold(0.0f32, f32::max)
        };
        for (chassis, cards, lights) in [("catapult", 222, 35), ("commando", 231, 32)] {
            let interior = load(&remake::root().join(chassis)).unwrap().unwrap();
            assert_eq!(
                (interior.glows.len(), interior.practicals.len()),
                (cards, lights),
                "{chassis}"
            );
        }
        let timber_wolf = load(&remake::root().join("timbrwlf")).unwrap().unwrap();
        assert!(widest(&timber_wolf) < 30.0, "{}", widest(&timber_wolf));
        assert!(timber_wolf.practicals.len() < device::MAX_PRACTICALS);
    }

    /// **The Kit Fox's cockpit carries the brow** (the owner, 2026-12-01):
    /// a Clan cockpit whose display is the strip, its three screens shaped
    /// as their pages are (`clan_pages::BROW_SCOPE`, `BROW_PANE`), so a page
    /// fills its screen; its two hip housings hidden from the seat; the
    /// HUD's weapons table at the bottom left, the strip standing in the
    /// view's top.
    #[test]
    fn the_kit_foxs_cockpit_carries_the_brow() {
        use crate::clan_pages::{BROW_PANE, BROW_SCOPE};
        let interior = load(&remake::root().join("kitfox")).unwrap().unwrap();
        assert_eq!(interior.style, Style::Clan);
        assert_eq!(interior.display, ClanDisplay::Brow);
        assert_eq!(interior.hidden_from_seat, ["KF1_LHIP", "KF1_RHIP"]);
        assert!(interior.weapons_low_left);
        let (w, h) = interior.decals.dimensions();
        for (name, page) in [
            ("SCREEN_dash_centre", BROW_SCOPE),
            ("SCREEN_dash_left", BROW_PANE),
            ("SCREEN_dash_right", BROW_PANE),
        ] {
            let r = interior.screens[name];
            let (wide, high) = ((r[2] - r[0]) * w as f32, (r[3] - r[1]) * h as f32);
            assert!(
                (wide / high - page[0] / page[1]).abs() < 0.01,
                "{name}: {wide} by {high}"
            );
        }
        assert!(
            interior
                .channels
                .iter()
                .any(|c| c == crate::clan_pages::BAR_CHANNEL)
        );
    }

    /// **The Warhawk's cockpit carries the band and the keystone over it**
    /// (the owner, 2026-12-23: "Go with the keystone"): a Clan cockpit on the
    /// Timber Wolf's band, so the HUD's weapons table keeps the view's top
    /// right, beside the displays; its three screens over the window shaped as
    /// their pages are (`clan_pages::overhead`), so a page fills its screen,
    /// and none of them a lamp that could die alone.
    #[test]
    fn the_warhawks_cockpit_carries_the_keystone() {
        use crate::clan_pages::overhead::{ARM_PAGE, SCOPE_PAGE};
        let interior = load(&remake::root().join("warhawk")).unwrap().unwrap();
        assert_eq!(interior.style, Style::Clan);
        assert_eq!(interior.display, ClanDisplay::Band);
        assert_eq!(interior.overhead, Some(ClanOverhead::Keystone));
        assert_eq!(interior.eye_offset, [0.0, -25.0, -55.0]);
        assert!(!interior.weapons_low_left);
        let (w, h) = interior.decals.dimensions();
        for (name, page) in [
            ("SCREEN_over_left", ARM_PAGE),
            ("SCREEN_over_centre", SCOPE_PAGE),
            ("SCREEN_over_right", ARM_PAGE),
        ] {
            let r = interior.screens[name];
            let (wide, high) = ((r[2] - r[0]) * w as f32, (r[3] - r[1]) * h as f32);
            assert!(
                (wide / high - page[0] / page[1]).abs() < 0.01,
                "{name}: {wide} by {high}"
            );
        }
        let over: Vec<_> = interior
            .channels
            .iter()
            .filter(|c| c.starts_with("over_"))
            .collect();
        assert_eq!(over.len(), 3, "{over:?}");
        assert!(over.iter().all(|c| !crate::lamp_damage::is_panel(c)));
        // The other packages name none, and a design with no pages is refused.
        let kit_fox = load(&remake::root().join("kitfox")).unwrap().unwrap();
        assert_eq!(kit_fox.overhead, None);
        for word in ["\"hoods\"", "\"ribbon\"", "1"] {
            let manifest = serde_json::from_str(&format!("{{\"overhead\": {word}}}")).unwrap();
            assert!(overhead_of(&manifest).is_err(), "{word}");
        }
    }

    /// **The Timber Wolf's wings give no glow card** ([`without_wing_glows`],
    /// the owner, 2026-11-01: "that glow circle on those two displays
    /// removed"): no card's display is a wing; the large MFD keeps its
    /// card, and each wing its light.
    #[test]
    fn the_timber_wolfs_wings_give_no_glow_card() {
        let interior = load(&remake::root().join("timbrwlf")).unwrap().unwrap();
        let on = |name: &str, at: Option<[f32; 2]>| {
            let r = interior.screens[name];
            at.is_some_and(|[u, v]| u >= r[0] && u <= r[2] && 1.0 - v >= r[1] && 1.0 - v <= r[3])
        };
        for wing in ["SCREEN_dash_left", "SCREEN_dash_right"] {
            assert!(!interior.glows.iter().any(|g| on(wing, g.screen)), "{wing}");
            assert!(
                interior.practicals.iter().any(|p| on(wing, p.screen)),
                "{wing}'s light"
            );
        }
        assert!(
            interior
                .glows
                .iter()
                .any(|g| on("SCREEN_dash_centre", g.screen))
        );
    }

    /// The Clan band's three screens.
    const BAND_SCREENS: [&str; 3] = [
        "SCREEN_dash_centre",
        "SCREEN_dash_left",
        "SCREEN_dash_right",
    ];

    /// Whether a place in the screen atlas (rows down) lies in one of these
    /// screens' rectangles (Blender's, v up).
    fn on_screens(
        screens: &BTreeMap<String, [f32; 4]>,
        names: &[&str],
        at: Option<[f32; 2]>,
    ) -> bool {
        at.is_some_and(|[u, v]| {
            names
                .iter()
                .filter_map(|name| screens.get(*name))
                .any(|r| u >= r[0] && u <= r[2] && 1.0 - v >= r[1] && 1.0 - v <= r[3])
        })
    }

    /// **The Timber Wolf's band light goes by its bar**
    /// ([`band_light_by_its_bar`]): the bar has its channel, a line of light
    /// with no card and no light of its own; each of the band's three
    /// screens throws its light on the bar's channel, and nothing else does;
    /// the MFD's glow card keeps its screen's.
    #[test]
    fn the_timber_wolfs_band_light_goes_by_its_bar() {
        let interior = load(&remake::root().join("timbrwlf")).unwrap().unwrap();
        let bar = interior
            .channels
            .iter()
            .position(|c| c == crate::clan_pages::BAR_CHANNEL)
            .expect("the bar's channel") as u32
            + 1;
        assert!(
            interior
                .vertices
                .iter()
                .any(|v| v.word >> device::CHANNEL_SHIFT == bar)
        );
        assert!(!interior.glows.iter().any(|g| g.channel == bar), "no card");
        for screen in BAND_SCREENS {
            assert!(
                interior
                    .practicals
                    .iter()
                    .any(|p| p.channel == bar && on_screens(&interior.screens, &[screen], p.screen)),
                "{screen}'s light"
            );
        }
        // None left on a band screen's own channel.
        let band: Vec<u32> = BAND_CHANNELS
            .iter()
            .map(|name| interior.channels.iter().position(|c| c == name).unwrap() as u32 + 1)
            .collect();
        assert!(
            !interior
                .practicals
                .iter()
                .any(|p| band.contains(&p.channel))
        );
        assert!(
            interior
                .practicals
                .iter()
                .filter(|p| p.channel == bar)
                .all(|p| on_screens(&interior.screens, &BAND_SCREENS, p.screen))
        );
        let mfd = interior
            .glows
            .iter()
            .find(|g| on_screens(&interior.screens, &["SCREEN_dash_centre"], g.screen))
            .expect("the MFD's card");
        assert_ne!(mfd.channel, bar);
        // The Inner Sphere cockpits have no bar, and their lights keep
        // their own channels.
        for chassis in ["catapult", "commando"] {
            let interior = load(&remake::root().join(chassis)).unwrap().unwrap();
            assert!(!interior.channels.iter().any(|c| c.ends_with("band_light")));
        }
    }
}

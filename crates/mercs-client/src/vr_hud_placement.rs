//! **The headset HUD as the owner placed it** (B7; the owner's Q7 of
//! 2026-10-14 evening, the design review; ADR 0046, section 22).
//!
//! Three readings of the side panels' lean failed (B5's corner lean, B6's
//! placed lean). The owner then placed every panel himself, in a web tool
//! that draws the Catapult's `cockpit.glb` from the eye with the Pilot
//! layout's panels, its lean a port of `vr_hud_lean` checked against his
//! flight log: "Lets build a simple web-based test tool that enables me to
//! view and place them, rotate them and then move the camera around so that
//! I can give you my exact preferences". After the coordinator's tidy and
//! two more of his answers ("perhaps we should just have the one weapon
//! table", "The radar, speed and heat can get a "Face tilted up" value of
//! -32. With that, I think it's ready.") the approved layout is
//! `docs/wave5/vr-hud-placement-final.json` (format `vr-hud-placement/1`).
//!
//! **So the placement is data** ([`HudPlacement`]): per element its lock,
//! its pin's direction (yaw right and pitch up from the lock's forward,
//! degrees), its distance, its size (1 the drawn size at the HUD's 55
//! degrees) and its lean, the tool's `across`, `down` and `normal` taken
//! verbatim as `vr_hud_lean::Lean` axes (in the axes of the plane facing the
//! eye there: right, down, ahead). Nothing of it is derived from the
//! desktop's fitted planes. [`APPROVED`] is the owner's file compiled in,
//! the Pilot layout's default; a test holds the two equal.
//!
//! **B8, the closer placement** (the owner's Q20 of stage 3, 2026-10-16,
//! after flying it in the headset: "Excellent result. Your changes are much
//! better than what I had set up. This is perfectly usable now."): after his
//! stage 2b Q18 ("I've placed the panels far too wide for VR") the
//! coordinator kept the final placement's rule and pulled the inner edges in
//! to 13 degrees (the top row) and 14.5 (the bottom row, its feet at -18),
//! the console in place with its face tilted -16 (his Q19); he flew that file
//! and sent no other from the placer. So [`APPROVED`] is now
//! `docs/wave5/vr-hud-placement-closer.json`, and the 2026-10-14 placement
//! stays compiled in as [`FINAL`], the control (`MERCS_VR_HUD_PLACEMENT=final`).
//!
//! **The lever** [`PLACEMENT_ENV`]`=<path>` reads another
//! `vr-hud-placement/1` file (the tool's export), so a new placement flies
//! without a rebuild; a file naming `weapons_active` and `weapons_quiet`
//! instead of `weapons` takes the Quiet one (one weapons table in a headset,
//! drawn as Quiet's). `final` names the 2026-10-14 placement and `closer`
//! the approved one, both compiled in. The log says which placement is in
//! force and where it came from; a file that does not read is said and the
//! approved one stays.
//!
//! **Presentation only**: nothing here reaches the simulation, a replay or
//! the desktop's frame; with VR off nothing here runs.

use std::sync::OnceLock;

use super::layout::{Lock, Spot};
use super::lean::Lean;
use crate::cockpit_modes::Element;

/// The file the headset HUD's placement is read from, over the approved
/// one compiled in.
pub const PLACEMENT_ENV: &str = "MERCS_VR_HUD_PLACEMENT";

/// The format a placement file names.
pub const FORMAT: &str = "vr-hud-placement/1";

/// **The distance the placement's sizes and distances are for**, metres:
/// the HUD's default 10 m. At another distance setting every panel stands
/// that much nearer or farther, as the other layouts' do.
pub const PLACED_AT_METRES: f32 = 10.0;

/// **One element's place**: what it follows, its pin's direction from that
/// lock's forward (degrees), how far ahead (metres) and how large (1 the
/// drawn size at the HUD's 55 degrees), and its lean (`None` facing the
/// eye).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    pub lock: Lock,
    pub yaw: f32,
    pub pitch: f32,
    pub distance_m: f32,
    pub size: f32,
    pub lean: Option<Lean>,
}

impl Panel {
    /// Its spot, as the layouts' tables hold one.
    #[must_use]
    pub fn spot(&self) -> Spot {
        Spot {
            lock: self.lock,
            yaw: self.yaw,
            pitch: self.pitch,
        }
    }
}

/// **The headset HUD's placement**: the compass, the one weapons table, the
/// lance list with its objectives, and (in the Quiet cockpit) the target's
/// card, the own Mech's card and the console (the speed bar, the radar and
/// the heat bar). The centre (the brackets, their boxes, the fire groups,
/// the warnings) stays head-locked as N06 put it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudPlacement {
    pub compass: Panel,
    pub weapons: Panel,
    pub lance: Panel,
    pub target: Panel,
    pub own: Panel,
    pub console: Panel,
}

impl HudPlacement {
    /// The place of `element`; `None` for the centre.
    #[must_use]
    pub fn panel(&self, element: Element) -> Option<&Panel> {
        match element {
            Element::Compass => Some(&self.compass),
            Element::Weapons => Some(&self.weapons),
            Element::Lance => Some(&self.lance),
            Element::Target => Some(&self.target),
            Element::Own => Some(&self.own),
            Element::Console => Some(&self.console),
            Element::Centre => None,
        }
    }
}

const fn lean(across: [f32; 3], down: [f32; 3], normal: [f32; 3]) -> Option<Lean> {
    Some(Lean {
        across,
        down,
        normal,
    })
}

/// **The owner's approved placement** (B8; flown and approved 2026-10-16),
/// as `docs/wave5/vr-hud-placement-closer.json` gives it: [`FINAL`]'s rule
/// (every side panel following the horizon on an upright cylinder round the
/// pilot, turned about 20 degrees toward the centre about the vertical so
/// its rows stay level with the horizon) with the inner edges pulled in to
/// 13 degrees for the top row (the lance list, the target's card; their
/// inner tops at 15) and 14.5 for the bottom row (the weapons table, the
/// own Mech's card; their inner feet at -18, clear of the console's ends);
/// the compass fixed in the cockpit 20 degrees over the reticle's rest,
/// facing the eye; the console where it was, its face tilted up -16
/// degrees (his Q19 of stage 2b).
pub const APPROVED: HudPlacement = HudPlacement {
    // The strip's middle.
    compass: Panel {
        lock: Lock::Cockpit,
        yaw: 0.0,
        pitch: 20.0,
        distance_m: 10.0,
        size: 1.0,
        lean: None,
    },
    // Its foot's left; it grows upward. One table in both cockpit modes,
    // drawn as Quiet's.
    weapons: Panel {
        lock: Lock::Horizon,
        yaw: 14.5,
        pitch: -18.0,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, 0.1057, -0.3253],
            [-0.1057, 0.9942, 0.0177],
            [0.3253, 0.0177, 0.9455],
        ),
    },
    // Its top left; the lance list with the objectives under it.
    lance: Panel {
        lock: Lock::Horizon,
        yaw: -24.77,
        pitch: 16.5,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, 0.0971, 0.3279],
            [-0.0971, 0.9951, -0.0164],
            [-0.3279, -0.0164, 0.9446],
        ),
    },
    // Its top right; Quiet only.
    target: Panel {
        lock: Lock::Horizon,
        yaw: 28.42,
        pitch: 17.17,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, -0.101, -0.3268],
            [0.101, 0.9947, -0.017],
            [0.3268, -0.017, 0.9449],
        ),
    },
    // Its bottom left; Quiet only.
    own: Panel {
        lock: Lock::Horizon,
        yaw: -29.75,
        pitch: -20.5,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, -0.1198, 0.3204],
            [0.1198, 0.9926, 0.0198],
            [-0.3204, 0.0198, 0.9471],
        ),
    },
    // Its foot's middle; Quiet only; drawn flat, its face tilted up.
    console: Panel {
        lock: Lock::Horizon,
        yaw: 0.0,
        pitch: -22.8,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [1.0, 0.0, 0.0],
            [0.0, 0.9613, -0.2756],
            [0.0, 0.2756, 0.9613],
        ),
    },
};

/// **The owner's first approved placement** (2026-10-14; B7), as
/// `docs/wave5/vr-hud-placement-final.json` gives it, kept as the control
/// (`MERCS_VR_HUD_PLACEMENT=final`): every side panel following the horizon
/// on an upright cylinder round the pilot, turned about 20 degrees toward
/// the centre about the vertical so its rows stay level with the horizon,
/// the inner edges at 21 degrees either side (the compass strip's ends), the
/// top row's inner tops at 15, the bottom row's inner feet at -20; the
/// compass fixed in the cockpit 20 degrees over the reticle's rest, facing
/// the eye; the console facing the eye tilted -32 degrees ("Face tilted
/// up"). He then found it "far too wide for VR" (stage 2b's Q18).
pub const FINAL: HudPlacement = HudPlacement {
    // The strip's middle.
    compass: Panel {
        lock: Lock::Cockpit,
        yaw: 0.0,
        pitch: 20.0,
        distance_m: 10.0,
        size: 1.0,
        lean: None,
    },
    // Its foot's left; it grows upward. One table in both cockpit modes,
    // drawn as Quiet's.
    weapons: Panel {
        lock: Lock::Horizon,
        yaw: 21.0,
        pitch: -20.0,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, 0.117, -0.3214],
            [-0.117, 0.9929, 0.0194],
            [0.3214, 0.0194, 0.9467],
        ),
    },
    // Its top left; the lance list with the objectives under it.
    lance: Panel {
        lock: Lock::Horizon,
        yaw: -33.41,
        pitch: 16.61,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, 0.0978, 0.3278],
            [-0.0978, 0.9951, -0.0165],
            [-0.3278, -0.0165, 0.9446],
        ),
    },
    // Its top right; Quiet only.
    target: Panel {
        lock: Lock::Horizon,
        yaw: 37.0,
        pitch: 17.29,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, -0.1016, -0.3266],
            [0.1016, 0.9947, -0.0171],
            [0.3266, -0.0171, 0.945],
        ),
    },
    // Its bottom left; Quiet only.
    own: Panel {
        lock: Lock::Horizon,
        yaw: -36.46,
        pitch: -22.78,
        distance_m: 10.0,
        size: 1.0,
        lean: lean(
            [0.9397, -0.1324, 0.3153],
            [0.1324, 0.991, 0.0215],
            [-0.3153, 0.0215, 0.9487],
        ),
    },
    // Its foot's middle; Quiet only; drawn flat, its face tilted up.
    console: Panel {
        lock: Lock::Horizon,
        yaw: 0.0,
        pitch: -22.8,
        distance_m: 10.0,
        size: 1.0,
        lean: lean([1.0, 0.0, 0.0], [0.0, 0.848, -0.5299], [0.0, 0.5299, 0.848]),
    },
};

/// **The tool's stand-ins for [`APPROVED`]**, canvas pixels across and up,
/// as the closer file's `tool_sizes_px` gives them: the lance list and the
/// target's card at the client's own widths (B7's measurement), the rest as
/// [`FINAL_TOOL_SIZES_PX`]. Its pins were solved for these.
#[cfg(test)]
pub const TOOL_SIZES_PX: [(Element, [f32; 2]); 6] = [
    (Element::Weapons, [340.0, 182.0]),
    (Element::Lance, [283.0, 150.0]),
    (Element::Target, [383.0, 239.0]),
    (Element::Own, [371.0, 237.0]),
    (Element::Console, [580.0, 252.0]),
    (Element::Compass, [940.0, 92.0]),
];

/// **The tool's stand-ins for [`FINAL`]**, canvas pixels across and up, as
/// `tool_sizes_px` gives them: the sizes the owner's placer drew each panel
/// at, which its pins and edge rule were solved for (the measurement's
/// control, `vr_hud_layout_tests`).
#[cfg(test)]
pub const FINAL_TOOL_SIZES_PX: [(Element, [f32; 2]); 6] = [
    (Element::Weapons, [340.0, 182.0]),
    (Element::Lance, [300.0, 150.0]),
    (Element::Target, [400.0, 239.0]),
    (Element::Own, [371.0, 237.0]),
    (Element::Console, [580.0, 252.0]),
    (Element::Compass, [940.0, 92.0]),
];

fn lock_of(word: &str) -> Option<Lock> {
    match word.trim().to_ascii_lowercase().as_str() {
        "head" => Some(Lock::Head),
        "upright" => Some(Lock::Upright),
        "horizon" => Some(Lock::Horizon),
        "cockpit" => Some(Lock::Cockpit),
        _ => None,
    }
}

/// How far from square and unit a file's lean axes may be: the tool writes
/// them to four places.
const AXES_SLACK: f32 = 0.01;

fn lean_of(name: &str, value: &serde_json::Value) -> Result<Option<Lean>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let axis = |key: &str| -> Result<[f32; 3], String> {
        let list = value
            .get(key)
            .and_then(serde_json::Value::as_array)
            .filter(|l| l.len() == 3)
            .ok_or_else(|| format!("{name}'s lean has no three-number {key}"))?;
        let mut out = [0.0; 3];
        for (o, v) in out.iter_mut().zip(list) {
            #[allow(clippy::cast_possible_truncation)]
            let x = v
                .as_f64()
                .ok_or_else(|| format!("{name}'s lean {key} is not numbers"))?
                as f32;
            if !x.is_finite() {
                return Err(format!("{name}'s lean {key} is not finite"));
            }
            *o = x;
        }
        Ok(out)
    };
    let (across, down, normal) = (axis("across")?, axis("down")?, axis("normal")?);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = [
        across[1] * down[2] - across[2] * down[1],
        across[2] * down[0] - across[0] * down[2],
        across[0] * down[1] - across[1] * down[0],
    ];
    let square = [across, down, normal]
        .iter()
        .all(|a| (dot(*a, *a).sqrt() - 1.0).abs() < AXES_SLACK)
        && dot(across, down).abs() < AXES_SLACK
        && cross
            .iter()
            .zip(normal)
            .all(|(c, n)| (c - n).abs() < 2.0 * AXES_SLACK);
    if !square {
        return Err(format!(
            "{name}'s lean is not a turn (across, down and normal must be square unit axes, normal = across x down)"
        ));
    }
    if normal[2] <= 0.0 {
        return Err(format!("{name}'s lean faces away from the eye"));
    }
    Ok(Some(Lean {
        across,
        down,
        normal,
    }))
}

fn panel_of(name: &str, value: &serde_json::Value) -> Result<Panel, String> {
    let lock = value
        .get("lock")
        .and_then(serde_json::Value::as_str)
        .and_then(lock_of)
        .ok_or_else(|| format!("{name} has no lock of head, upright, horizon or cockpit"))?;
    let number = |key: &str, low: f32, high: f32| -> Result<f32, String> {
        #[allow(clippy::cast_possible_truncation)]
        let v = value
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .ok_or_else(|| format!("{name} has no {key}"))? as f32;
        if !v.is_finite() || v < low || v > high {
            return Err(format!("{name}'s {key} {v} is outside {low} to {high}"));
        }
        Ok(v)
    };
    Ok(Panel {
        lock,
        yaw: number("yaw_deg", -90.0, 90.0)?,
        pitch: number("pitch_deg", -80.0, 80.0)?,
        // The distance setting's bounds.
        distance_m: number("distance_m", 0.5, 10.0)?,
        size: number("size", 0.25, 4.0)?,
        lean: lean_of(name, value.get("lean").unwrap_or(&serde_json::Value::Null))?,
    })
}

/// **A `vr-hud-placement/1` file read**: every panel the placement holds,
/// `weapons` or, failing it, `weapons_quiet`. What does not read is said.
pub fn parse(text: &str) -> Result<HudPlacement, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("does not read as JSON ({e})"))?;
    match value.get("format").and_then(serde_json::Value::as_str) {
        Some(FORMAT) => {}
        other => return Err(format!("names format {other:?}, not {FORMAT}")),
    }
    let panels = value
        .get("panels")
        .and_then(serde_json::Value::as_object)
        .ok_or("has no panels")?;
    let panel = |name: &str| {
        panels
            .get(name)
            .ok_or_else(|| format!("has no {name} panel"))
            .and_then(|v| panel_of(name, v))
    };
    let weapons = if panels.contains_key("weapons") {
        panel("weapons")?
    } else {
        panel("weapons_quiet")?
    };
    Ok(HudPlacement {
        compass: panel("compass")?,
        weapons,
        lance: panel("lance")?,
        target: panel("target")?,
        own: panel("own")?,
        console: panel("console")?,
    })
}

/// **Where the placement in force came from.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The owner's approved placement, compiled in.
    Approved,
    /// **His first approved placement** (2026-10-14), compiled in: the
    /// control, `MERCS_VR_HUD_PLACEMENT=final`.
    Final,
    /// The lever's file.
    File(String),
}

/// **The placement in force**, and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct InForce {
    pub placement: HudPlacement,
    pub source: Source,
}

impl InForce {
    /// The log's words for it.
    #[must_use]
    pub fn says(&self) -> String {
        match &self.source {
            Source::Approved => format!(
                "the owner's approved placement (docs/wave5/vr-hud-placement-closer.json, compiled in; {PLACEMENT_ENV} unset)"
            ),
            Source::Final => format!(
                "the owner's first placement of 2026-10-14, the control (docs/wave5/vr-hud-placement-final.json, compiled in; {PLACEMENT_ENV}=final)"
            ),
            Source::File(path) => format!("the placement in {path} ({PLACEMENT_ENV})"),
        }
    }
}

/// **The placement from the lever's word**, `read` taking a path to its
/// text: the approved one where the word is unset, empty or `closer`, the
/// 2026-10-14 one for `final`, the file's where it reads; otherwise the
/// approved one and a warning.
pub fn resolve(
    word: Option<&str>,
    read: impl Fn(&str) -> std::io::Result<String>,
) -> (InForce, Option<String>) {
    let approved = InForce {
        placement: APPROVED,
        source: Source::Approved,
    };
    let Some(path) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return (approved, None);
    };
    match path.to_ascii_lowercase().as_str() {
        "closer" | "approved" => return (approved, None),
        "final" => {
            return (
                InForce {
                    placement: FINAL,
                    source: Source::Final,
                },
                None,
            );
        }
        _ => {}
    }
    let read = read(path)
        .map_err(|e| format!("cannot be read ({e})"))
        .and_then(|text| parse(&text));
    match read {
        Ok(placement) => (
            InForce {
                placement,
                source: Source::File(path.to_owned()),
            },
            None,
        ),
        Err(reason) => (
            approved,
            Some(format!(
                "vr: {PLACEMENT_ENV}={path} {reason}; the approved placement stays"
            )),
        ),
    }
}

/// **The placement in force this flight**: the lever's file over the
/// approved one, read once and said; a test's override first.
#[must_use]
pub fn in_force() -> InForce {
    #[cfg(test)]
    if let Some(forced) = FORCED.with(std::cell::Cell::get) {
        return InForce {
            placement: forced,
            source: Source::File("(a test's)".to_owned()),
        };
    }
    static IN_FORCE: OnceLock<InForce> = OnceLock::new();
    IN_FORCE
        .get_or_init(|| {
            let word = std::env::var(PLACEMENT_ENV).ok();
            let (in_force, warning) =
                resolve(word.as_deref(), |path| std::fs::read_to_string(path));
            if let Some(line) = warning {
                println!("{line}");
            }
            println!("vr: the headset HUD placed as {}", in_force.says());
            in_force
        })
        .clone()
}

#[cfg(test)]
thread_local! {
    static FORCED: std::cell::Cell<Option<HudPlacement>> = const { std::cell::Cell::new(None) };
}

/// **This placement** on this thread, whatever the lever says; `None` hands
/// it back.
#[cfg(test)]
pub fn force(placement: Option<HudPlacement>) {
    FORCED.with(|cell| cell.set(placement));
}

#[cfg(test)]
#[path = "vr_hud_placement_tests.rs"]
mod tests;

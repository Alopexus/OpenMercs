//! **Which of the frame's lights the GPU's passes take** (the owner,
//! 2026-10-27: "a hard limit on the number of active light sources in the
//! scene which sometimes prevents the light emitted by the player's
//! projectiles from showing").
//!
//! Every GPU pass takes the first [`MOST`] of the frame's point lights
//! (`hardware::world::MAX_LIGHTS`), and the frame's list is built by source:
//! the impacts, the debris's blasts and wrecks' fires, every fire plume in the
//! mission wherever it stands, the burning trees, the arena's beams and, last,
//! the bolts. A fight with a few wrecks burning filled the handful before the
//! bolts were reached, with fires out of sight among them.
//!
//! Under Enhanced's light law, where the frame holds more than the handful,
//! [`pick`] keeps those that show most instead: none whose reach lies wholly
//! behind every view, the rest by strength and by how large their reach is
//! seen from the eye, with [`OWN`] places held for the player's own shots.
//! The kept lights stay in the frame's order. Under the original's box, or
//! with no more lights than the handful, the list is what it was.

use mercs_render::math::Vec3;
use mercs_render::raster::PointLight;

/// The handful the GPU's passes take (`hardware::world::MAX_LIGHTS`).
pub const MOST: usize = crate::hardware::world::MAX_LIGHTS;

/// **The places held for the player's own shots** (the owner: "a reserved
/// slot or two"), their strongest first; a place no shot of the player's
/// takes goes to the rest.
pub const OWN: usize = 2;

/// **`MERCS_LIGHTS_MOST=<n>`** (the M2's fights, 2026-10-28: the frame's
/// lights were about 6 of a fight's 10 ms over the quiet flight): the GPU's
/// passes take the `n` that show most, 1 to [`MOST`], rather than [`MOST`].
/// Every lit surface reads each light it takes, so fewer is cheaper where a
/// fight has lit the screen. Unset, [`MOST`].
#[must_use]
pub fn most() -> usize {
    static MOST_ASKED: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *MOST_ASKED.get_or_init(|| {
        std::env::var("MERCS_LIGHTS_MOST")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .map_or(MOST, |n| n.clamp(1, MOST))
    })
}

/// **`MERCS_LIGHTS_SKIP=<passes>`**, for measuring (the M2's fights,
/// 2026-10-28: the lights' cost is the main pass's fragment work, and the
/// trace cannot split that pass by shader): the passes named, any of
/// `world`, `ground`, `remade`, `cockpit` and `props` (the instanced copies;
/// the Mali lane's third session) separated by commas, take no
/// point lights, so a replay timed with each left out says which carries
/// the cost. Not a setting: a pass left unlit is nothing the original draws.
/// Unset, every pass takes them.
#[must_use]
pub fn skipped(pass: &str) -> bool {
    static SKIP: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SKIP.get_or_init(|| {
        std::env::var("MERCS_LIGHTS_SKIP")
            .map(|v| {
                v.split(',')
                    .map(|p| p.trim().to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default()
    })
    .iter()
    .any(|p| p == pass)
}

/// **`MERCS_LIGHTS_MERGE=<share>|off`** (the Mali lane, 2026-11-30): lights
/// of one reach that stand within that share of it of each other are taken
/// as one light at their middle, its colour their sum, before any pass
/// takes them ([`merged`]). `off`, every light as it is; unset, the same,
/// **and a tenth of the reach on Android** (the owner's word on the stills
/// and the phone's figures, 2026-11-30: a fight's frame 0.9 ms cheaper).
///
/// A volley's missiles fly a few metres apart, each with a 100 m light, and
/// land as as many impacts within a few metres, each with a 200 m light. On
/// the owner's phone the fight's lights cost 5.6 ms of a 25.6 ms frame, every
/// lit pixel of the ground, the world and the cockpit walking each of them.
/// At a few hundredths of the reach the falloff across the group is flat and
/// only the cosine of each light's own direction is lost, so the light on a
/// face a few metres off is theirs to within a few hundredths. **It changes
/// the picture a little** next to the group; the owner's call.
pub const MERGE_LEVER: &str = "MERCS_LIGHTS_MERGE";

/// [`MERGE_LEVER`]'s share of the reach, `None` for every light as it is.
#[must_use]
pub fn merge_share() -> Option<f32> {
    static SHARE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *SHARE.get_or_init(|| merge_share_of(std::env::var(MERGE_LEVER).ok().as_deref()))
}

/// Android's share ([`MERGE_LEVER`]).
pub const ANDROID_MERGE_SHARE: f32 = 0.1;

/// The lever's share, from 0 to half of the reach, anything else none;
/// unset, the platform's.
#[must_use]
pub fn merge_share_of(word: Option<&str>) -> Option<f32> {
    let Some(word) = word else {
        return cfg!(target_os = "android").then_some(ANDROID_MERGE_SHARE);
    };
    let share = word.trim().parse::<f32>().ok()?;
    (share.is_finite() && share > 0.0).then(|| share.min(0.5))
}

/// **`MERCS_LIGHTS_GROUPS=<most>[,<share>]`** (the Mali lane's second
/// session; the owner, 2026-12-01: "multiple lights cast after a volley of
/// LRMs for example could be combined into just 1, 2 or 3 light sources"):
/// while the frame holds more than `most` lights, the two nearest of one
/// law that stand within `share` of the longer one's reach of each other
/// (half of it unset) are taken as one, as [`merged`] takes a group: at
/// their middle by their strength, their colours summed, and reaching half
/// their distance further than the longer did, so both their places stay
/// within it ([`gathered`]). Whatever their reaches: a staged fight's frame
/// holds some 40 lights of an impact's or a fire's 200 m and 25 of thrown
/// pieces' fires, each reaching 15 to 60 m by its width, and the passes
/// walk 32 of them at every lit pixel. Where [`MERGE_LEVER`] joins only
/// what stands together, this joins the nearest until few enough are left,
/// so a busy fight's lights are a handful of stronger ones rather than its
/// weakest dropped (`MERCS_LIGHTS_MOST`). **It changes the picture**: one
/// pool of light where two stood, a small fire's own pool gone into a large
/// light beside it.
///
/// **A default under Enhanced's light law** (the owner's word, 2026-12-01,
/// on the phone's screen and the stills: "the gathered 4 lights result ...
/// might actually look better, as there are fewer lights overlapping and
/// muddying up the scene"): **4 on Android and macOS, 30 on Windows** and
/// any other ([`platform_groups`]; "the light number doesn't seem to impact
/// the 960 all that heavily", so there it only gathers what the passes' 32
/// would have dropped); `off` for none. On his phone a staged
/// heavy fight's frame is 1.4 ms cheaper at 4, half of what its lights cost.
/// **At night a laser's and a PPC's light is its own** (his word too):
/// neither gathered nor counted among the `most`, so a beam crossing a dark
/// scene lights where it flies.
pub const GROUPS_LEVER: &str = "MERCS_LIGHTS_GROUPS";

/// The platform's `most` with the lever unset.
#[must_use]
pub const fn platform_groups() -> usize {
    if cfg!(any(target_os = "android", target_os = "macos")) {
        4
    } else {
        30
    }
}

/// The share of the longer reach two lights may stand apart to be
/// gathered, with the lever's count alone.
pub const GROUPS_SHARE: f32 = 0.5;

/// [`GROUPS_LEVER`]'s count and share, `None` for nothing gathered.
#[must_use]
pub fn groups() -> Option<(usize, f32)> {
    static ASKED: std::sync::OnceLock<Option<(usize, f32)>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| groups_of(std::env::var(GROUPS_LEVER).ok().as_deref()))
}

/// The lever's words: a count of 1 or more, and a share from 0 to the
/// whole reach after a comma; anything else (`off`), none; unset, the
/// platform's count at the share of half.
#[must_use]
pub fn groups_of(word: Option<&str>) -> Option<(usize, f32)> {
    let Some(word) = word else {
        return Some((platform_groups(), GROUPS_SHARE));
    };
    let mut parts = word.split(',').map(str::trim);
    let most = parts.next()?.parse::<usize>().ok().filter(|n| *n >= 1)?;
    let share = match parts.next() {
        Some(share) => share
            .parse::<f32>()
            .ok()
            .filter(|s| s.is_finite() && *s > 0.0)?
            .min(1.0),
        None => GROUPS_SHARE,
    };
    Some((most, share))
}

/// **The frame's lights gathered down to `most`** ([`GROUPS_LEVER`]): while
/// more are left, the two nearest of one law within `share` of the longer
/// one's reach become one, at their middle by their strongest channels,
/// their colours summed, its reach the longer's and half their distance,
/// the player's if either is; a pair that holds the light at `held` (the
/// blast's shadows') stands at that light's place. Where no such pair is
/// left it stops, with more than `most`. With `beams_apart` (a night
/// scene) a laser's or a PPC's light is never one of a pair and is not
/// counted among the `most`.
#[must_use]
pub fn gathered(
    mut lights: Vec<Tagged>,
    most: usize,
    share: f32,
    held: Option<Vec3>,
    beams_apart: bool,
) -> Vec<Tagged> {
    let strength = |light: &PointLight| {
        light
            .colour
            .iter()
            .copied()
            .fold(0.0f32, f32::max)
            .max(1e-6)
    };
    let apart = |tagged: &Tagged| beams_apart && tagged.beam;
    while lights.iter().filter(|t| !apart(t)).count() > most.max(1) {
        let mut nearest: Option<(usize, usize, f32)> = None;
        for a in 0..lights.len() {
            for b in a + 1..lights.len() {
                if apart(&lights[a]) || apart(&lights[b]) {
                    continue;
                }
                let (one, other) = (&lights[a].light, &lights[b].light);
                if one.falloff != other.falloff {
                    continue;
                }
                let long = one.radius.max(other.radius);
                let apart = one.position.minus(other.position).length();
                if apart <= share * long && nearest.is_none_or(|(_, _, least)| apart < least) {
                    nearest = Some((a, b, apart));
                }
            }
        }
        let Some((a, b, apart)) = nearest else {
            break;
        };
        let other = lights.remove(b);
        let one = &mut lights[a];
        let (w1, w2) = (strength(&one.light), strength(&other.light));
        let fixed = held.filter(|at| {
            at.minus(one.light.position).length() <= 8.0
                || at.minus(other.light.position).length() <= 8.0
        });
        let (p, q) = (one.light.position, other.light.position);
        let share_of = w2 / (w1 + w2);
        one.light.position = fixed.unwrap_or_else(|| {
            Vec3::new(
                p.x + (q.x - p.x) * share_of,
                p.y + (q.y - p.y) * share_of,
                p.z + (q.z - p.z) * share_of,
            )
        });
        for k in 0..3 {
            one.light.colour[k] += other.light.colour[k];
        }
        one.light.radius = one.light.radius.max(other.light.radius) + apart * 0.5;
        one.own |= other.own;
        one.beam |= other.beam;
    }
    lights
}

/// **Lights that stand together taken as one** ([`MERGE_LEVER`]): in the
/// frame's order, a light joins the first group of its own reach and law
/// whose first light stands within `share` of that reach of it, else begins
/// a group. A group is one light at its lights' middle (each weighed by its
/// strongest channel), its colour their sum, the player's if any of them is.
/// A group holding the light at `held` (the one that casts the blast's
/// shadows, which its receivers find by its place) stands at that light's
/// own place. The groups keep the order of their first lights.
#[must_use]
pub fn merged(lights: Vec<Tagged>, share: f32, held: Option<Vec3>) -> Vec<Tagged> {
    struct Group {
        first: PointLight,
        own: bool,
        beam: bool,
        colour: [f32; 3],
        middle: [f64; 3],
        weight: f64,
        fixed: Option<Vec3>,
    }
    let near = |a: Vec3, b: Vec3, reach: f32| a.minus(b).length() <= reach;
    let mut groups: Vec<Group> = Vec::with_capacity(lights.len());
    for tagged in lights {
        let light = tagged.light;
        let weight = f64::from(
            light
                .colour
                .iter()
                .copied()
                .fold(0.0f32, f32::max)
                .max(1e-6),
        );
        let fixed = held
            .filter(|at| near(*at, light.position, 8.0))
            .map(|_| light.position);
        let place = [light.position.x, light.position.y, light.position.z].map(f64::from);
        let joined = groups.iter_mut().find(|g| {
            g.first.radius.to_bits() == light.radius.to_bits()
                && g.first.falloff == light.falloff
                && near(g.first.position, light.position, share * light.radius)
        });
        match joined {
            Some(group) => {
                for (k, at) in place.iter().enumerate() {
                    group.colour[k] += light.colour[k];
                    group.middle[k] += at * weight;
                }
                group.weight += weight;
                group.own |= tagged.own;
                group.beam |= tagged.beam;
                group.fixed = group.fixed.or(fixed);
            }
            None => groups.push(Group {
                first: light,
                own: tagged.own,
                beam: tagged.beam,
                colour: light.colour,
                middle: place.map(|c| c * weight),
                weight,
                fixed,
            }),
        }
    }
    groups
        .into_iter()
        .map(|g| {
            #[allow(clippy::cast_possible_truncation)]
            let middle = g.middle.map(|c| (c / g.weight) as f32);
            Tagged {
                light: PointLight {
                    position: g
                        .fixed
                        .unwrap_or_else(|| Vec3::new(middle[0], middle[1], middle[2])),
                    colour: g.colour,
                    ..g.first
                },
                own: g.own,
                beam: g.beam,
            }
        })
        .collect()
}

/// **`MERCS_LIGHTS_CENSUS=on`** (the Mali lane, a measurement instrument):
/// every 600 frames' lights, a frame's mean: how many by reach (a shot's
/// 100 m, an effect's or a fire's 200 m, any other), and how many groups
/// [`merged`] would leave at a fiftieth, a twentieth and a tenth of the
/// reach. Nothing printed unset; it changes no light.
pub const CENSUS_LEVER: &str = "MERCS_LIGHTS_CENSUS";

/// Count one frame's `lights` for [`CENSUS_LEVER`].
pub fn census(lights: &[Tagged]) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var(CENSUS_LEVER).is_ok_and(|v| v.trim() == "on")) {
        return;
    }
    // Frames; lights; of 100 m, of 200 m, other; groups at three shares; the most a frame held.
    static SUMS: std::sync::Mutex<[u64; 9]> = std::sync::Mutex::new([0; 9]);
    let mut sums = SUMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    sums[0] += 1;
    sums[1] += lights.len() as u64;
    for t in lights {
        sums[match t.light.radius {
            r if (r - 10_000.0).abs() < 1.0 => 2,
            r if (r - 20_000.0).abs() < 1.0 => 3,
            _ => 4,
        }] += 1;
    }
    for (k, share) in [0.02, 0.05, 0.1].into_iter().enumerate() {
        sums[5 + k] += merged(lights.to_vec(), share, None).len() as u64;
    }
    sums[8] = sums[8].max(lights.len() as u64);
    if sums[0] >= 600 {
        #[allow(clippy::cast_precision_loss)]
        let per = |v: u64| v as f64 / sums[0] as f64;
        println!(
            "lights census ({CENSUS_LEVER}): {} frames, a frame's mean: {:.1} lights (at most {}): {:.1} of 100 m (shots), {:.1} of 200 m (effects, fires), {:.1} other; taken together within 2% of their reach {:.1}, 5% {:.1}, 10% {:.1}",
            sums[0],
            per(sums[1]),
            sums[8],
            per(sums[2]),
            per(sums[3]),
            per(sums[4]),
            per(sums[5]),
            per(sums[6]),
            per(sums[7]),
        );
        *sums = [0; 9];
    }
}

/// One of the frame's lights, whether one of the player's shots carries
/// it, and whether it is a laser's or a PPC's (a beam's).
#[derive(Debug, Clone, Copy)]
pub struct Tagged {
    pub light: PointLight,
    pub own: bool,
    pub beam: bool,
}

/// **How much `light` shows** from `eye` to views looking along `forwards`:
/// none where its reach lies wholly behind every view's eye, else its
/// strongest channel by the share of the view its reach fills, which is
/// whole within the reach and `(reach / distance)²` beyond it.
#[must_use]
pub fn weight(light: &PointLight, eye: Vec3, forwards: &[Vec3]) -> f32 {
    let to = light.position.minus(eye);
    if !forwards.iter().any(|f| to.dot(*f) > -light.radius) {
        return 0.0;
    }
    let strength = light.colour.iter().copied().fold(0.0f32, f32::max);
    let distance = to.length().max(light.radius).max(1.0);
    let share = light.radius / distance;
    strength * share * share
}

/// **The frame's lights the passes take**: all of them, in order, where
/// there are no more than `most` or `falloff` is off (the original's box);
/// else the `most` that [`weight`] puts first, with up to [`OWN`] of them the
/// player's strongest shots, in the frame's order.
#[must_use]
pub fn pick(
    lights: Vec<Tagged>,
    eye: Vec3,
    forwards: &[Vec3],
    most: usize,
    falloff: bool,
) -> Vec<Tagged> {
    if !falloff || lights.len() <= most {
        return lights;
    }
    let weights: Vec<f32> = lights
        .iter()
        .map(|t| weight(&t.light, eye, forwards))
        .collect();
    let mut order: Vec<usize> = (0..lights.len()).collect();
    order.sort_by(|&a, &b| weights[b].total_cmp(&weights[a]).then(a.cmp(&b)));
    let mut kept = vec![false; lights.len()];
    // The player's shots first, as many as they hold places, if they show.
    for &i in order
        .iter()
        .filter(|&&i| lights[i].own && weights[i] > 0.0)
        .take(OWN.min(most))
    {
        kept[i] = true;
    }
    let held = kept.iter().filter(|&&k| k).count();
    for &i in order
        .iter()
        .filter(|&&i| !kept[i])
        .take(most - held)
        .collect::<Vec<_>>()
    {
        kept[i] = true;
    }
    lights
        .into_iter()
        .zip(kept)
        .filter_map(|(t, k)| k.then_some(t))
        .collect()
}

/// **The pick's figures** (`MERCS_LIGHT_PICK_STATS=1`), a line every
/// [`STATS_FRAMES`] frames, and one for each of the first [`FIRST_FRAMES`]:
/// the frames over the handful, the most lights a frame held, and the
/// player's shots' lights the first handful would have left out against
/// those the pick leaves out.
pub const STATS_LEVER: &str = "MERCS_LIGHT_PICK_STATS";
const STATS_FRAMES: u32 = 120;
const FIRST_FRAMES: u32 = 8;

#[must_use]
pub fn stats_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var(STATS_LEVER).is_ok_and(|v| v.trim() == "1"))
}

#[derive(Default)]
struct Tally {
    frames: u32,
    over: u32,
    most_lights: usize,
    own: usize,
    own_first_lost: usize,
    own_picked_lost: usize,
}

static TALLY: std::sync::Mutex<Tally> = std::sync::Mutex::new(Tally {
    frames: 0,
    over: 0,
    most_lights: 0,
    own: 0,
    own_first_lost: 0,
    own_picked_lost: 0,
});

/// Count one frame's `lights` and the `kept` the pick chose from them.
pub fn count(lights: &[Tagged], kept: &[Tagged], most: usize) {
    let Ok(mut t) = TALLY.lock() else {
        return;
    };
    let own = lights.iter().filter(|l| l.own).count();
    t.frames += 1;
    t.over += u32::from(lights.len() > most);
    t.most_lights = t.most_lights.max(lights.len());
    t.own += own;
    t.own_first_lost += own - lights.iter().take(most).filter(|l| l.own).count();
    t.own_picked_lost += own - kept.iter().filter(|l| l.own).count();
    // The first few frames a line each: the self-test composes only a
    // handful, after its steps (`selftest-frames`).
    static SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let seen = SEEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if seen < FIRST_FRAMES || t.frames >= STATS_FRAMES {
        println!(
            "light pick: {} frames, {} over {most} lights, at most {}; the player's shots' \
             lights {}, the first {most} left out {}, the pick {}",
            t.frames, t.over, t.most_lights, t.own, t.own_first_lost, t.own_picked_lost
        );
        *t = Tally::default();
    }
}

/// **The impacts' flashes ranked under every other light** (ADR 0255,
/// `debris::flash`): `kept`, the frame's other lights as [`pick`] left
/// them, unchanged and first; then of `flashes`, those that show
/// ([`weight`] over none), the strongest first, into the places `kept`
/// left of `most`. So a burst of hits never takes a fire's, a blast's or a
/// beacon's place: their pick is made before the flashes are looked at.
#[must_use]
pub fn after_the_rest(
    mut kept: Vec<Tagged>,
    flashes: Vec<PointLight>,
    eye: Vec3,
    forwards: &[Vec3],
    most: usize,
) -> Vec<Tagged> {
    let room = most.saturating_sub(kept.len());
    if room == 0 || flashes.is_empty() {
        return kept;
    }
    let mut ranked: Vec<(f32, PointLight)> = flashes
        .into_iter()
        .map(|light| (weight(&light, eye, forwards), light))
        .filter(|(w, _)| *w > 0.0)
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    kept.extend(ranked.into_iter().take(room).map(|(_, light)| Tagged {
        light,
        own: false,
        beam: false,
    }));
    kept
}

/// **The flashes' figures** under [`STATS_LEVER`], a line every
/// [`STATS_FRAMES`] frames: the other lights kept (and of them the 200 m
/// ones, the effects' and the fires'), summed over the frames, which are
/// the same with the flashes on or off; the flashes offered and taken.
pub fn count_flashes(rest: &[Tagged], offered: usize, taken: usize) {
    static SUMS: std::sync::Mutex<[usize; 5]> = std::sync::Mutex::new([0; 5]);
    let Ok(mut sums) = SUMS.lock() else {
        return;
    };
    sums[0] += 1;
    sums[1] += rest.len();
    sums[2] += rest
        .iter()
        .filter(|t| (t.light.radius - 20_000.0).abs() < 1.0)
        .count();
    sums[3] += offered;
    sums[4] += taken;
    if sums[0] >= STATS_FRAMES as usize {
        println!(
            "light pick flashes: {} frames, the rest kept {} (of 200 m, the effects' and fires' {}), flashes offered {}, taken {}",
            sums[0], sums[1], sums[2], sums[3], sums[4]
        );
        *sums = [0; 5];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(x: f32, z: f32, radius: f32, strength: f32, own: bool) -> Tagged {
        Tagged {
            light: PointLight {
                position: Vec3::new(x, 0.0, z),
                radius,
                colour: [strength; 3],
                falloff: true,
            },
            own,
            beam: false,
        }
    }

    const EYE: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    const AHEAD: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    /// **A busy frame's lights gathered to a few** ([`gathered`]): the
    /// nearest pairs first, their colours summed at their middle by
    /// strength, their reach the longer's and half their distance; nothing
    /// farther apart than the share of the longer reach; a small fire taken
    /// into a large light beside it; the shadows' light keeps its place.
    #[test]
    fn a_busy_frames_lights_are_gathered_to_a_few() {
        let all = vec![
            light(0.0, 0.0, 1_000.0, 1.0, false),
            light(100.0, 0.0, 1_000.0, 3.0, true),
            light(400.0, 0.0, 1_000.0, 1.0, false),
            light(5_000.0, 0.0, 1_000.0, 1.0, false),
            light(3_000.0, 0.0, 2_000.0, 1.0, false),
        ];
        // To four: the nearest pair alone, at its middle by strength.
        let four = gathered(all.clone(), 4, 0.5, None, false);
        assert_eq!(four.len(), 4);
        assert_eq!(four[0].light.colour, [4.0; 3]);
        assert!(four[0].own);
        assert!((four[0].light.position.x - 75.0).abs() < 1e-3);
        assert!((four[0].light.radius - 1_050.0).abs() < 1e-3);
        // To one: the third joins them; the two far ones stay, nothing
        // within half the longer reach of either.
        let few = gathered(all.clone(), 1, 0.5, None, false);
        assert_eq!(few.len(), 3);
        assert_eq!(few[0].light.colour, [5.0; 3]);
        assert!((few[0].light.radius - 1_212.5).abs() < 1e-3);
        assert_eq!(few[1].light.position, all[3].light.position);
        assert_eq!(few[2].light.radius.to_bits(), 2_000.0f32.to_bits());
        // Already few enough: every light as it was.
        assert_eq!(gathered(all.clone(), 5, 0.5, None, false).len(), 5);
        // A small fire beside a large light goes into it.
        let pair = vec![
            light(0.0, 0.0, 2_000.0, 2.0, false),
            light(100.0, 0.0, 200.0, 1.0, false),
        ];
        let joined = gathered(pair, 1, 0.5, None, false);
        assert_eq!(joined.len(), 1);
        assert_eq!(joined[0].light.colour, [3.0; 3]);
        assert!((joined[0].light.radius - 2_050.0).abs() < 1e-3);
        assert!((joined[0].light.position.x - 100.0 / 3.0).abs() < 1e-3);
        // The shadows' light keeps its place in its pair.
        let held = gathered(all.clone(), 4, 0.5, Some(all[0].light.position), false);
        assert_eq!(held[0].light.position, all[0].light.position);
        assert_eq!(held[0].light.colour, [4.0; 3]);
        // At night a beam's light is its own: never one of a pair, and
        // not counted among the most.
        let mut night = all.clone();
        night[1].beam = true;
        let kept = gathered(night.clone(), 1, 0.5, None, true);
        assert_eq!(kept.len(), 4);
        assert!(kept.iter().any(|t| t.beam
            && t.light.position == night[1].light.position
            && t.light.colour == [3.0; 3]));
        assert_eq!(kept[0].light.colour, [2.0; 3], "the two beside it joined");
        // By day it is gathered as any other.
        assert_eq!(gathered(night, 1, 0.5, None, false).len(), 3);
        // The lever's words; unset, the platform's count.
        assert_eq!(groups_of(None), Some((platform_groups(), GROUPS_SHARE)));
        assert_eq!(
            platform_groups(),
            if cfg!(any(target_os = "android", target_os = "macos")) {
                4
            } else {
                30
            }
        );
        assert_eq!(groups_of(Some("6")), Some((6, GROUPS_SHARE)));
        assert_eq!(groups_of(Some(" 3 , 0.25 ")), Some((3, 0.25)));
        assert_eq!(groups_of(Some("4,9")), Some((4, 1.0)));
        for word in ["off", "0", "", "3,x"] {
            assert_eq!(groups_of(Some(word)), None, "{word}");
        }
    }

    /// **Lights that stand together are one** ([`merged`]): a volley's
    /// three within a twentieth of their reach become one at their middle
    /// with their colours' sum, the player's if any is; a light of another
    /// reach, or farther off, stays itself, in the frame's order; the light
    /// that casts the blast's shadows keeps its own place; and the lever
    /// takes a share, nothing else.
    #[test]
    fn lights_that_stand_together_are_one() {
        let volley = [
            light(0.0, 0.0, 1_000.0, 1.0, false),
            light(30.0, 0.0, 1_000.0, 1.0, true),
            light(0.0, 30.0, 1_000.0, 2.0, false),
        ];
        let far = light(500.0, 0.0, 1_000.0, 1.0, false);
        let other = light(10.0, 0.0, 2_000.0, 1.0, false);
        let all = vec![volley[0], other, volley[1], far, volley[2]];
        let kept = merged(all.clone(), 0.05, None);
        assert_eq!(kept.len(), 3);
        let one = kept[0];
        assert_eq!(one.light.colour, [4.0; 3]);
        assert!(one.own);
        assert!(
            (one.light.position.x - 7.5).abs() < 1e-3,
            "{:?}",
            one.light.position
        );
        assert!((one.light.position.z - 15.0).abs() < 1e-3);
        assert_eq!(kept[1].light.position, other.light.position);
        assert_eq!(kept[2].light.position, far.light.position);
        // The shadows' light keeps its place, whichever it is in its group.
        let held = merged(all.clone(), 0.05, Some(volley[2].light.position));
        assert_eq!(held[0].light.position, volley[2].light.position);
        assert_eq!(held[0].light.colour, [4.0; 3]);
        // Nothing within the share: every light as it was.
        let apart = merged(all.clone(), 0.001, None);
        assert_eq!(apart.len(), all.len());
        assert_eq!(merge_share_of(Some("0.05")), Some(0.05));
        assert_eq!(merge_share_of(Some("3")), Some(0.5));
        for word in [Some("off"), Some("0"), Some("")] {
            assert_eq!(merge_share_of(word), None, "{word:?}");
        }
        assert_eq!(
            merge_share_of(None),
            cfg!(target_os = "android").then_some(ANDROID_MERGE_SHARE)
        );
    }

    #[test]
    fn no_more_than_the_handful_is_the_list_as_it_was() {
        let lights: Vec<_> = (0..4)
            .map(|i| light(0.0, -1_000.0 * i as f32, 10.0, 1.0, false))
            .collect();
        let kept = pick(lights.clone(), EYE, &[AHEAD], 4, true);
        assert_eq!(kept.len(), 4);
        for (a, b) in kept.iter().zip(&lights) {
            assert_eq!(a.light.position, b.light.position);
        }
    }

    #[test]
    fn the_box_keeps_the_first_handful_untouched() {
        let lights: Vec<_> = (0..6)
            .map(|i| light(0.0, -100.0 * i as f32, 10.0, 1.0, false))
            .collect();
        let kept = pick(lights.clone(), EYE, &[AHEAD], 4, false);
        assert_eq!(
            kept.len(),
            6,
            "the passes cut the box's list themselves, as before"
        );
    }

    #[test]
    fn far_and_hidden_fires_give_way_to_a_near_bolt() {
        // Four fires behind the eye and far, filling the handful in the
        // frame's order, then the bolt ahead, last.
        let mut lights: Vec<_> = (0..4)
            .map(|i| light(0.0, -5_000.0 - i as f32, 600.0, 1.0, false))
            .collect();
        lights.push(light(0.0, 300.0, 400.0, 0.5, false));
        let kept = pick(lights, EYE, &[AHEAD], 4, true);
        assert_eq!(kept.len(), 4);
        assert!(
            kept.iter().any(|l| l.light.position.z == 300.0),
            "the bolt ahead is kept"
        );
    }

    #[test]
    fn a_light_behind_one_view_shows_in_another() {
        let behind = light(0.0, -2_000.0, 300.0, 1.0, false).light;
        assert_eq!(weight(&behind, EYE, &[AHEAD]), 0.0);
        assert!(weight(&behind, EYE, &[AHEAD, Vec3::new(0.0, 0.0, -1.0)]) > 0.0);
    }

    #[test]
    fn the_players_shots_hold_their_places() {
        // Six strong fires ahead, then three faint far shots of the
        // player's: two of them are kept over the weakest fires.
        let mut lights: Vec<_> = (0..6)
            .map(|i| light(i as f32, 500.0, 600.0, 1.0, false))
            .collect();
        lights.extend((0..3).map(|i| light(i as f32, 9_000.0 + i as f32, 300.0, 0.2, true)));
        let kept = pick(lights, EYE, &[AHEAD], 4, true);
        assert_eq!(kept.len(), 4);
        let own: Vec<_> = kept
            .iter()
            .filter(|l| l.light.position.z > 8_000.0)
            .collect();
        assert_eq!(own.len(), OWN, "two places for the player's shots");
        assert!(
            own.iter().all(|l| l.light.position.z < 9_002.0),
            "the nearer two, the stronger"
        );
    }

    #[test]
    fn a_held_place_no_shot_takes_goes_to_the_rest() {
        let lights: Vec<_> = (0..6)
            .map(|i| light(i as f32, 500.0, 600.0, 1.0, false))
            .collect();
        assert_eq!(pick(lights, EYE, &[AHEAD], 4, true).len(), 4);
    }

    #[test]
    fn a_shot_out_of_sight_holds_no_place() {
        let mut lights: Vec<_> = (0..6)
            .map(|i| light(i as f32, 500.0, 600.0, 1.0, false))
            .collect();
        lights.push(light(0.0, -9_000.0, 300.0, 1.0, true));
        let kept = pick(lights, EYE, &[AHEAD], 4, true);
        assert!(kept.iter().all(|l| l.light.position.z > 0.0));
    }
}

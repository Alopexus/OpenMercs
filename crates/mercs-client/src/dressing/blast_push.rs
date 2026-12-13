//! **The trees pushed by a blast** (the owner, 2026-11-01: "A nearby
//! exploding Mech or vehicle should push nearby trees back with its
//! shockwave, in time with the blast, before they spring back").
//!
//! **Every explosion Enhanced draws** (the owner's pick: by its size), as
//! the debris keeps them (`debris::Blast`): a Mech's or a vehicle's death
//! and its secondary bursts, an ammunition bin, a missile, a stomped car,
//! the nuke. Each sends a front out from where it went off at
//! [`Law::speed`]; a copy it has reached is shoved straight away from it
//! and springs back (`instanced.wgsl`'s `blast_push`), by the same sway
//! weight and amplitude the wind moves it by, so a rock, a street prop or
//! a broken tree, which have none, stand still. Its reach is
//! [`Law::reach`] times its fireball's width, and its push at its middle
//! [`Law::push`] times the copy's sway for a death's fireball, by the
//! square root of its width beside a death's ([`DEATH_WIDTH`]) and at most
//! [`MOST`] times that, falling off as the square of the share of its
//! reach still to go: a death's reaches 112 m and shoves a tree beside it
//! about 3.5 m at its top, a missile's reaches 28 m and stirs a tree it
//! lands by, and the nuke's reaches 800 m.
//!
//! **Presentation only**, and Enhanced's only, as the dressing and the
//! debris are: nothing simulated reads a drawn tree. Its numbers are chosen
//! by eye, not measured. [`LEVER`] turns it off or retunes it.

use mercs_render::device::{MAX_WIND_BLASTS, WindBlast};

use super::STEPS_PER_SECOND;

/// `MERCS_TREE_BLAST=off`, or `<push>,<reach>,<speed>` (a death's push in
/// sways, the reach in fireball widths, the front's speed in metres a
/// second); a part left out or unreadable keeps its default.
pub const LEVER: &str = "MERCS_TREE_BLAST";

/// A death's fireball across, world units (`debris::EXPLOSIONS`' effect
/// 13): the blast whose push is [`Law::push`].
pub const DEATH_WIDTH: f32 = 1_400.0;
/// The most a blast pushes, in multiples of a death's.
pub const MOST: f32 = 3.0;
/// How long after its front has gone past its reach a blast is still
/// drawn: the swing has died away to about 1% (`BLAST_SETTLE`'s 0.9 s).
pub const SETTLE_SECONDS: f64 = 4.0;

/// **An explosion as the trees feel it**: where it went off, the tick it
/// did (a death's secondary bursts are a little later), and its fireball
/// across, world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    pub at: [f64; 3],
    pub tick: i32,
    pub width: f32,
}

/// **The push's three numbers**: a death's push at its middle, in
/// multiples of a copy's sway; the reach, in fireball widths; and the
/// front's speed, world units a second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Law {
    pub push: f32,
    pub reach: f32,
    pub speed: f32,
}

impl Law {
    /// A death's push ten times the wind's, a reach of eight fireballs, and
    /// a front at 250 m/s: slower than sound, so it is seen crossing a wood.
    pub const DEFAULT: Law = Law {
        push: 10.0,
        reach: 8.0,
        speed: 25_000.0,
    };

    /// The law a [`LEVER`] word says: `None` for `off`.
    #[must_use]
    pub fn of(word: Option<&str>) -> Option<Law> {
        let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
            return Some(Law::DEFAULT);
        };
        if word.eq_ignore_ascii_case("off") {
            return None;
        }
        let parts: Vec<Option<f32>> = word
            .split(',')
            .map(|p| {
                p.trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0)
            })
            .collect();
        let part = |n: usize, default: f32| parts.get(n).copied().flatten().unwrap_or(default);
        Some(Law {
            push: part(0, Law::DEFAULT.push),
            reach: part(1, Law::DEFAULT.reach),
            speed: part(2, Law::DEFAULT.speed / 100.0) * 100.0,
        })
    }

    /// The flight's law, from [`LEVER`], read once.
    #[must_use]
    pub fn flight() -> Option<Law> {
        static LAW: std::sync::OnceLock<Option<Law>> = std::sync::OnceLock::new();
        *LAW.get_or_init(|| Law::of(std::env::var(LEVER).ok().as_deref()))
    }

    /// A blast `width` across: its push at its middle and its reach.
    #[must_use]
    pub fn of_width(self, width: f32) -> (f32, f32) {
        let share = (width.max(0.0) / DEATH_WIDTH).sqrt().min(MOST);
        (self.push * share, self.reach * width.max(0.0))
    }
}

/// **This frame's blasts for the copies placed about `eye`**, at `now`
/// (ticks, the frame's presented time): each blast gone off and not yet
/// settled, about the eye; past [`MAX_WIND_BLASTS`] those whose reach
/// comes nearest the eye. The rest are zero, no blast.
#[must_use]
pub fn wind_blasts(
    blasts: &[Blast],
    eye: [f64; 3],
    now: f64,
    law: Law,
) -> [WindBlast; MAX_WIND_BLASTS] {
    let mut live: Vec<(f64, WindBlast)> = blasts
        .iter()
        .filter_map(|blast| {
            let seconds = (now - f64::from(blast.tick)) / STEPS_PER_SECOND;
            let (push, reach) = law.of_width(blast.width);
            let crossed = f64::from(reach) / f64::from(law.speed);
            if seconds < 0.0 || seconds >= crossed + SETTLE_SECONDS || push <= 0.0 {
                return None;
            }
            let at: [f64; 3] = std::array::from_fn(|k| blast.at[k] - eye[k]);
            let from_eye = (at[0] * at[0] + at[1] * at[1] + at[2] * at[2]).sqrt();
            #[allow(clippy::cast_possible_truncation)]
            let wind = WindBlast {
                at: at.map(|c| c as f32),
                seconds: seconds as f32,
                speed: law.speed,
                reach,
                push,
            };
            Some((from_eye - f64::from(reach), wind))
        })
        .collect();
    live.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = [WindBlast::default(); MAX_WIND_BLASTS];
    for (slot, (_, wind)) in out.iter_mut().zip(live) {
        *slot = wind;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn death(at: [f64; 3], tick: i32) -> Blast {
        Blast {
            at,
            tick,
            width: DEATH_WIDTH,
        }
    }

    #[test]
    fn the_lever_turns_it_off_or_retunes_it() {
        assert_eq!(Law::of(None), Some(Law::DEFAULT));
        assert_eq!(Law::of(Some(" ")), Some(Law::DEFAULT));
        assert_eq!(Law::of(Some("OFF")), None);
        assert_eq!(
            Law::of(Some("4, 6, 340")),
            Some(Law {
                push: 4.0,
                reach: 6.0,
                speed: 34_000.0,
            })
        );
        // A part left out or unreadable keeps its default.
        assert_eq!(
            Law::of(Some("4,,x")),
            Some(Law {
                push: 4.0,
                ..Law::DEFAULT
            })
        );
        assert_eq!(Law::of(Some("-1")), Some(Law::DEFAULT));
    }

    /// A death pushes [`Law::push`] and reaches eight fireballs; a missile
    /// and the nuke by the root of their widths; nothing more than [`MOST`]
    /// deaths.
    #[test]
    fn a_blast_pushes_by_its_size() {
        let law = Law::DEFAULT;
        assert_eq!(law.of_width(DEATH_WIDTH), (10.0, 11_200.0));
        let (missile, reach) = law.of_width(350.0);
        assert!((missile - 5.0).abs() < 1e-5 && (reach - 2_800.0).abs() < 1e-3);
        let (nuke, reach) = law.of_width(10_000.0);
        assert!((nuke - 26.726).abs() < 1e-3 && reach == 80_000.0);
        assert_eq!(law.of_width(20_000.0).0, 30.0);
        assert_eq!(law.of_width(0.0).0, 0.0);
    }

    /// **A blast is drawn from the tick it goes off until it has settled**:
    /// not before (a death's later secondaries), and not once its front
    /// has crossed its reach and [`SETTLE_SECONDS`] more have gone; about
    /// the eye, its seconds since.
    #[test]
    fn a_blast_is_drawn_from_its_tick_until_it_settles() {
        let law = Law::DEFAULT;
        let eye = [250_000.0, 300.0, -180_000.0];
        let at = [251_000.0, 100.0, -183_000.0];
        let blasts = [death(at, 1_000)];
        let crossed = 11_200.0 / 25_000.0;
        let ticks = |seconds: f64| 1_000.0 + seconds * STEPS_PER_SECOND;
        assert_eq!(wind_blasts(&blasts, eye, 999.0, law)[0].push, 0.0, "before");
        let drawn = wind_blasts(&blasts, eye, ticks(0.5), law)[0];
        assert_eq!(drawn.at, [1_000.0, -200.0, -3_000.0]);
        assert!((drawn.seconds - 0.5).abs() < 1e-5);
        assert_eq!(
            (drawn.push, drawn.reach, drawn.speed),
            (10.0, 11_200.0, 25_000.0)
        );
        let late = ticks(crossed + SETTLE_SECONDS - 0.01);
        assert!(wind_blasts(&blasts, eye, late, law)[0].push > 0.0);
        let settled = ticks(crossed + SETTLE_SECONDS);
        assert_eq!(
            wind_blasts(&blasts, eye, settled, law)[0].push,
            0.0,
            "settled"
        );
    }

    /// Past [`MAX_WIND_BLASTS`] the blasts whose reach comes nearest the eye
    /// are kept: a nuke far off, whose reach takes in the eye, before a
    /// death nearer but out of reach.
    #[test]
    fn past_the_most_the_nearest_reaches_are_kept() {
        let law = Law::DEFAULT;
        let eye = [0.0; 3];
        let mut blasts: Vec<Blast> = (0..12)
            .map(|k| death([20_000.0 + f64::from(k) * 1_000.0, 0.0, 0.0], 0))
            .collect();
        blasts.push(Blast {
            at: [60_000.0, 0.0, 0.0],
            tick: 0,
            width: 10_000.0,
        });
        let kept = wind_blasts(&blasts, eye, 10.0, law);
        assert!(kept.iter().all(|w| w.push > 0.0));
        assert_eq!(kept[0].at[0], 60_000.0, "the nuke's reach takes in the eye");
        let deaths: Vec<f32> = kept[1..].iter().map(|w| w.at[0]).collect();
        assert_eq!(
            deaths,
            [
                20_000.0, 21_000.0, 22_000.0, 23_000.0, 24_000.0, 25_000.0, 26_000.0
            ]
        );
    }
}

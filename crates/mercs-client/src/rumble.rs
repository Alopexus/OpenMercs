//! **The controller's rumble**, as two motor levels a frame: the heavy motor
//! (low and strong) and the light one (high and weak), each `0..=1`.
//!
//! Nothing here is recovered: the original had no force feedback on a pad.
//! The owner asked for it (2026-09-25). The flight raises [`Cue`]s as things
//! happen to the player's Mech, and [`Rumble::levels`] mixes whatever is
//! still ringing into the two levels `crate::pad::set_rumble` sends, scaled
//! by the player's strength setting. No `gilrs` here: this is what a
//! backend for another platform would read too.

/// Something the pilot should feel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cue {
    /// A foot coming down, from a Mech of this many tons.
    Footfall { tons: f32 },
    /// One of the player's weapons discharging.
    Fire(Weapon),
    /// Damage the player's Mech took, armour and structure together, in
    /// points: a step's, which the flight sums over a frame before it is
    /// felt (see [`Rumble::cue`]).
    Hit { points: f32 },
    /// The Mech coming down from a jump.
    Landing,
    /// An explosion, this many metres from the player.
    Blast { metres: f32 },
    /// The reactor shutting down on heat.
    Shutdown,
    /// The player's Mech destroyed.
    Destroyed,
}

/// What kind of kick a weapon gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    /// Autocannons, Gauss, machine guns: a hard, short knock.
    Ballistic,
    /// PPCs and lasers: a crackle on the light motor.
    Energy,
    /// Missile racks: a shove as the salvo leaves.
    Missile,
}

/// One cue still ringing: its peak on each motor, how long it lasts and how
/// long it has run.
#[derive(Debug, Clone, Copy)]
struct Ring {
    heavy: f32,
    light: f32,
    seconds: f32,
    age: f32,
}

/// The mixer.
#[derive(Debug, Default)]
pub struct Rumble {
    rings: Vec<Ring>,
    /// The jets, felt for as long as they burn.
    jets: bool,
}

/// The most rings kept at once; a salvo of twenty does not need twenty.
const MOST_RINGS: usize = 24;

impl Rumble {
    /// Feel `cue`.
    pub fn cue(&mut self, cue: Cue) {
        let (heavy, light, seconds) = match cue {
            // A light Mech's step is barely there; an assault's is a thud.
            Cue::Footfall { tons } => {
                let weight = ((tons - 20.0) / 80.0).clamp(0.0, 1.0);
                (0.12 + 0.28 * weight, 0.0, 0.12)
            }
            Cue::Fire(Weapon::Ballistic) => (0.55, 0.25, 0.1),
            Cue::Fire(Weapon::Energy) => (0.1, 0.45, 0.16),
            Cue::Fire(Weapon::Missile) => (0.35, 0.35, 0.22),
            // Ten points is a solid hit; forty is as hard as it gets.
            // Scraps of damage, a fire's or a burning wreck's a tick at a
            // time, are too little to feel; the caller sums a frame's.
            Cue::Hit { points } => {
                let force = (points.max(0.0) / 40.0).sqrt().min(1.0);
                if force < 0.05 {
                    return;
                }
                (force, force * 0.6, 0.18 + 0.2 * force)
            }
            Cue::Landing => (0.6, 0.15, 0.2),
            // Felt out to about a hundred and fifty metres, hardest close.
            Cue::Blast { metres } => {
                let near = (1.0 - metres / 150.0).clamp(0.0, 1.0);
                if near <= 0.0 {
                    return;
                }
                (0.8 * near * near, 0.3 * near, 0.35)
            }
            Cue::Shutdown => (0.5, 0.0, 0.6),
            Cue::Destroyed => (1.0, 0.8, 1.2),
        };
        if self.rings.len() >= MOST_RINGS {
            self.rings.remove(0);
        }
        self.rings.push(Ring {
            heavy,
            light,
            seconds,
            age: 0.0,
        });
    }

    /// Whether the jets are burning.
    pub fn jets(&mut self, burning: bool) {
        self.jets = burning;
    }

    /// Silence: a paused mission, or one left.
    pub fn stop(&mut self) {
        self.rings.clear();
        self.jets = false;
    }

    /// Run `seconds` on and give the two levels, heavy then light, at
    /// `strength` (the player's setting, `0..=1`). Rings combine as
    /// independent shakes do, `1 - (1 - a)(1 - b)`, so two knocks feel
    /// harder than one and nothing passes full.
    pub fn levels(&mut self, seconds: f32, strength: f32) -> [f32; 2] {
        let mut calm = [1.0f32, 1.0];
        for ring in &mut self.rings {
            let left = 1.0 - ring.age / ring.seconds;
            // Sharp at the start and dying away, not a square pulse.
            let fall = left * left;
            calm[0] *= 1.0 - ring.heavy * fall;
            calm[1] *= 1.0 - ring.light * fall;
            ring.age += seconds.max(0.0);
        }
        self.rings.retain(|ring| ring.age < ring.seconds);
        if self.jets {
            calm[0] *= 1.0 - 0.14;
            calm[1] *= 1.0 - 0.22;
        }
        let strength = strength.clamp(0.0, 1.0);
        calm.map(|c| ((1.0 - c) * strength).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A knock rings and dies: strongest when it lands, gone once its time
    /// is up, and nothing at all at strength zero.
    #[test]
    fn a_cue_rings_and_dies_away() {
        let mut rumble = Rumble::default();
        rumble.cue(Cue::Fire(Weapon::Ballistic));
        let first = rumble.levels(0.016, 1.0);
        let later = rumble.levels(0.05, 1.0);
        assert!(first[0] > later[0] && later[0] > 0.0, "{first:?} {later:?}");
        for _ in 0..20 {
            rumble.levels(0.016, 1.0);
        }
        assert_eq!(rumble.levels(0.016, 1.0), [0.0, 0.0]);
        rumble.cue(Cue::Landing);
        assert_eq!(
            rumble.levels(0.016, 0.0),
            [0.0, 0.0],
            "strength zero is off"
        );
    }

    /// Harder things shake harder: an assault's step over a light's, a
    /// heavy hit over a graze, a blast close over one far off, and nothing
    /// from a blast out of reach or a hit of nothing.
    #[test]
    fn harder_things_shake_harder() {
        let peak = |cue| {
            let mut rumble = Rumble::default();
            rumble.cue(cue);
            rumble.levels(0.0, 1.0)[0]
        };
        assert!(peak(Cue::Footfall { tons: 100.0 }) > peak(Cue::Footfall { tons: 20.0 }));
        assert!(peak(Cue::Hit { points: 40.0 }) > peak(Cue::Hit { points: 3.0 }));
        assert!(peak(Cue::Blast { metres: 10.0 }) > peak(Cue::Blast { metres: 100.0 }));
        assert_eq!(peak(Cue::Blast { metres: 400.0 }), 0.0);
        assert_eq!(peak(Cue::Hit { points: 0.0 }), 0.0);
    }

    /// Two knocks at once feel harder than one, and nothing passes full.
    #[test]
    fn knocks_add_without_passing_full() {
        let mut one = Rumble::default();
        one.cue(Cue::Destroyed);
        let mut two = Rumble::default();
        two.cue(Cue::Destroyed);
        two.cue(Cue::Destroyed);
        let (a, b) = (one.levels(0.0, 1.0), two.levels(0.0, 1.0));
        assert!(b[1] > a[1] && b[0] <= 1.0 && b[1] <= 1.0, "{a:?} {b:?}");
    }

    /// The jets hum for as long as they burn, and stopping silences all.
    #[test]
    fn the_jets_hum_until_stopped() {
        let mut rumble = Rumble::default();
        rumble.jets(true);
        for _ in 0..100 {
            assert!(rumble.levels(0.016, 1.0)[1] > 0.0);
        }
        rumble.cue(Cue::Destroyed);
        rumble.stop();
        assert_eq!(rumble.levels(0.016, 1.0), [0.0, 0.0]);
    }
}

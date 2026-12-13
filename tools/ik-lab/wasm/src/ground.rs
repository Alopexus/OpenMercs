//! **The lab's grounds**: the bench's four (`gait_review.rs`'s `Ground`,
//! the same formulas `corpus_planted_walk.rs` drives on), laid along world
//! `z` as the corpus lays them, a field of bumps, a slope and a ledge. The gait reads these
//! functions and the page draws its ground mesh from the same ones.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground {
    Flat,
    /// Up at 1 in 3 for 1,200, level for 800, down at 1 in 3.
    Ramp,
    /// Five 80-unit risers 320 apart up, a landing, five down.
    Steps,
    /// A swell 700 high and 4,000 long: 29 degrees at its steepest.
    Hill,
    /// `amplitude sin(2 pi x / wavelength) sin(2 pi z / wavelength)`.
    Bumps {
        amplitude: f32,
        wavelength: f32,
    },
    /// A plane falling along `+z` at `degrees` (negative rises): a Mech
    /// walking its heading of zero goes down it.
    Slope {
        degrees: f32,
    },
    /// A roof at 0 and a street `drop` below it past an edge along `z` at
    /// `x = edge`: a Mech walking its heading of zero along `x = 0` stands
    /// on the roof (the simulation's support under its centre) with the
    /// foot on the edge's side over the drop, as on a building's edge.
    Ledge {
        drop: f32,
        edge: f32,
    },
}

impl Ground {
    pub fn from_code(code: i32, amplitude: f32, wavelength: f32) -> Self {
        match code {
            1 => Ground::Ramp,
            2 => Ground::Steps,
            3 => Ground::Hill,
            4 => Ground::Bumps {
                amplitude,
                wavelength: wavelength.max(10.0),
            },
            5 => Ground::Slope {
                degrees: amplitude.clamp(-60.0, 60.0),
            },
            6 => Ground::Ledge {
                drop: amplitude.max(0.0),
                edge: wavelength,
            },
            _ => Ground::Flat,
        }
    }

    /// The ground's height at a world point.
    pub fn height(self, x: f32, z: f32) -> f32 {
        match self {
            Ground::Flat => 0.0,
            Ground::Ramp => {
                let p = z.rem_euclid(4_000.0);
                if p < 800.0 {
                    0.0
                } else if p < 2_000.0 {
                    (p - 800.0) / 3.0
                } else if p < 2_800.0 {
                    400.0
                } else {
                    (400.0 - (p - 2_800.0) / 3.0).max(0.0)
                }
            }
            Ground::Steps => {
                let p = z.rem_euclid(4_000.0);
                let up = (0..5).filter(|i| p >= 600.0 + 320.0 * *i as f32).count();
                let down = (0..5).filter(|i| p >= 2_600.0 + 320.0 * *i as f32).count();
                80.0 * (up as f32 - down as f32)
            }
            Ground::Hill => {
                350.0 * (1.0 - (std::f32::consts::TAU * z.rem_euclid(4_000.0) / 4_000.0).cos())
            }
            Ground::Bumps {
                amplitude,
                wavelength,
            } => {
                let k = std::f32::consts::TAU / wavelength;
                amplitude * (k * x).sin() * (k * z).sin()
            }
            Ground::Slope { degrees } => -degrees.to_radians().tan() * z,
            Ground::Ledge { drop, edge } => {
                if x < edge {
                    0.0
                } else {
                    -drop
                }
            }
        }
    }
}

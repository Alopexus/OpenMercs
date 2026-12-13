//! **The simulation's own drive** for the lab: a real
//! `mercs_sim::mech::MechState`, built from the chassis's stock
//! configuration and stepped on the mission's ticks over the lab's ground,
//! so a jump, a skate on the jets and a fall off the ledge move the body as
//! the game moves it (the brief of round four: measure the simulation's laws
//! before building a stand-in, memory `the-sim-drifts-through-a-turn`).
//!
//! The Mech is built as `mission_runtime::mech_from_pair` builds one, less
//! what the drive never reads: its sections nominal and no weapons. The
//! world's two parameters are the lab's to set: the gravity's multiplier
//! (0.3 to 1.2 across the archive's maps; it scales the top speed as well
//! as the fall) and the climb correction's divisor (50,000 on 57 of the 68
//! maps; a fresh `MechState` holds the compiled 100,000).

use mercs_assets::mission_runtime as assembly;
use mercs_sim::damage::SectionDurability;
use mercs_sim::mech::{ChassisSpec, MechInput, MechState, SECTION_COUNT};
use mercs_sim::movement::{self, ClassicGravity, JumpJetControls};

use crate::TICKS_PER_SECOND;

/// The climb correction's divisor 57 of the 68 maps author.
pub const CLIMB_DIVISOR: f32 = 50_000.0;

/// What the lab knows of a chassis's stock configuration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stock {
    pub tonnage: i32,
    pub movement: i32,
    pub jump: i32,
    pub base_cooling: i32,
}

/// **A chassis's stock configuration**, found as the client finds a
/// chassis's key (`designations.rs`): the campaign's chassis table, its
/// stem's first eight characters against the chassis's name, and the key's
/// `00STD` record. `None` where neither names it or it has no movement.
pub fn stock(archive: &[u8], name: &str) -> Option<Stock> {
    mercs_campaign::catalog::CHASSIS
        .iter()
        .filter(|row| {
            row.stem
                .chars()
                .take(8)
                .collect::<String>()
                .eq_ignore_ascii_case(name)
        })
        .find_map(|row| {
            assembly::authored_config(archive, &format!("{}00STD", row.key.to_ascii_uppercase()))
        })
        .filter(|config| config.movement > 0)
        .map(|config| Stock {
            tonnage: config.tonnage,
            movement: config.movement,
            jump: config.jump,
            base_cooling: config.base_cooling,
        })
}

/// The jets the lab can fire: none, straight up (the jump), or pushing the
/// Mech one way (the arms of `classic_jump_jet_acceleration`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Jets {
    #[default]
    Off,
    Up,
    Forward,
    Back,
    Left,
    Right,
}

impl Jets {
    /// 0 off, 1 up, 2 forward, 3 back, 4 left, 5 right.
    pub fn from_code(code: i32) -> Self {
        match code {
            1 => Jets::Up,
            2 => Jets::Forward,
            3 => Jets::Back,
            4 => Jets::Left,
            5 => Jets::Right,
            _ => Jets::Off,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Jets::Off => "off",
            Jets::Up => "up",
            Jets::Forward => "forward",
            Jets::Back => "back",
            Jets::Left => "left",
            Jets::Right => "right",
        }
    }

    fn controls(self) -> JumpJetControls {
        JumpJetControls {
            forward: self == Jets::Forward,
            backward: self == Jets::Back,
            left: self == Jets::Left,
            right: self == Jets::Right,
        }
    }
}

/// One tick's controls: the throttle (signed, negative is reverse), the
/// turn (the stick, -1 to 1) and the jets.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Controls {
    pub throttle: f32,
    pub turn: f32,
    pub jets: Jets,
}

impl Controls {
    pub fn input(self) -> MechInput {
        MechInput {
            throttle: self.throttle.abs().min(1.0),
            reverse: self.throttle < 0.0,
            turn: self.turn.clamp(-1.0, 1.0),
            jump: self.jets != Jets::Off,
            jump_direction: self.jets.controls(),
            ..MechInput::default()
        }
    }
}

/// **The unit normal of the lab's ground** at `x`, `z`, facing up, from its
/// heights 10 units either side; `None` where it is level, as the support's
/// `normal_at` answers for a level face.
pub fn slope_normal(
    ground: &impl Fn(f32, f32) -> f32,
    x: f32,
    z: f32,
) -> Option<movement::Vector3> {
    const H: f32 = 10.0;
    let dx = (ground(x + H, z) - ground(x - H, z)) / (2.0 * H);
    let dz = (ground(x, z + H) - ground(x, z - H)) / (2.0 * H);
    if dx.abs() < 1e-6 && dz.abs() < 1e-6 {
        return None;
    }
    let n = (dx * dx + 1.0 + dz * dz).sqrt();
    Some(movement::Vector3 {
        x: -dx / n,
        y: 1.0 / n,
        z: -dz / n,
    })
}

/// **A Mech for the lab's drive**: the chassis's stock configuration (a
/// `jump` rating above zero replaces its own: the lab's, for a chassis with
/// none), standing at the origin facing `+z`, running, on a world of
/// `gravity` times the standard and `climb_divisor`.
pub fn mech(
    archive: &[u8],
    name: &str,
    jump: i32,
    gravity: f32,
    climb_divisor: f32,
) -> Option<MechState> {
    let stock = stock(archive, name)?;
    let actor = assembly::chassis_actor_data(archive, name);
    let section = SectionDurability {
        front_armor: 100.0,
        rear_armor: 50.0,
        internal: 100.0,
    };
    let spec = ChassisSpec {
        tonnage: stock.tonnage,
        movement: stock.movement,
        jump: if jump > 0 { jump } else { stock.jump },
        base_cooling: stock.base_cooling,
        actor_class: actor.as_ref().map_or(1, |a| a.actor_class),
        torso_pan_limit_degrees: actor.as_ref().map_or(90.0, |a| a.torso_pan_limit_degrees),
        collision_radius: actor.as_ref().map_or(0.0, |a| a.collision_radius),
        vertical_extent: actor.as_ref().map_or(0.0, |a| a.vertical_extent),
        rest_height: 0.0,
        model_floor: 0.0,
        wreck_floor: 0.0,
        sections: [section; SECTION_COUNT],
        ammunition: Vec::new(),
        weapons: Vec::new(),
        critical_slots: Default::default(),
        section_metadata: [0; SECTION_COUNT],
        durability_scale: 1.0,
        armour_multiplier: 1.0,
    };
    let magnitude = ClassicGravity::MULTIPLIER_ONE.magnitude() * gravity.max(0.05);
    let mut mech = MechState::new(spec, ClassicGravity::from_magnitude(magnitude));
    mech.climb_divisor = climb_divisor;
    // Enhanced's walk-off, as the lab draws Enhanced's walk: a slow one
    // pushed out from the ledge's wall (`RULE` 93, ADR 0128).
    mech.walkoff_push = mercs_sim::walkoff_push::WalkOffPush::Clear;
    Some(mech)
}

/// **The lab's Mech under the simulation's drive**: the `MechState`, the
/// time not yet stepped, and the last tick's readings.
pub struct SimDrive {
    pub mech: MechState,
    /// Seconds carried to the next frame's ticks.
    pending: f32,
    /// The ticks the last frame stepped.
    pub ticks: u32,
}

impl SimDrive {
    pub fn new(mech: MechState) -> Self {
        Self {
            mech,
            pending: 0.0,
            ticks: 0,
        }
    }

    /// One tick over `ground`: the support asked under the step's endpoint,
    /// as `MechState::step_over_support` asks it, and the face's normal
    /// there for the slope pull (`RULE` 99, ADR 0174), read from the
    /// ground's own heights either side ([`slope_normal`]); the drive asks
    /// it only under `SlopePull::Pulled` ([`Self::set_pull`]).
    pub fn tick(&mut self, controls: Controls, ground: &impl Fn(f32, f32) -> f32) {
        let input = controls.input();
        self.mech.step_over_sloped_support(
            &input,
            1,
            |at| ground(at.x, at.z),
            |at| slope_normal(ground, at.x, at.z),
        );
    }

    /// **The slope pull** (`RULE` 99, ADR 0174) on or off: the game pulls
    /// a Mech along a slope past 7.2 degrees under both presets since round
    /// eleven; the lab's drive stood level before (`Level`, the default).
    pub fn set_pull(&mut self, on: bool) {
        self.mech.slope_pull = if on {
            mercs_sim::slope_pull::SlopePull::Pulled
        } else {
            mercs_sim::slope_pull::SlopePull::Level
        };
    }

    /// **A frame of `dt` seconds**: as many ticks as fall in it on the
    /// mission's clock (the ghost's accumulator), the rest carried.
    pub fn advance(&mut self, dt: f32, controls: Controls, ground: &impl Fn(f32, f32) -> f32) {
        self.pending += dt;
        let tick = 1.0 / TICKS_PER_SECOND;
        self.ticks = 0;
        while self.pending >= tick {
            self.pending -= tick;
            self.tick(controls, ground);
            self.ticks += 1;
        }
    }

    /// The feet's place, world.
    pub fn position(&self) -> [f32; 3] {
        let p = self.mech.position;
        [p.x, p.y, p.z]
    }

    /// The feet over the ground under them.
    pub fn height(&self, ground: &impl Fn(f32, f32) -> f32) -> f32 {
        let p = self.mech.position;
        p.y - ground(p.x, p.z)
    }

    /// The horizontal velocity, units a second.
    pub fn velocity(&self) -> [f32; 2] {
        [
            self.mech.motion_x.velocity * TICKS_PER_SECOND,
            self.mech.motion_z.velocity * TICKS_PER_SECOND,
        ]
    }

    /// The vertical speed, units a second (up positive).
    pub fn climb(&self) -> f32 {
        self.mech.motion_y.velocity * TICKS_PER_SECOND
    }

    /// The speed the throttle commands along the heading, units a second
    /// (`MechState::commanded_speed`, as the client feeds the gait).
    pub fn commanded(&self) -> f32 {
        self.mech.commanded_speed() * TICKS_PER_SECOND
    }

    /// The share of the fuel left, 0 to 1 (0 for a chassis with no jets).
    pub fn fuel(&self) -> f32 {
        (self.mech.jump_fuel.max(0) as f32 / movement::JUMP_FUEL_CAPACITY as f32).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::Ground;

    fn archive() -> Option<Vec<u8>> {
        let prj = std::env::var("MERCS_PRJ").ok()?;
        std::fs::read(prj).ok()
    }

    /// The walking chassis the lab offers, each with its stock
    /// configuration.
    fn chassis(archive: &[u8]) -> Vec<(String, Stock)> {
        let group = mercs_formats::prj_directory::parse_group(archive, "BWD").unwrap();
        let mut names: Vec<String> = group
            .symbols
            .iter()
            .map(|s| s.name.to_ascii_lowercase())
            .filter(|name| crate::walks(archive, name))
            .collect();
        names.dedup();
        names
            .into_iter()
            .filter_map(|name| stock(archive, &name).map(|s| (name, s)))
            .collect()
    }

    /// A tick's reading.
    #[derive(Debug, Clone, Copy)]
    struct Sample {
        supported: bool,
        firing: bool,
        y: f32,
        height: f32,
        climb: f32,
        speed: f32,
        commanded: f32,
        x: f32,
        heading: f32,
    }

    fn sample(drive: &SimDrive, ground: &impl Fn(f32, f32) -> f32) -> Sample {
        let [vx, vz] = drive.velocity();
        Sample {
            supported: drive.mech.supported,
            firing: drive.mech.jets_firing,
            y: drive.mech.position.y,
            height: drive.height(ground),
            climb: drive.climb(),
            speed: vx.hypot(vz),
            commanded: drive.commanded(),
            x: drive.mech.position.x,
            heading: drive.mech.heading_degrees,
        }
    }

    /// Run `ticks` with the controls `at` gives each tick, from `drive`.
    fn run(
        drive: &mut SimDrive,
        ground: &impl Fn(f32, f32) -> f32,
        ticks: usize,
        at: impl Fn(usize) -> Controls,
    ) -> Vec<Sample> {
        (0..ticks)
            .map(|t| {
                drive.tick(at(t), ground);
                sample(drive, ground)
            })
            .collect()
    }

    fn s(ticks: usize) -> f32 {
        ticks as f32 / TICKS_PER_SECOND
    }

    /// A take-off: ticks to unsupported and to 60 units, the climb there,
    /// the apex, the landing's climb, the time in the air, the speed kept.
    fn take_off(trace: &[Sample]) -> String {
        let off = trace.iter().position(|x| !x.supported);
        let at60 = trace.iter().position(|x| x.height > 60.0);
        let apex = trace.iter().map(|x| x.height).fold(0.0, f32::max);
        let landed = off.and_then(|o| trace[o..].iter().position(|x| x.supported).map(|l| l + o));
        let landing = landed.map(|l| trace[l.saturating_sub(1)].climb);
        format!(
            "off {:>5} s  60u {:>5} s (vy {:>6.0})  apex {:>6.0}  air {:>5} s  land vy {:>6.0}  speed kept {:>5.0}",
            off.map_or("-".into(), |o| format!("{:.3}", s(o + 1))),
            at60.map_or("-".into(), |o| format!("{:.3}", s(o + 1))),
            at60.map_or(0.0, |o| trace[o].climb),
            apex,
            match (off, landed) {
                (Some(o), Some(l)) => format!("{:.2}", s(l - o)),
                _ => "-".into(),
            },
            landing.unwrap_or(0.0),
            at60.map_or(0.0, |o| trace[o].speed),
        )
    }

    /// **The simulation's jets, take-off, skate, release and fall, per
    /// chassis** (round four's M1): a real `MechState` on a standard world
    /// (gravity 1, divisor 50,000), one tick at a time over the lab's
    /// grounds. Prints; asserts nothing but that it ran.
    ///
    ///   MERCS_PRJ=... cargo test --release --manifest-path
    ///   tools/ik-lab/wasm/Cargo.toml -- --ignored --nocapture jets
    #[test]
    #[ignore = "reads the archive (MERCS_PRJ)"]
    fn jets_census() {
        let Some(archive) = archive() else {
            eprintln!("MERCS_PRJ unset or unreadable");
            return;
        };
        let flat = |_: f32, _: f32| 0.0;
        let all = chassis(&archive);
        println!("{} walking chassis with a stock configuration", all.len());
        let g = ClassicGravity::MULTIPLIER_ONE.magnitude();
        // The lab's rating for a chassis with none: the median of the
        // archive's ratings over movement (so its thrust over gravity is
        // the median's).
        let mut ratios: Vec<f32> = all
            .iter()
            .filter(|(_, s)| s.jump > 0)
            .map(|(_, s)| s.jump as f32 / s.movement as f32)
            .collect();
        ratios.sort_by(f32::total_cmp);
        let median = ratios.get(ratios.len() / 2).copied().unwrap_or(1.0);
        println!(
            "jump/movement over the {} jump-capable: {:?} (median {median})",
            ratios.len(),
            ratios
        );

        // The turn: the stick's rate on the ground at a walk and a run.
        for (name, _) in all
            .iter()
            .filter(|(n, _)| n == "catapult" || n == "commando")
        {
            for throttle in [0.0_f32, 0.5, 1.0] {
                let mut d = SimDrive::new(mech(&archive, name, 0, 1.0, CLIMB_DIVISOR).unwrap());
                let tr = run(&mut d, &flat, 724, |_| Controls {
                    throttle,
                    turn: 1.0,
                    jets: Jets::Off,
                });
                let rate = (tr[723].heading - tr[543].heading) / s(180);
                println!("turn: {name} throttle {throttle}: stick +1 turns {rate:+.1} deg/s");
            }
        }

        for (name, stock) in &all {
            let jump = if stock.jump > 0 {
                stock.jump
            } else {
                (median * stock.movement as f32).round() as i32
            };
            let own = if stock.jump > 0 { "stock" } else { "lab's" };
            let fresh = || SimDrive::new(mech(&archive, name, jump, 1.0, CLIMB_DIVISOR).unwrap());
            let d = fresh();
            let ja = d.mech.jump_acceleration;
            let top = {
                let mut d = fresh();
                let tr = run(&mut d, &flat, 905, |_| Controls {
                    throttle: 1.0,
                    ..Controls::default()
                });
                tr[904].speed
            };
            println!(
                "\n== {name}: {}t movement {} jump {jump} ({own}): jets {:.4}/tick^2 = {:.2} g; top {top:.0} u/s; climb ceiling {:.0} u/s",
                stock.tonnage,
                stock.movement,
                ja,
                ja / g,
                CLIMB_DIVISOR / 3620.0 * TICKS_PER_SECOND
            );
            // Take-off from standing and from a full run, a 1 s and a full burn.
            for (from, lead) in [("standing", 0_usize), ("run", 905)] {
                for burn in [181_usize, 1810] {
                    let mut d = fresh();
                    run(&mut d, &flat, lead, |_| Controls {
                        throttle: 1.0,
                        ..Controls::default()
                    });
                    let throttle = if lead > 0 { 1.0 } else { 0.0 };
                    let tr = run(&mut d, &flat, burn + 3000, |t| Controls {
                        throttle,
                        turn: 0.0,
                        jets: if t < burn { Jets::Up } else { Jets::Off },
                    });
                    println!(
                        "  jump {from:<8} burn {:>4.1} s: {}",
                        s(burn),
                        take_off(&tr)
                    );
                }
            }
            // The skate: each direction, and forward with the stick held.
            for (jets, turn) in [
                (Jets::Forward, 0.0),
                (Jets::Back, 0.0),
                (Jets::Left, 0.0),
                (Jets::Right, 0.0),
                (Jets::Forward, 1.0),
            ] {
                for throttle in [0.0_f32, 1.0] {
                    let mut d = fresh();
                    let tr = run(&mut d, &flat, 1810, |_| Controls {
                        throttle,
                        turn,
                        jets,
                    });
                    let unsupported = tr.iter().filter(|x| !x.supported).count();
                    let rising = tr.iter().filter(|x| x.climb != 0.0).count();
                    let firing = tr.iter().filter(|x| x.firing).count();
                    let at = |sec: f32| tr[((sec * TICKS_PER_SECOND) as usize).min(1809)].speed;
                    let terminal = tr[1809].speed;
                    let to95 = tr.iter().position(|x| x.speed >= 0.95 * terminal);
                    println!(
                        "  skate {:<7} turn {turn} throttle {throttle}: unsupported {unsupported} climb!=0 {rising} firing {firing}/1810; speed 0.25 s {:.0}, 0.5 s {:.0}, 1 s {:.0}, 2 s {:.0}, 10 s {terminal:.0}; 95% at {} s; turned {:.0} deg",
                        jets.name(),
                        at(0.25),
                        at(0.5),
                        at(1.0),
                        at(2.0),
                        to95.map_or("-".into(), |t| format!("{:.2}", s(t))),
                        tr[1809].heading,
                    );
                }
            }
            // The skate over the hill, the bumps and the steps: does the
            // walk-off break it into hops?
            for (label, ground) in [
                ("hill", Ground::Hill),
                (
                    "bumps",
                    Ground::Bumps {
                        amplitude: 60.0,
                        wavelength: 900.0,
                    },
                ),
                ("steps", Ground::Steps),
                ("ramp", Ground::Ramp),
            ] {
                let h = move |x: f32, z: f32| ground.height(x, z);
                let mut d = fresh();
                d.mech.position.y = h(0.0, 0.0);
                let tr = run(&mut d, &h, 1810, |_| Controls {
                    throttle: 1.0,
                    turn: 0.0,
                    jets: Jets::Forward,
                });
                let unsupported = tr.iter().filter(|x| !x.supported).count();
                let mut hops = 0;
                let mut longest = 0;
                let mut run_len = 0;
                for w in tr.windows(2) {
                    if w[0].supported && !w[1].supported {
                        hops += 1;
                    }
                    if !w[1].supported {
                        run_len += 1;
                        longest = longest.max(run_len);
                    } else {
                        run_len = 0;
                    }
                }
                let high = tr.iter().map(|x| x.height).fold(0.0, f32::max);
                println!(
                    "  skate over {label:<6}: unsupported {unsupported} ticks in {hops} hops (longest {:.3} s), highest {high:.0} over the ground",
                    s(longest)
                );
            }
            // Released on the ground after 1 s and 3 s of skate, the
            // throttle at full and at none: the drive's deceleration and the
            // speed against the command over the next two seconds.
            for skate in [181_usize, 543] {
                for throttle in [1.0_f32, 0.0] {
                    let mut d = fresh();
                    let tr = run(&mut d, &flat, skate + 362, |t| Controls {
                        throttle,
                        turn: 0.0,
                        jets: if t < skate { Jets::Forward } else { Jets::Off },
                    });
                    let after = &tr[skate - 1..];
                    let decel = after
                        .windows(2)
                        .map(|w| (w[0].speed - w[1].speed) * TICKS_PER_SECOND)
                        .fold(0.0, f32::max);
                    let at = |sec: f32| after[(sec * TICKS_PER_SECOND) as usize];
                    let down = after.iter().position(|x| {
                        x.speed <= x.commanded.abs() + 0.05 * x.commanded.abs().max(100.0)
                    });
                    println!(
                        "  release after {:.0} s throttle {throttle}: speed {:.0} -> 0.25 s {:.0}, 0.5 s {:.0}, 1 s {:.0}, 2 s {:.0} (commanded {:.0}); within 5% at {} s; deceleration at most {decel:.0} u/s^2",
                        s(skate),
                        after[0].speed,
                        at(0.25).speed,
                        at(0.5).speed,
                        at(1.0).speed,
                        at(1.99).speed,
                        at(1.99).commanded,
                        down.map_or("-".into(), |t| format!("{:.2}", s(t))),
                    );
                }
            }
            // Off the ledge (a drop of 1,000 from 400 short of the edge,
            // facing it) at a walk and a run, and on the jets.
            for (label, throttle, jets) in [
                ("walk", 0.5, Jets::Off),
                ("run", 1.0, Jets::Off),
                ("skate", 1.0, Jets::Forward),
            ] {
                let ledge = Ground::Ledge {
                    drop: 1000.0,
                    edge: 400.0,
                };
                let h = move |x: f32, z: f32| ledge.height(x, z);
                let mut d = fresh();
                d.mech.heading_degrees = 90.0;
                let tr = run(&mut d, &h, 1810, |_| Controls {
                    throttle,
                    turn: 0.0,
                    jets,
                });
                let over = tr.iter().position(|x| x.x >= 400.0);
                let off = tr.iter().position(|x| !x.supported);
                let landed =
                    off.and_then(|o| tr[o..].iter().position(|x| x.supported).map(|l| l + o));
                println!(
                    "  ledge at a {label:<5}: speed {:.0}; centre over the edge {} s, unsupported {} s, on the street {} s after it, landing vy {:.0} u/s ({:.2} a tick)",
                    over.map_or(0.0, |o| tr[o].speed),
                    over.map_or("-".into(), |o| format!("{:.2}", s(o))),
                    off.map_or("-".into(), |o| format!("{:.2}", s(o))),
                    match (off, landed) {
                        (Some(o), Some(l)) => format!("{:.2}", s(l - o)),
                        _ => "-".into(),
                    },
                    landed.map_or(0.0, |l| tr[l - 1].climb),
                    landed.map_or(0.0, |l| tr[l - 1].climb / TICKS_PER_SECOND),
                );
            }
        }
    }

    /// **A jump on a slope** (ADR 0124): the default chassis, the heaviest
    /// with stock jets and the one with the weakest, from standing, a walk and a run (five
    /// seconds at the throttle on the slope first), up, down and across
    /// planes of 0, 5, 10, 20 and 30 degrees, a one-second burn straight up
    /// with the throttle held. Per case: the speed at the burn, the tick the
    /// Mech left the ground (counted from the first jet tick; `-` never),
    /// the ticks it was held on the ground during the burn, the most it
    /// stood over the ground under it and over where the burn began, the
    /// time in the air and the climb it landed with. Prints; asserts only
    /// that it ran. Each case under both rules of `mercs_sim::jump_lift`:
    /// the recovered snap (both original builds') and the correction.
    ///
    ///   MERCS_PRJ=... cargo test --release --manifest-path
    ///   tools/ik-lab/wasm/Cargo.toml -- --ignored --nocapture jump_slopes
    #[test]
    #[ignore = "reads the archive (MERCS_PRJ)"]
    fn jump_slopes() {
        use mercs_sim::jump_lift::JumpLift;
        let Some(archive) = archive() else {
            eprintln!("MERCS_PRJ unset or unreadable");
            return;
        };
        let all = chassis(&archive);
        let heavy = all
            .iter()
            .filter(|(_, s)| s.jump > 0)
            .max_by_key(|(_, s)| s.tonnage)
            .map(|(n, _)| n.clone())
            .unwrap();
        // The simulation's jets and walk take no tonnage, so the weakest
        // jets over the chassis's movement too.
        let weakest = all
            .iter()
            .filter(|(_, s)| s.jump > 0)
            .min_by(|a, b| {
                let ratio = |s: &Stock| s.jump as f32 / s.movement as f32;
                ratio(&a.1).total_cmp(&ratio(&b.1))
            })
            .map(|(n, _)| n.clone())
            .unwrap();
        let burn = 181_usize;
        for name in ["catapult".to_string(), heavy, weakest] {
            let fresh = || SimDrive::new(mech(&archive, &name, 0, 1.0, CLIMB_DIVISOR).unwrap());
            let d = fresh();
            let g = d.mech.gravity.magnitude();
            println!(
                "\n== {name}: {}t movement {} jump {}: jets {:.4}/tick^2, net of gravity {:.4}",
                d.mech.spec.tonnage,
                d.mech.spec.movement,
                d.mech.spec.jump,
                d.mech.jump_acceleration,
                d.mech.jump_acceleration - g,
            );
            for degrees in [0.0_f32, 5.0, 10.0, 20.0, 30.0] {
                let rise = degrees.to_radians().tan();
                for way in ["up", "down", "across"] {
                    if degrees == 0.0 && way != "up" {
                        continue;
                    }
                    let ground = move |x: f32, z: f32| match way {
                        "up" => z * rise,
                        "down" => -z * rise,
                        _ => x * rise,
                    };
                    for (gait, throttle) in [("standing", 0.0_f32), ("walk", 0.5), ("run", 1.0)] {
                        for rule in [JumpLift::Recovered, JumpLift::Climb] {
                            let mut d = fresh();
                            d.mech.jump_lift = rule;
                            let lead = run(&mut d, &ground, 905, |_| Controls {
                                throttle,
                                ..Controls::default()
                            });
                            let start = d.mech.position.y;
                            let speed = lead[904].speed;
                            let tr = run(&mut d, &ground, burn + 2400, |t| Controls {
                                throttle,
                                turn: 0.0,
                                jets: if t < burn { Jets::Up } else { Jets::Off },
                            });
                            let off = tr.iter().position(|x| !x.supported);
                            let held = tr[..burn].iter().filter(|x| x.supported).count();
                            let landed = off.and_then(|o| {
                                tr[o..].iter().position(|x| x.supported).map(|l| l + o)
                            });
                            let over = tr.iter().map(|x| x.height).fold(0.0, f32::max);
                            let gain = tr.iter().map(|x| x.y - start).fold(0.0, f32::max);
                            println!(
                                "  {degrees:>2.0} deg {way:<6} {gait:<8} {:<9} speed {speed:>4.0}: off {:>4}  held {held:>3}/{burn}  over ground {over:>6.0}  rise {gain:>6.0}  air {:>5} s  land vy {:>5.0}",
                                match rule {
                                    JumpLift::Recovered => "recovered",
                                    JumpLift::Climb => "climb",
                                },
                                off.map_or("-".into(), |o| format!("{}", o + 1)),
                                match (off, landed) {
                                    (Some(o), Some(l)) => format!("{:.2}", s(l - o)),
                                    _ => "-".into(),
                                },
                                landed.map_or(0.0, |l| tr[l - 1].climb),
                            );
                        }
                    }
                }
            }
        }
    }

    /// **Where a walk-off off the ledge lands** (`RULE` 93, ADR 0128): the
    /// lab's ledge (1,000 down past x = 400), each chassis facing it from
    /// the origin at a held throttle, under both builds' drop and Enhanced's
    /// push: the centre's distance past the edge at the touchdown against
    /// the chassis's collision radius.
    #[test]
    #[ignore = "reads the archive (MERCS_PRJ)"]
    fn ledge_push() {
        use mercs_sim::walkoff_push::WalkOffPush;
        let Some(archive) = archive() else {
            eprintln!("MERCS_PRJ unset or unreadable");
            return;
        };
        let ledge = Ground::Ledge {
            drop: 1000.0,
            edge: 400.0,
        };
        let h = move |x: f32, z: f32| ledge.height(x, z);
        for name in ["commando", "catapult", "timbrwlf", "atlas"] {
            let Some(base) = mech(&archive, name, 0, 1.0, CLIMB_DIVISOR) else {
                continue;
            };
            let radius = base.spec.collision_radius;
            for throttle in [0.1_f32, 0.15, 0.25, 0.5] {
                let land = |push: WalkOffPush| {
                    let mut d = SimDrive::new(base.clone());
                    d.mech.walkoff_push = push;
                    d.mech.heading_degrees = 90.0;
                    let tr = run(&mut d, &h, 6000, |_| Controls {
                        throttle,
                        turn: 0.0,
                        jets: Jets::Off,
                    });
                    let off = tr.iter().position(|x| !x.supported)?;
                    let landed = tr[off..].iter().position(|x| x.supported)? + off;
                    Some((tr[landed].x - 400.0, landed - off))
                };
                let (Some((was, ticks)), Some((now, now_ticks))) =
                    (land(WalkOffPush::Recovered), land(WalkOffPush::Clear))
                else {
                    println!("{name} at {throttle}: never landed");
                    continue;
                };
                println!(
                    "{name:<9} r {radius:>4} throttle {throttle:<4}: {ticks} ticks down; lands {was:>6.1} past the edge recovered, {now:>6.1} pushed",
                );
                assert_eq!(ticks, now_ticks, "the push changes no fall");
                assert!(now >= was, "{name} at {throttle}");
                assert!(now >= radius - 1.0 || now == was, "{name} at {throttle}");
            }
        }
    }
}

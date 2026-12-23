//! **What the server tells a pilot of his own Mech** (ADR 0117): the cues
//! of his step that his own client's prediction cannot make, because
//! another actor or the server's whole match made them, carried to him
//! alone as [`mercs_net::msg::Event::Told`] and presented on the client's
//! copy as single player's step presents them for its pilot.
//!
//! - **His blows** (`Pilot::hits`: a shot's, a splash's, a landing's, a
//!   contact's), a step's summed as the displays' hit reaction and the
//!   Enhanced jolt's size read them; the prediction's own (a landing) are
//!   not presented, so each blow is presented once, as the server dealt it.
//! - **A projectile's jolt** (`PlayerJolt`, `JoltCause::Projectile`); a
//!   landing's and a contact's are the prediction's own, at once.
//! - **A palette dip** (`Pilot::palette_dips`' rise: a blow on a breached
//!   head or centre torso, an ammunition explosion).
//! - **The sounds only the server makes him hear** ([`told_sound`]): those
//!   of [`TOLD_SOUNDS`], whoever asked; another body's start-up, landing or
//!   shutdown ([`ANOTHERS_SOUNDS`]), heard where it is; and the crash of
//!   his own Mech's fall. The prediction's own of these are left out
//!   ([`left_to_server`]), so each is heard once.
//! - **The computer lines of [`TOLD_LINES`]**: a critical hit, a kill, an
//!   enemy's power-up, a NARC's lock, an inspection out of range. Each is
//!   posted on the copy as his own computer posts one (spoken, or on the
//!   bar by his speech option).
//! - **A spoken line that is no computer line's**: an objective's
//!   announcement.

use mercs_net::msg::Cue;
use mercs_sim::audio::{self, SoundRequest, SpokenLine};
use mercs_sim::messages::{Posted, Tail, computer};
use mercs_sim::mission_runtime::{JoltCause, MissionRuntime, PlayerHit, PlayerJolt};
use mercs_sim::movement::Vector3;

/// **The sounds only the server makes him hear, whoever asked**, each from
/// a call that needs another actor or the server's damage: an AI's missile
/// lock made on him (`roll_ai_missile_lock`), an opposing actor's start-up,
/// a breach and a critical (the damage dispatcher's), an ammunition
/// explosion, an inspection's tone (it resolves against the target), and
/// his MASC's malfunction, which the server rolls (`RULE` 147; its line on
/// the bar comes with it, [`present`]), or its gauge's warning (148).
pub const TOLD_SOUNDS: [i32; 7] = [
    audio::ENEMY_FIRE_SOUND,
    audio::STARTUP_OPPOSING_SOUND,
    audio::BREACH_SOUND,
    audio::CRITICAL_SOUND,
    audio::AMMUNITION_EXPLOSION_SOUND,
    audio::HUD_ON_SOUND,
    audio::MASC_MALFUNCTION_SOUND,
];

/// **Another body's sounds**, told when placed away from him: a start-up
/// (an AI actor's, another pilot's), a jump's landing, a heat shutdown
/// (`request_body_sounds`, heard by every pilot from where he stands). His
/// own are the prediction's, at once.
pub const ANOTHERS_SOUNDS: [i32; 4] = [
    audio::STARTUP_SOUND,
    audio::LANDING_HARD_SOUND,
    audio::LANDING_SOFT_SOUND,
    audio::SHUTDOWN_SOUND,
];

/// **How near him a body's sound is his own**, world units (a metre):
/// the step's collisions, after its body sounds, may push him a few units,
/// and no other body stands inside his.
pub const HIS_REACH: f32 = 100.0;

/// **The computer lines only the server posts him**: a critical hit, a
/// kill (`messages::kill_line`), an enemy's power-up, a NARC's lock made or
/// suffered, an inspection beyond its radius.
pub const TOLD_LINES: [usize; 10] = [
    computer::CRITICAL_HIT,
    computer::ENEMY_MECH_DESTROYED,
    computer::ENEMY_VEHICLE_DESTROYED,
    computer::ENEMY_AIRCRAFT_DESTROYED,
    computer::ENEMY_TARGET_DESTROYED,
    computer::ENEMY_TARGET_DESTROYED_ALT,
    computer::ENEMY_POWER_UP,
    computer::NARC_LOCK_ACQUIRED,
    computer::ENEMY_NARC_LOCK,
    computer::BEYOND_INSPECTION_RADIUS,
];

fn at_him(at: Vector3, his: Vector3) -> bool {
    (at.x - his.x).hypot(at.y - his.y).hypot(at.z - his.z) < HIS_REACH
}

/// **Whether a sound asked for a pilot whose Mech stands at `his` is the
/// server's to tell him**: one of [`TOLD_SOUNDS`]; one of
/// [`ANOTHERS_SOUNDS`] placed away from him; the crash of his own fall
/// (another Mech's fall the client's copy topples and sounds itself); his MASC
/// switching itself off, which is placed at him where his own switching is
/// not placed at all (`RULE` 148).
#[must_use]
pub fn told_sound(request: &SoundRequest, his: Vector3) -> bool {
    let placed_at_him = request.position.map(|at| at_him(at, his));
    TOLD_SOUNDS.contains(&request.resource)
        || (ANOTHERS_SOUNDS.contains(&request.resource) && placed_at_him == Some(false))
        || ([audio::CRASH_SOUND, audio::MASC_OFF_SOUND].contains(&request.resource)
            && placed_at_him == Some(true))
}

/// **Whether a sound the prediction asked for is left to the server**: one
/// of [`TOLD_SOUNDS`] (a landing's breach, say) or his fall's crash, heard
/// once, as the server's.
#[must_use]
pub fn left_to_server(resource: i32) -> bool {
    TOLD_SOUNDS.contains(&resource) || resource == audio::CRASH_SOUND
}

/// Whether a computer line is the server's to tell.
#[must_use]
pub fn told_line(line: usize) -> bool {
    TOLD_LINES.contains(&line)
}

/// The line a computer message speaks, as `post_message_to` makes it.
fn spoken_of(posted: &Posted) -> Option<SpokenLine> {
    let clips = posted.sounds();
    SpokenLine::new(
        clips.first().copied().unwrap_or(0),
        clips.get(1).copied().unwrap_or(0),
    )
}

/// `spoken` without one line for each of `posted` that `leave` takes.
fn spoken_without(
    spoken: &[SpokenLine],
    posted: &[Posted],
    leave: impl Fn(&Posted) -> bool,
) -> Vec<SpokenLine> {
    let mut out = spoken.to_vec();
    for p in posted.iter().filter(|p| leave(p)) {
        if let Some(line) = spoken_of(p)
            && let Some(i) = out.iter().position(|l| *l == line)
        {
            out.remove(i);
        }
    }
    out
}

/// `spoken`'s lines that one of `posted` which `keep` takes made, one line
/// for each, in `spoken`'s order.
fn spoken_of_posted(
    spoken: &[SpokenLine],
    posted: &[Posted],
    keep: impl Fn(&Posted) -> bool,
) -> Vec<SpokenLine> {
    let mut made: Vec<SpokenLine> = posted
        .iter()
        .filter(|p| keep(p))
        .filter_map(spoken_of)
        .collect();
    spoken
        .iter()
        .filter(|line| {
            made.iter()
                .position(|m| m == *line)
                .map(|i| made.remove(i))
                .is_some()
        })
        .copied()
        .collect()
}

/// **The prediction's own spoken lines**: those its own computer lines
/// made that the server does not tell (his reactor, his weapons' and
/// heat's warnings), what the client speaks of its own. Every other line
/// spoken to him is the server's, told as `Cue::Spoken` ([`cues_of`]): an
/// objective's announcement, which the prediction's sandbox also makes as
/// it runs the mission's objectives on the same clock (the fleet's
/// `net-score` lane measured the star's time-out told at tick 2172 and
/// kept from the prediction at 2172, heard twice), and a lancemate's
/// voice. So each is heard once, as the server makes it.
#[must_use]
pub fn own_spoken(sandbox: &MissionRuntime, pilot: usize) -> Vec<SpokenLine> {
    spoken_of_posted(sandbox.spoken_of(pilot), sandbox.messages_of(pilot), |p| {
        !told_line(p.line)
    })
}

fn tail_code(tail: Tail) -> (u8, u16) {
    match tail {
        Tail::None => (0, 0),
        Tail::Suffix(i) => (1, u16::try_from(i).unwrap_or(u16::MAX)),
        Tail::Component(i) => (2, u16::try_from(i).unwrap_or(u16::MAX)),
    }
}

fn tail_of(code: u8, index: u16) -> Tail {
    match code {
        1 => Tail::Suffix(usize::from(index)),
        2 => Tail::Component(usize::from(index)),
        _ => Tail::None,
    }
}

/// **The cues of pilot `p`'s step the server tells him**, after the step;
/// `dips_told` the count of his palette dips already told, kept.
#[must_use]
pub fn cues_of(runtime: &MissionRuntime, p: usize, dips_told: &mut u32) -> Vec<Cue> {
    let Some(pilot) = runtime.pilots.get(p) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // **The step's blows, summed as the client reads them** (the displays'
    // shake and a PPC's static each sum a frame's damage, and nothing reads
    // a blow's section): the charged (damage with heat, a PPC's) and the
    // rest, each at the section of its largest blow. A blow of heat alone
    // shakes nothing and is left out: his heat is his movement state's. A
    // fire riding on him strikes about sixteen times a step (ADR 0117).
    let mut sums: [Option<(f32, f32, usize, f32)>; 2] = [None, None];
    for hit in pilot.hits.iter().filter(|h| h.damage > 0.0) {
        let sum = sums[usize::from(hit.charged())].get_or_insert((0.0, 0.0, hit.section, 0.0));
        sum.0 += hit.damage;
        sum.1 += hit.heat;
        if hit.damage > sum.3 {
            sum.2 = hit.section;
            sum.3 = hit.damage;
        }
    }
    for (damage, heat, section, _) in sums.into_iter().flatten() {
        out.push(Cue::Hit {
            damage: damage.to_bits(),
            heat: heat.to_bits(),
            section: u8::try_from(section).unwrap_or(u8::MAX),
        });
    }
    for jolt in &pilot.jolts {
        if jolt.cause == JoltCause::Projectile {
            let v = jolt.vector;
            out.push(Cue::Jolt {
                vector: [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()],
            });
        }
    }
    for _ in *dips_told..pilot.palette_dips {
        out.push(Cue::Dip {
            ticks: u32::try_from(pilot.palette_dip_ticks.max(0)).unwrap_or(0),
        });
    }
    *dips_told = pilot.palette_dips;
    // **The sounds only the server makes him hear** (protocol 13).
    let his = pilot.mech.position;
    for request in runtime.sounds_of(p) {
        if told_sound(request, his) {
            out.push(Cue::Sound {
                resource: request.resource,
                options: request.options,
                at: request
                    .position
                    .map(|at| mercs_net::quant::quantise_position([at.x, at.y, at.z])),
            });
        }
    }
    // **The computer lines only the server posts him**, and the lines
    // spoken to him that no computer line of his made (an announcement).
    let posted = runtime.messages_of(p);
    for m in posted.iter().filter(|m| told_line(m.line)) {
        let (tail, index) = tail_code(m.tail);
        out.push(Cue::Line {
            line: u16::try_from(m.line).unwrap_or(u16::MAX),
            tail,
            index,
        });
    }
    for line in spoken_without(runtime.spoken_of(p), posted, |_| true) {
        out.push(Cue::Spoken {
            head: line.head,
            tail: line.tail,
        });
    }
    out
}

/// **A told cue, presented on the copy** (`runtime`, the client's, whose
/// pilot 0 is his): as single player's step leaves it for its pilot.
pub fn present(runtime: &mut MissionRuntime, cue: &Cue) {
    match *cue {
        Cue::Hit {
            damage,
            heat,
            section,
        } => {
            if let Some(pilot) = runtime.pilots.first_mut() {
                pilot.hits.push(PlayerHit {
                    damage: f32::from_bits(damage),
                    heat: f32::from_bits(heat),
                    section: usize::from(section),
                });
            }
        }
        Cue::Jolt { vector } => {
            if let Some(pilot) = runtime.pilots.first_mut() {
                let [x, y, z] = vector.map(f32::from_bits);
                pilot.jolts.push(PlayerJolt {
                    cause: JoltCause::Projectile,
                    vector: Vector3 { x, y, z },
                });
            }
        }
        Cue::Dip { ticks } => {
            if let Some(pilot) = runtime.pilots.first_mut() {
                pilot.palette_dips += 1;
                pilot.palette_dip_ticks = i32::try_from(ticks).unwrap_or(i32::MAX);
            }
        }
        Cue::Sound {
            resource,
            options,
            at,
        } => {
            let at = at.map(|q| {
                let [x, y, z] = mercs_net::quant::dequantise_position(q);
                Vector3 { x, y, z }
            });
            runtime.request_sound(resource, options, at);
            // The malfunction's line comes with its sound; under `RULE` 148
            // the same sound is the gauge's warning, and has none.
            if resource == audio::MASC_MALFUNCTION_SOUND
                && runtime.masc == mercs_sim::masc::Masc::Original
            {
                let tick = runtime.tick;
                runtime.message_bar.post(
                    mercs_sim::masc::MALFUNCTION_TEXT,
                    mercs_sim::message_bar::VOICE_PRIORITY,
                    mercs_sim::masc::TEXT_TICKS,
                    tick,
                );
            }
        }
        Cue::Line { line, tail, index } => {
            runtime.post_message(usize::from(line), tail_of(tail, index));
        }
        Cue::Spoken { head, tail } => {
            runtime.spoken.push(SpokenLine { head, tail });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(resource: i32, position: Option<Vector3>) -> SoundRequest {
        SoundRequest {
            resource,
            cue: audio::SoundCue::Unnamed,
            options: 0,
            position,
            placement: audio::Placement {
                delay_ticks: 0,
                volume: 100,
                pan: 0,
            },
        }
    }

    #[test]
    fn a_tail_travels_and_comes_back() {
        for tail in [Tail::None, Tail::Suffix(1), Tail::Component(7)] {
            let (code, index) = tail_code(tail);
            assert_eq!(tail_of(code, index), tail);
        }
    }

    #[test]
    fn his_own_body_is_his_and_anothers_is_told() {
        let his = Vector3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        // Pushed a few units after the step's body sounds: still his.
        let pushed = Vector3 { x: 9.0, ..his };
        let there = Vector3 { x: 5_000.0, ..his };
        for resource in ANOTHERS_SOUNDS {
            assert!(!told_sound(&request(resource, Some(his)), his));
            assert!(!told_sound(&request(resource, Some(pushed)), his));
            assert!(told_sound(&request(resource, Some(there)), his));
        }
        // His fall's crash is told; another's the copy's puppet sounds.
        assert!(told_sound(&request(audio::CRASH_SOUND, Some(his)), his));
        assert!(!told_sound(&request(audio::CRASH_SOUND, Some(there)), his));
        assert!(left_to_server(audio::CRASH_SOUND));
        // His MASC switching itself off is told; his own switch is his own.
        assert!(told_sound(&request(audio::MASC_OFF_SOUND, Some(his)), his));
        assert!(!told_sound(&request(audio::MASC_OFF_SOUND, None), his));
        assert!(!left_to_server(audio::MASC_OFF_SOUND));
        // The server's alone, wherever.
        for resource in TOLD_SOUNDS {
            assert!(told_sound(&request(resource, None), his));
            assert!(left_to_server(resource));
        }
        // His own weapons, jets and steps are the prediction's.
        assert!(!told_sound(&request(audio::JUMP_JET_SOUND, Some(his)), his));
        assert!(!left_to_server(audio::LANDING_SOFT_SOUND));
        assert!(!left_to_server(audio::STARTUP_SOUND));
    }

    #[test]
    fn a_told_lines_spoken_half_is_said_once() {
        let kill = Posted {
            line: computer::ENEMY_MECH_DESTROYED,
            tail: Tail::None,
        };
        let own = Posted {
            line: computer::REACTOR_ONLINE,
            tail: Tail::None,
        };
        let said = |p: &Posted| spoken_of(p).expect("a clip");
        let announcement = SpokenLine {
            head: 9_999,
            tail: None,
        };
        let spoken = vec![said(&own), said(&kill), announcement];
        // The prediction's own: the reactor's line alone, not the kill's
        // or the announcement, which the server tells.
        let mine = spoken_of_posted(&spoken, &[own, kill], |p| !told_line(p.line));
        assert_eq!(mine, vec![said(&own)]);
        // One line for each posting: the reactor's twice posted, once
        // spoken, is kept once.
        let once = spoken_of_posted(&spoken, &[own, own], |p| !told_line(p.line));
        assert_eq!(once, vec![said(&own)]);
        // The server's announcement alone, its computer lines told as lines.
        let told = spoken_without(&spoken, &[own, kill], |_| true);
        assert_eq!(told, vec![announcement]);
    }
}

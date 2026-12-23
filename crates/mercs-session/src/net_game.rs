//! **A net game's simulation, from the match's settings alone** (ADR 0111).
//!
//! A single-player flight resolves its rules in the client: the launch's
//! ruleset (Enhanced without a career) with the environment's overrides laid
//! over it, a recording's ruleset pinned over both, and the levers the
//! assembly reads ([`crate::levers`]). A net game's simulation takes **one
//! input**, [`MatchSettings`]: the launch, which names the scene, the
//! player's Mech, the lance and the ruleset. [`assemble`] builds the mission
//! from it with the levers sealed, so no environment variable on the
//! server's machine reaches the simulation every player shares.

use mercs_maths::Maths;
use std::collections::BTreeMap;

use mercs_app::turned_boxes::TurnedBoxes;
use mercs_assets::mission_runtime::Occupant;
use mercs_assets::mwm::{MercNetMap, Seat};
use mercs_campaign::career::Launch;
use mercs_campaign::ruleset::Ruleset;
use mercs_sim::match_options::MatchOptions;

use crate::assembly::{self, Assembled};
use crate::levers::Seal;
use crate::rules::FlightRules;

/// **The match's settings**: the single input of a net game's simulation.
/// The ruleset is the launch's ([`Launch::ruleset`]) and the host's options
/// are [`Self::options`]; nothing else reaches the simulation.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchSettings {
    pub launch: Launch,
    /// **The host's options** (MercNet's, `MW2NET.CFG`; phase 2): the
    /// simulation's match-options record (`MissionRuntime::match_options`).
    /// Single player's by default: no regeneration.
    pub options: MatchOptions,
    /// **A co-op mission's lance places flown by people** (ADR 0222 §7),
    /// indices into the launch's lance; empty in every other game, whose
    /// bytes are then what they were. The host and every client assemble a
    /// co-op mission with [`crate::coop::assemble_coop`] from them
    /// ([`assemble_scene`]).
    pub coop_people: Vec<usize>,
}

/// What ends a co-op mission's settings' bytes, after its lance places and
/// their count (protocol 25).
const COOP_TAG: &[u8] = b"COOPLANCE";

/// What follows the options' flag byte at the end of the settings' bytes:
/// the launch's codec ignores bytes past its own, and settings encoded
/// before the options decode with single player's.
const OPTIONS_TAG: &[u8] = b"MW2NET.CFG";

impl MatchSettings {
    /// The match over `launch`, with single player's options.
    #[must_use]
    pub fn new(launch: Launch) -> Self {
        Self {
            launch,
            options: MatchOptions::default(),
            coop_people: Vec::new(),
        }
    }

    /// The same match as a co-op mission with `people` flying these lance
    /// places.
    #[must_use]
    pub fn with_coop_people(mut self, people: Vec<usize>) -> Self {
        self.coop_people = people;
        self
    }

    /// The same match with the host's `options`.
    #[must_use]
    pub fn with_options(mut self, options: MatchOptions) -> Self {
        self.options = options;
        self
    }

    /// **The ruleset the match's simulation runs under**: the launch's,
    /// with a net game's cosmetic draws (`RULE` 84): the trail clouds draw
    /// from each player's own stream, so no camera moves the simulation
    /// every player shares, and a server, which has none, places none.
    ///
    /// **And `RULE` 129's sweep in place of 133's one cursor** (ADR 0260):
    /// the cursor is the simulation's under 133, the server's in a net game,
    /// and no message carries it to a client, whose HUD reads its own
    /// controller; so a Classic match flies the sweep with two cursors, as
    /// before 133, until the cursor is on the wire (a question for the
    /// owner). Its recording stores the sweep and replays as flown.
    ///
    /// **And the walk in place of `RULE` 134's toggle** (ADR 0266, Classic's
    /// column from 134): the toggle is one cursor too, and its march steps
    /// the cursor a client cannot see. The nearest thing to the owner's
    /// words (checklist 8: one weapon a click under chain fire, the group
    /// together only under group fire) that needs no wire change is the
    /// port's walk from before 129, two cursors: under chain fire a group key
    /// fires one weapon a press (the select, then the advance, the weapon
    /// stepped to), under group fire it fires the whole group
    /// (`MERCS_GROUP_FIRE`'s volley). Its recording stores the walk.
    ///
    /// **`RULE` 135's mode a group and 137's keys together fly as the
    /// ruleset says** (ADR 0267 and 0272, Enhanced's column; tester
    /// feedback item 32, protocol 30): each pilot's own status tells him
    /// his groups' modes (`OwnStatus::groups`), which his prediction steps
    /// from his own `\` at once and reconciles with, and his input carries
    /// every held group key (`InputState::fire_groups`). So a versus game
    /// and a co-op mission under Enhanced fly a mode a group, as single
    /// player does: in a versus game every group starts in chain fire (the
    /// launch's stock Mech has none set), in co-op each pilot starts with
    /// the modes saved on his Mech. Before protocol 30 both took the walk,
    /// one toggle for the whole Mech.
    #[must_use]
    pub fn ruleset(&self) -> Ruleset {
        let mut ruleset = self.launch.ruleset;
        ruleset.rules.cosmetic_draws = mercs_campaign::ruleset::CosmeticDraws::Presentation;
        match ruleset.rules.group_keys {
            mercs_campaign::ruleset::GroupKeys::Cursor => {
                ruleset.rules.group_keys = mercs_campaign::ruleset::GroupKeys::Sweep;
            }
            mercs_campaign::ruleset::GroupKeys::Toggle => {
                ruleset.rules.group_keys = mercs_campaign::ruleset::GroupKeys::Walk;
            }
            mercs_campaign::ruleset::GroupKeys::Walk
            | mercs_campaign::ruleset::GroupKeys::Sweep
            | mercs_campaign::ruleset::GroupKeys::Groups
            | mercs_campaign::ruleset::GroupKeys::Together
            | mercs_campaign::ruleset::GroupKeys::Shared => {}
        }
        ruleset
    }

    /// The flight's switches from [`Self::ruleset`], with no override.
    #[must_use]
    pub fn rules(&self) -> FlightRules {
        FlightRules::of(self.ruleset())
    }

    /// The settings as bytes, the career save's launch codec (what a server
    /// hands every player), then the options' record (the shell's flag byte
    /// and its words, [`MatchOptions::to_bytes`]) and [`OPTIONS_TAG`].
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = mercs_campaign::save::encode_launch(&self.launch);
        bytes.extend_from_slice(&self.options.to_bytes());
        bytes.extend_from_slice(OPTIONS_TAG);
        if !self.coop_people.is_empty() {
            let places: Vec<u8> = self
                .coop_people
                .iter()
                .filter_map(|&p| u8::try_from(p).ok())
                .take(usize::from(u8::MAX))
                .collect();
            bytes.extend_from_slice(&places);
            bytes.push(places.len() as u8);
            bytes.extend_from_slice(COOP_TAG);
        }
        bytes
    }

    /// The settings back from [`Self::encode`]'s bytes; bytes with no
    /// options (a launch alone) take single player's.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (bytes, coop_people) = match bytes.strip_suffix(COOP_TAG) {
            Some(rest) => {
                let (&count, rest) = rest
                    .split_last()
                    .ok_or("the match's settings: a co-op record with no count")?;
                let at = rest
                    .len()
                    .checked_sub(usize::from(count))
                    .ok_or("the match's settings: a co-op record cut short")?;
                let places = rest[at..].iter().map(|&p| usize::from(p)).collect();
                // A co-op mission's settings always carry the options.
                if !rest[..at].ends_with(OPTIONS_TAG) {
                    return Err("the match's settings: a co-op record without the options".into());
                }
                (&rest[..at], places)
            }
            None => (bytes, Vec::new()),
        };
        let record = bytes
            .strip_suffix(OPTIONS_TAG)
            .and_then(|rest| rest.split_last_chunk::<{ mercs_sim::match_options::ENCODED_LEN }>());
        let (launch, options) = match record {
            Some((launch, &record)) => (launch, MatchOptions::from_bytes(record)),
            None => (bytes, MatchOptions::default()),
        };
        mercs_campaign::save::decode_launch(launch)
            .map(|launch| {
                Self::new(launch)
                    .with_options(options)
                    .with_coop_people(coop_people)
            })
            .map_err(|error| format!("the match's settings: {error}"))
    }
}

/// **A scene's net game as its settings say**: a co-op mission
/// ([`crate::coop::assemble_coop`]) when they name lance places people fly,
/// seating each after the commander in lance order, else
/// [`assemble_pilots`] with `pilots`. `None` when the scene does not
/// assemble or seats fewer than `pilots`.
#[must_use]
pub fn assemble_scene(bytes: &[u8], settings: &MatchSettings, pilots: usize) -> Option<Assembled> {
    if settings.coop_people.is_empty() {
        return assemble_pilots(bytes, settings, pilots);
    }
    let (assembled, _) = crate::coop::assemble_coop(bytes, settings, &settings.coop_people)?;
    (assembled.session.runtime.pilots.len() >= pilots).then_some(assembled)
}

/// **A net game's mission, assembled from its settings alone**: the levers
/// sealed for the whole build, the rules the match's ruleset with no
/// override, the scene and the Mechs the launch's. `None`, said, when the
/// scene does not assemble.
#[must_use]
pub fn assemble(bytes: &[u8], settings: &MatchSettings) -> Option<Assembled> {
    assemble_pilots(bytes, settings, 1)
}

/// **[`assemble`] with `pilots` pilots** (phase 2): the scene's first
/// `pilots` spawns that are Mechs, each a pilot's, and a controller for each
/// in the session ([`crate::Session::step_pilots`] steps them). Friend and
/// foe are the scene's authored sides seen from each group
/// (`GroupRelations::of_authored_sides`, ADR 0113 section 6): a pilot on the
/// player's side sees what single player shows, one seated in an opposing
/// group sees it from there, and every pilot's own group is friendly. The
/// world is a network game's (`World::multiplayer`), as on a MercNet map
/// ([`assemble_map`]). `None` when the scene has fewer.
#[must_use]
pub fn assemble_pilots(bytes: &[u8], settings: &MatchSettings, pilots: usize) -> Option<Assembled> {
    let _seal = Seal::new();
    let rules = settings.rules();
    let repairs = crate::world_repair::options(&rules);
    let mut built = assembly::assemble_pilots(
        bytes,
        &[],
        None,
        Some(&settings.launch),
        &rules,
        repairs,
        pilots,
    )?;
    built.session.runtime.set_match_options(settings.options);
    let world = &mut built.session.runtime.world;
    world.relations = Some(mercs_sim::world::GroupRelations::of_authored_sides(
        &world.authored_sides(),
    ));
    world.multiplayer = true;
    Some(built)
}

/// **A net game on a MercNet map** (phase 2): [`assemble_pilots`] over
/// `map` laid beneath the archive with the star files `seats` write
/// ([`MercNetMap::seat`]), one pilot per seat, each standing at his group's
/// start. The launch names the map's scene, `<id>scn1`; its Mech is not
/// flown (a map includes no `userstar`), each seat's is. Friend and foe are
/// MercNet's: every group friendly to itself and hostile to every other
/// (`GroupRelations::every_group_hostile`, the census's D1, ADR 0113), and
/// the world is a network game's (`World::multiplayer`: the AI's player is
/// the nearest live pilot, D2). `None`, said, when the launch names another
/// scene, a seat has no start, or the map does not assemble.
#[must_use]
pub fn assemble_map(
    bytes: &[u8],
    settings: &MatchSettings,
    map: &MercNetMap,
    seats: &[Seat],
) -> Option<Assembled> {
    assemble_match(bytes, settings, map, seats, &[])
}

/// **How a net game measures a standing box collider turned off the
/// world's axes** (ADR 0203; the owner's net game on FREB, checklist 21,
/// then "Classic too", `RULE` 102): the match's ruleset's own column, its
/// own frame's box, the piece it draws, in Classic's and Enhanced's alike,
/// so a turned bridge deck on FREB no longer stops shots and holds Mechs up
/// up to 29.5 m beside it under either. Both original builds' world box of
/// its turned vertices only where the ruleset says so (a Custom set's
/// `TurnedBoxes::World`). The match's ruleset is the one input, the
/// server's and every client's alike, through [`FlightRules::of`] and
/// `world_repair::options`, so their worlds agree; a client before
/// protocol 24 would not.
#[must_use]
pub fn turned_boxes(ruleset: &Ruleset) -> TurnedBoxes {
    FlightRules::of(*ruleset).turned_boxes
}

/// **[`assemble_map`] with the empty seats filled by bots** (phase 2's
/// D11, the census's recommendation): the seats whose indices `bots` names
/// are a bot's, an AI actor standing at that seat's start in its group,
/// engaging at will, which scores as a pilot does
/// (`MissionRuntime::bots`) and is on the radar as every actor is; every
/// other seat is a pilot's, in seat order, pilot 0 the first. The host's
/// to call: the simulation steps a bot as it steps any AI actor, so a
/// session steps only the pilots. `None`, said, as [`assemble_map`], or
/// when every seat is a bot's.
#[must_use]
pub fn assemble_match(
    bytes: &[u8],
    settings: &MatchSettings,
    map: &MercNetMap,
    seats: &[Seat],
    bots: &[usize],
) -> Option<Assembled> {
    if !settings.launch.scene.eq_ignore_ascii_case(&map.scene()) {
        eprintln!(
            "the match names {}, not the map's scene {}",
            settings.launch.scene,
            map.scene()
        );
        return None;
    }
    let mut beneath = BTreeMap::new();
    if let Err(error) = map.seat(&mut beneath, seats) {
        eprintln!("{}: {error}", map.id);
        return None;
    }
    let occupants: Vec<Occupant> = (0..seats.len())
        .map(|seat| {
            if bots.contains(&seat) {
                Occupant::Bot
            } else {
                Occupant::Pilot
            }
        })
        .collect();
    let _seal = Seal::new();
    let rules = settings.rules();
    // The turned boxes among them, the ruleset's column ([`turned_boxes`]);
    // the assembly says which (`turned boxes: ...`).
    let repairs = crate::world_repair::options(&rules);
    let mut built = assembly::assemble_on(
        bytes,
        &beneath,
        &[],
        None,
        Some(&settings.launch),
        &rules,
        repairs,
        &occupants,
    )?;
    built.session.runtime.set_match_options(settings.options);
    let world = &mut built.session.runtime.world;
    world.relations = Some(mercs_sim::world::GroupRelations::every_group_hostile());
    world.multiplayer = true;
    let groups = mercs_assets::mwm::own_groups(seats, map.free_for_all());
    give_seats_their_groups(&mut built.session.runtime, &groups, &occupants);
    Some(built)
}

/// **Each seat in the group [`mercs_assets::mwm::own_groups`] gives it**
/// (ADR 0133): `groups[seat]` for the seat's pilot (the `k`th
/// [`Occupant::Pilot`] is pilot `k`) or bot (the `b`th [`Occupant::Bot`] is
/// `MissionRuntime::bots[b]`), on his record and on his world actor, which
/// is what friend and foe (`World::allegiance_seen_by`), the score's groups
/// and the AI's hostile walk read. **Such a seat is also stood
/// [`PAST_THE_START`] ahead of his start** (a labelled stand-in, ADR 0133):
/// the assembly stands a free-for-all map's second Mech of a start's group
/// on the first (the measured census: every one of the nine maps, both
/// presets, and facing away from where the first faces), so he is stood
/// that far along the first's heading, into the ground the start faces,
/// facing as the first does; the first step sets him on his ground
/// (`spawn_drop`). Only a seat whose group differs is touched, so
/// a match of no more pilots than starts, and single player, are as they
/// were. A net game's alone: [`assemble_match`] and the client's own build
/// of the match call it.
pub fn give_seats_their_groups(
    runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
    groups: &[u8],
    occupants: &[Occupant],
) {
    // Each seat's Mech: a pilot's index, or a bot's AI actor's.
    let (mut pilots, mut bots) = (0, 0);
    let places: Vec<Option<(bool, usize)>> = occupants
        .iter()
        .map(|occupant| match occupant {
            Occupant::Pilot => {
                pilots += 1;
                (pilots - 1 < runtime.pilots.len()).then_some((true, pilots - 1))
            }
            Occupant::Bot => {
                bots += 1;
                runtime.bots.get(bots - 1).map(|b| (false, b.ai))
            }
        })
        .collect();
    let group_of = |runtime: &mercs_sim::mission_runtime::MissionRuntime, place: (bool, usize)| {
        if place.0 {
            runtime.pilots[place.1].group
        } else {
            runtime.ai[place.1].group
        }
    };
    let starts: Vec<Option<u8>> = places
        .iter()
        .map(|place| place.map(|place| group_of(runtime, place)))
        .collect();
    for (seat, place) in places.iter().enumerate() {
        let (Some(place), Some(&group), Some(start)) = (*place, groups.get(seat), starts[seat])
        else {
            continue;
        };
        if group == start {
            continue;
        }
        // His start: the first seat of his start's group, who keeps it.
        let Some(first) =
            (0..seat).find(|&k| starts[k] == Some(start) && groups.get(k) == Some(&start))
        else {
            continue;
        };
        let Some(first) = places[first] else {
            continue;
        };
        let (from, heading) = {
            let mech = if first.0 {
                &runtime.pilots[first.1].mech
            } else {
                &runtime.ai[first.1].mech
            };
            (mech.position, mech.heading_degrees)
        };
        let (sin, cos) = heading.to_radians().sine_cosine();
        let (record_group, mech, actor_index) = if place.0 {
            let pilot = &mut runtime.pilots[place.1];
            (&mut pilot.group, &mut pilot.mech, pilot.actor_index)
        } else {
            let actor = &mut runtime.ai[place.1];
            (&mut actor.group, &mut actor.mech, Some(actor.actor_index))
        };
        *record_group = group;
        mech.position.x = from.x + PAST_THE_START * sin;
        mech.position.z = from.z + PAST_THE_START * cos;
        mech.integrated_position = mech.position;
        mech.heading_degrees = heading;
        mech.previous_heading_degrees = heading;
        let position = mech.position;
        if let Some(placement) = actor_index.and_then(|i| runtime.actors.get_mut(i)) {
            placement.x = position.x;
            placement.z = position.z;
            placement.heading_degrees = heading;
        }
        if let Some(handle) =
            actor_index.and_then(|i| runtime.actor_handles.get(i).copied().flatten())
            && let Some(actor) = runtime.world.actors.get_mut(i32::from(handle.slot()))
        {
            actor.group = u32::from(group);
            actor.position.x = position.x;
            actor.position.z = position.z;
            actor.heading_degrees = heading;
        }
    }
}

/// **How far ahead of his start a seat past the starts stands**
/// ([`give_seats_their_groups`]): 40 m, the spacing a team map's formation
/// puts between squadmates (the census's nearest two on BAS1 to BAS4), in
/// the scene's units (centimetres).
pub const PAST_THE_START: f32 = 4_000.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight_record;
    use mercs_app::input::ActionState;

    fn archive() -> Vec<u8> {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        std::fs::read(path).expect("the archive")
    }

    /// A match on `scene` flying the archive's own `configuration`.
    fn settings(bytes: &[u8], scene: &str, configuration: &str) -> MatchSettings {
        let config = mercs_assets::mission_runtime::authored_config(bytes, configuration)
            .expect("the configuration is in the archive");
        let mech = mercs_campaign::career::Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(1),
            chassis_key: configuration[..3].to_owned(),
            designation: configuration.to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: Some(0),
            pending_change: false,
            lab_committed: false,
            config,
        };
        MatchSettings::new(Launch {
            generated: None,
            crest: None,
            scene: scene.to_owned(),
            player: mercs_campaign::career::LanceSlot {
                mech,
                person: Some(0),
                person_name: "Pilot".to_owned(),
                attributes: [1, 500, 300, 400, 1, 0, 0, 0],
                livery: None,
            },
            lance: Vec::new(),
            aerotech: None,
            star_index: 0,
            ruleset: Ruleset::ENHANCED,
        })
    }

    /// The levers a single-player flight reads, set to something other
    /// than their defaults: the lance, the speech, the path's end, the
    /// autopilot's throttle, the credits, the corrections, the review
    /// levers, the stand-ins, the relief's recipe and the world's repairs.
    const LEVERS: &[(&str, &str)] = &[
        ("MERCS_LANCE", "2"),
        ("MERCS_LANCE_VOICE", "3"),
        ("MERCS_SPEECH", "0"),
        ("MERCS_PATH_END", "classic"),
        ("MERCS_AUTOPILOT_THROTTLE", "classic"),
        ("MERCS_LANDING_CREDIT", "player"),
        ("MERCS_BLAST_CREDIT", "wreck"),
        ("MERCS_BINDING_CORRECTIONS", "authored"),
        ("MERCS_HIDDEN_FAILURES", "authored"),
        ("MERCS_SENSOR_DAMAGE", "3"),
        ("MERCS_STRUCTURE_DAMAGE", "0.5"),
        ("MERCS_ARMOUR_STRIPPED", "1"),
        ("MERCS_PLACE_PLAYER", "0"),
        ("MERCS_GROUP_FIRE", "classic"),
        ("MERCS_HEAT_OVERRIDE", "classic"),
        ("MERCS_CONVERGENCE_MINIMUM", "100"),
        ("MERCS_RELIEF_RECIPE", "1"),
        ("MERCS_WORLD_ROAD", "authored"),
        ("MERCS_WORLD_UNBOUND", "flat"),
    ];

    /// What a built session is, as a replay's checkpoints see it: the hash
    /// at the start and every checkpoint over `ticks` idle ticks, and the
    /// settings the levers would move.
    fn fingerprint(assembled: Option<Assembled>, ticks: i32) -> Vec<String> {
        let mut session = assembled.expect("the match assembles").session;
        let runtime = &session.runtime;
        let mut seen = vec![format!(
            "speech {} path {:?} autopilot {} landing {:?} blast {:?} hud {:?} lance {:?}",
            runtime.speech,
            runtime.path_fly_on,
            runtime.autopilot_throttles_up,
            runtime.landing_credit,
            runtime.blast_credit,
            runtime.pilots[0].hud_element_states,
            runtime
                .ai
                .iter()
                .map(|actor| (actor.group, actor.formation_slot))
                .collect::<Vec<_>>(),
        )];
        seen.push(format!(
            "{:#x}",
            flight_record::state_hash(&session.runtime)
        ));
        let idle = ActionState::default();
        while session.runtime.tick < ticks {
            session.step(&idle);
            if session.runtime.tick % flight_record::CHECKPOINT_TICKS == 0 {
                seen.push(format!(
                    "{:#x}",
                    flight_record::state_hash(&session.runtime)
                ));
            }
        }
        seen
    }

    fn set_levers(on: bool) {
        for (name, value) in LEVERS {
            // SAFETY: every test here that reads or sets these variables
            // holds `crate::lever_lock` while it does.
            unsafe {
                if on {
                    std::env::set_var(name, value);
                } else {
                    std::env::remove_var(name);
                }
            }
        }
    }

    /// **A net game's session is deaf to the levers**: built from the same
    /// settings with every lever above set, it is the session built with
    /// none, at its start and at every checkpoint of six seconds; and the
    /// control, a single-player assembly of the same launch, is moved by
    /// them, so the levers set are levers that bite.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_net_game_takes_the_match_settings_and_no_lever() {
        let _levers = crate::lever_lock();
        let bytes = archive();
        let settings = settings(&bytes, "bet1scn1", "tbr00std");
        let ticks = 6 * flight_record::CHECKPOINT_TICKS;
        let single = |settings: &MatchSettings| {
            let rules = settings.rules();
            let repairs = crate::world_repair::options(&rules);
            assembly::assemble(&bytes, &[], None, Some(&settings.launch), &rules, repairs)
        };

        set_levers(false);
        let quiet = fingerprint(assemble(&bytes, &settings), ticks);
        let single_quiet = fingerprint(single(&settings), ticks);
        set_levers(true);
        let loud = fingerprint(assemble(&bytes, &settings), ticks);
        let single_loud = fingerprint(single(&settings), ticks);
        set_levers(false);

        assert_eq!(
            quiet, single_quiet,
            "without levers, a net game is the single-player flight of its launch"
        );
        assert_ne!(
            single_quiet[0], single_loud[0],
            "the control: the levers move a single-player flight's settings"
        );
        assert_ne!(
            single_quiet[1..],
            single_loud[1..],
            "the control: the levers move a single-player flight's checkpoints"
        );
        assert_eq!(quiet, loud, "a net game is deaf to every lever");
    }

    /// Where a test's viewer stands at a tick: nowhere, at the map's
    /// origin (within every cloud's range), far beyond every cloud's range,
    /// or swinging between the two every forty ticks.
    #[derive(Debug, Clone, Copy)]
    enum Viewer {
        None,
        Near,
        Far,
        Swinging,
    }

    impl Viewer {
        fn at(self, tick: i32) -> Option<[f32; 3]> {
            const NEAR: [f32; 3] = [0.0, 0.0, 0.0];
            const FAR: [f32; 3] = [1.0e9, 0.0, 1.0e9];
            match self {
                Self::None => None,
                Self::Near => Some(NEAR),
                Self::Far => Some(FAR),
                Self::Swinging => Some(if (tick / 40) % 2 == 0 { NEAR } else { FAR }),
            }
        }
    }

    /// A session flown `ticks` with the trigger held and the viewer where
    /// `viewer` says before every step: the hash at every checkpoint, the
    /// trail clouds placed and the clouds alive at the end.
    fn fly_with_viewer(
        assembled: Option<Assembled>,
        ticks: i32,
        viewer: Viewer,
    ) -> (Vec<u64>, u64, usize) {
        let mut session = assembled.expect("the match assembles").session;
        let firing = ActionState {
            fire: true,
            ..ActionState::default()
        };
        session.sim_input(flight_record::SimInput::TargetNearest);
        let mut hashes = Vec::new();
        let mut shed = 0;
        let (mut fired, mut ai_fired, mut impacts) = (0, 0, 0);
        while session.runtime.tick < ticks {
            // Every weapon in turn, a new one every sixty ticks, so the
            // missiles fly whichever the Mech carries.
            if session.runtime.tick % 60 == 0 {
                let weapon = (session.runtime.tick / 60) as usize % 8;
                session.sim_input(flight_record::SimInput::SelectWeapon(Some(weapon)));
            }
            if let Some(eye) = viewer.at(session.runtime.tick) {
                session.sim_input(flight_record::SimInput::Viewer(eye));
            }
            let report = session.step(&firing).report;
            shed += report.trails_shed;
            fired += report.fired;
            ai_fired += report.ai_fired;
            impacts += report.impacts;
            if session.runtime.tick % flight_record::CHECKPOINT_TICKS == 0 {
                hashes.push(flight_record::state_hash(&session.runtime));
            }
        }
        println!(
            "  viewer {viewer:?}: the player fired {fired}, the AI {ai_fired}, {impacts} impacts, {shed} missile clouds, {} clouds alive",
            session.runtime.effects.clouds().len()
        );
        (hashes, shed, session.runtime.effects.clouds().len())
    }

    /// **A net game's simulation is the same wherever its viewer stands**
    /// (`RULE` 84, ADR 0111): the player's Atlas holds the trigger for ten
    /// seconds on each weapon in turn, so its missiles shed trail clouds
    /// (1,855 within a viewer's range when this was written; a Timber Wolf's
    /// lasers shed none), and the match is flown with no viewer, a viewer
    /// within every cloud's range, one beyond all of them and one swinging
    /// between the two:
    /// every checkpoint is the same. With a viewer near, the clouds are
    /// still placed, from the presentation's own stream; with none, a
    /// server's, none is. **The control**: the same launch under single
    /// player's draws, near and far, parts at a checkpoint, so the viewer
    /// reaches the simulation's stream there and the test is one that
    /// could fail.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_net_games_simulation_is_the_same_wherever_its_viewer_stands() {
        let _levers = crate::lever_lock();
        let bytes = archive();
        let settings = settings(&bytes, "bet1scn1", "atl00std");
        let ticks = 10 * flight_record::CHECKPOINT_TICKS;
        let single = || {
            let rules = FlightRules::of(settings.launch.ruleset);
            assert_eq!(
                rules.cosmetic_draws,
                mercs_sim::cosmetic_draws::CosmeticDraws::Simulation
            );
            let repairs = crate::world_repair::options(&rules);
            assembly::assemble(&bytes, &[], None, Some(&settings.launch), &rules, repairs)
        };
        let (single_near, single_near_shed, _) = fly_with_viewer(single(), ticks, Viewer::Near);
        let (single_far, single_far_shed, _) = fly_with_viewer(single(), ticks, Viewer::Far);
        println!(
            "single player: near {single_near_shed} clouds, far {single_far_shed}; checkpoints part: {}",
            single_near != single_far
        );
        assert!(single_near_shed > 0, "the control: clouds are shed near");
        assert_eq!(single_far_shed, 0, "the control: none far");
        assert_ne!(
            single_near, single_far,
            "the control: the viewer moves a single-player flight's checkpoints"
        );

        assert_eq!(
            settings.rules().cosmetic_draws,
            mercs_sim::cosmetic_draws::CosmeticDraws::Presentation
        );
        let flown: Vec<_> = [Viewer::None, Viewer::Near, Viewer::Far, Viewer::Swinging]
            .into_iter()
            .map(|viewer| {
                (
                    viewer,
                    fly_with_viewer(assemble(&bytes, &settings), ticks, viewer),
                )
            })
            .collect();
        for (viewer, (hashes, shed, alive)) in &flown {
            println!(
                "net game, viewer {viewer:?}: {shed} clouds placed, {alive} alive at the end, {} checkpoints",
                hashes.len()
            );
        }
        let (_, (none, none_shed, none_alive)) = &flown[0];
        assert_eq!(none.len(), 10);
        assert_eq!(
            (*none_shed, *none_alive),
            (0, 0),
            "a pool with no viewer, a server's, places no cloud"
        );
        let (_, (_, near_shed, _)) = &flown[1];
        assert!(*near_shed > 0, "a client's viewer still sees its clouds");
        for (viewer, (hashes, _, _)) in &flown[1..] {
            assert_eq!(
                hashes, none,
                "viewer {viewer:?}: a net game's simulation is the same wherever its viewer stands"
            );
        }
    }

    /// A match on bet1scn1 under `ruleset`, its Mech an empty configuration
    /// (the ruleset is all [`MatchSettings::ruleset`] reads).
    fn bare(ruleset: Ruleset) -> MatchSettings {
        let config = mercs_formats::mek::MekConfig {
            tonnage: 75,
            movement: 5,
            jump: 0,
            base_cooling: 10,
            weapon_count: 0,
            ammunition_count: 0,
            pieces: Vec::new(),
            weapons: Vec::new(),
            ammunition: Vec::new(),
            display_name: "Timber Wolf".to_owned(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        };
        let mech = mercs_campaign::career::Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(1),
            chassis_key: "tbr".to_owned(),
            designation: "tbr00std".to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: Some(0),
            pending_change: false,
            lab_committed: false,
            config,
        };
        MatchSettings::new(Launch {
            generated: None,
            crest: None,
            scene: "bet1scn1".to_owned(),
            player: mercs_campaign::career::LanceSlot {
                mech,
                person: Some(0),
                person_name: "Pilot".to_owned(),
                attributes: [1, 500, 300, 400, 1, 0, 0, 0],
                livery: None,
            },
            lance: Vec::new(),
            aerotech: None,
            star_index: 0,
            ruleset,
        })
    }

    /// **A net game flies the ruleset's own group keys under Enhanced**
    /// (item 32, protocol 30): each group's mode (`RULE` 135) and every
    /// held group key (137), as single player does, so `\` changes the
    /// selected weapon's group in a versus game and in co-op. Classic's
    /// one cursor and its toggle (133, 134) still fly the sweep and the walk,
    /// whose one toggle is the whole Mech's.
    #[test]
    fn an_enhanced_net_game_flies_a_mode_a_group_and_classic_its_one_toggle() {
        use mercs_campaign::ruleset::GroupKeys;
        let enhanced = bare(Ruleset::ENHANCED);
        // RULE 142's shared groups fly too (item 29, on protocol 30).
        assert_eq!(enhanced.launch.ruleset.rules.group_keys, GroupKeys::Shared);
        assert_eq!(enhanced.ruleset().rules.group_keys, GroupKeys::Shared);
        assert!(enhanced.rules().group_keys.shared());
        assert!(enhanced.rules().group_keys.per_group());
        assert!(enhanced.rules().group_keys.together());
        let coop = bare(Ruleset::ENHANCED).with_coop_people(vec![0]);
        assert!(coop.rules().group_keys.together(), "co-op too");
        let mut groups = Ruleset::ENHANCED;
        groups.rules.group_keys = GroupKeys::Groups;
        assert_eq!(bare(groups).ruleset().rules.group_keys, GroupKeys::Groups);
        let classic = bare(Ruleset::CLASSIC);
        assert_eq!(classic.launch.ruleset.rules.group_keys, GroupKeys::Toggle);
        assert_eq!(classic.ruleset().rules.group_keys, GroupKeys::Walk);
        assert!(!classic.rules().group_keys.per_group());
        let mut cursor = Ruleset::CLASSIC;
        cursor.rules.group_keys = GroupKeys::Cursor;
        assert_eq!(bare(cursor).ruleset().rules.group_keys, GroupKeys::Sweep);
    }

    /// The match's settings survive their codec.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_match_settings_round_trip() {
        let bytes = archive();
        let settings = settings(&bytes, "bet1scn1", "tbr00std");
        assert_eq!(
            MatchSettings::decode(&settings.encode()),
            Ok(settings.clone())
        );
        let regenerating = settings.clone().with_options(MatchOptions {
            regeneration: true,
            ..MatchOptions::default()
        });
        assert_eq!(
            MatchSettings::decode(&regenerating.encode()),
            Ok(regenerating)
        );
        // A launch's bytes alone, as settings were encoded before the
        // options, are single player's.
        let launch_only = mercs_campaign::save::encode_launch(&settings.launch);
        assert_eq!(MatchSettings::decode(&launch_only), Ok(settings.clone()));
        // A co-op mission's lance places (ADR 0222); settings without any
        // are byte for byte what they were.
        let coop = settings.clone().with_coop_people(vec![0, 2]);
        assert_eq!(MatchSettings::decode(&coop.encode()), Ok(coop.clone()));
        assert!(settings.encode().ends_with(OPTIONS_TAG));
        // A count past the places: refused, not read into the options.
        let mut cut = coop.encode();
        cut.truncate(cut.len() - COOP_TAG.len() - 1);
        cut.push(9);
        cut.extend_from_slice(COOP_TAG);
        assert!(MatchSettings::decode(&cut).is_err());
    }

    /// **A net game seats several pilots** (phase 2's commit 6): the scene's
    /// first two Mech spawns flown by two pilots, each on his own actor and
    /// marked the player there, each with his own controller, and each
    /// stepped from his own actions: pilot 1 walks under his throttle while
    /// pilot 0 stands. One pilot assembles as the match always has.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_net_game_seats_two_pilots_and_steps_each() {
        let _levers = crate::lever_lock();
        let bytes = archive();
        let settings = settings(&bytes, "bet1scn1", "tbr00std");
        let ticks = 6 * flight_record::CHECKPOINT_TICKS;
        assert_eq!(
            fingerprint(assemble_pilots(&bytes, &settings, 1), ticks),
            fingerprint(assemble(&bytes, &settings), ticks),
            "one pilot is the match as it was"
        );

        let mut built = assemble_pilots(&bytes, &settings, 2).expect("two Mech spawns");
        let session = &mut built.session;
        assert_eq!(session.runtime.pilots.len(), 2);
        assert_eq!(session.pilot_controllers.len(), 1);
        let actors: Vec<usize> = session
            .runtime
            .pilots
            .iter()
            .map(|pilot| pilot.actor_index.expect("every pilot placed"))
            .collect();
        assert_ne!(actors[0], actors[1]);
        for (p, &index) in actors.iter().enumerate() {
            assert_eq!(session.runtime.pilot_of_actor(index), Some(p));
            let handle = session.runtime.actor_handles[index].expect("a world actor");
            let actor = session
                .runtime
                .world
                .actors
                .get(i32::from(handle.slot()))
                .expect("its object");
            assert!(actor.is_player, "pilot {p}'s actor is marked the player");
        }
        let at = |session: &crate::Session, p: usize| {
            let position = session.runtime.pilots[p].mech.position;
            (position.x, position.z)
        };
        let start = [at(session, 0), at(session, 1)];
        let walk = ActionState {
            throttle: 1.0,
            ..ActionState::default()
        };
        for _ in 0..12 * flight_record::CHECKPOINT_TICKS {
            session.step_pilots(&[ActionState::default(), walk]);
        }
        let moved = |p: usize| {
            let (x, z) = at(session, p);
            (x - start[p].0).hypot(z - start[p].1)
        };
        println!(
            "pilot 0 moved {:.0}, pilot 1 moved {:.0}",
            moved(0),
            moved(1)
        );
        assert!(moved(1) > 500.0, "pilot 1 walked: {}", moved(1));
        assert!(moved(0) < 100.0, "pilot 0 stood: {}", moved(0));
    }

    /// The MercNet map `id` from the `Missions` directory beside the archive.
    fn map(id: &str) -> MercNetMap {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let found = mercs_assets::mwm::maps_beside_archive(std::path::Path::new(&path))
            .into_iter()
            .find(|map| {
                map.file_stem()
                    .is_some_and(|stem| stem.eq_ignore_ascii_case(id))
            })
            .expect("the map beside the archive");
        MercNetMap::read(&found).expect("the map reads")
    }

    /// **Eight pilots seated on Sandbox** (FRE2, a free-for-all map whose
    /// scene holds no spawn): one star file per pilot, pilot `p` in group
    /// `p`, flying his own Mech and standing at start `p` facing its
    /// heading; the players are the whole cast. Each is stepped from his own
    /// actions: the even pilots walk, the odd stand.
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn eight_pilots_stand_at_sandboxs_starts_and_step() {
        let _levers = crate::lever_lock();
        let bytes = archive();
        let map = map("FRE2");
        let starts = map.starts();
        assert_eq!(starts.len(), 8, "a free-for-all map has eight starts");

        // Eight different chassis the archive's own spawns fly.
        let seats = seats(&bytes, 8);
        assert_eq!(seats.len(), 8);

        let settings = settings(&bytes, &map.scene(), "tbr00std");
        let mut built = assemble_map(&bytes, &settings, &map, &seats).expect("Sandbox seats eight");
        assert_eq!(
            built.report.pilot_chassis,
            seats
                .iter()
                .map(|seat| seat.chassis.clone())
                .collect::<Vec<_>>(),
            "each pilot flies his star file's Mech"
        );
        let session = &mut built.session;
        assert_eq!(session.runtime.pilots.len(), 8);
        assert_eq!(session.pilot_controllers.len(), 7);
        assert!(
            session.runtime.ai.is_empty(),
            "the players are the whole cast"
        );
        for (p, start) in starts.iter().enumerate() {
            let pilot = &session.runtime.pilots[p];
            assert_eq!(usize::from(pilot.group), p, "pilot {p}'s group");
            let index = pilot.actor_index.expect("every pilot placed");
            assert_eq!(session.runtime.pilot_of_actor(index), Some(p));
            let handle = session.runtime.actor_handles[index].expect("a world actor");
            let actor = session
                .runtime
                .world
                .actors
                .get(i32::from(handle.slot()))
                .expect("its object");
            assert!(actor.is_player, "pilot {p}'s actor is marked the player");
            let [x, _, z] = mercs_assets::instantiate::marker_position(&start.marker);
            let heading = mercs_assets::instantiate::marker_heading_degrees(&start.marker);
            let at = pilot.mech.position;
            println!(
                "pilot {p} {} at ({:.0}, {:.0}, {:.0}) heading {:.0}; start {} ({x:.0}, {z:.0}) heading {heading:.0}",
                seats[p].configuration,
                at.x,
                at.y,
                at.z,
                pilot.mech.heading_degrees,
                start.resource
            );
            assert!(
                (at.x - x).abs() < 1.0 && (at.z - z).abs() < 1.0,
                "pilot {p} stands at {}",
                start.resource
            );
            assert!(
                (pilot.mech.heading_degrees - heading).abs() < 0.01,
                "pilot {p} faces {}'s heading",
                start.resource
            );
        }
        // Friend and foe are MercNet's (D1): each pilot sees himself
        // friendly and every other pilot hostile.
        let slots: Vec<u8> = (0..8)
            .map(|q| {
                let index = session.runtime.pilots[q].actor_index.expect("placed");
                session.runtime.actor_handles[index]
                    .expect("a world actor")
                    .slot()
            })
            .collect();
        for p in 0..8 {
            for (q, slot) in slots.iter().enumerate() {
                let expected = if p == q {
                    mercs_sim::ai::ActorAllegiance::PlayerAligned
                } else {
                    mercs_sim::ai::ActorAllegiance::Opposing
                };
                assert_eq!(
                    session.runtime.relation_to(p, *slot),
                    Some(expected),
                    "pilot {p} sees pilot {q}"
                );
            }
        }

        let start: Vec<(f32, f32)> = session
            .runtime
            .pilots
            .iter()
            .map(|pilot| (pilot.mech.position.x, pilot.mech.position.z))
            .collect();
        let actions: Vec<ActionState> = (0..8)
            .map(|p| ActionState {
                throttle: if p % 2 == 0 { 1.0 } else { 0.0 },
                ..ActionState::default()
            })
            .collect();
        for _ in 0..12 * flight_record::CHECKPOINT_TICKS {
            session.step_pilots(&actions);
        }
        for (p, pilot) in session.runtime.pilots.iter().enumerate() {
            let moved =
                (pilot.mech.position.x - start[p].0).hypot(pilot.mech.position.z - start[p].1);
            println!("pilot {p} moved {moved:.0}");
            if p % 2 == 0 {
                assert!(moved > 500.0, "pilot {p} walked: {moved}");
            } else {
                assert!(moved < 100.0, "pilot {p} stood: {moved}");
            }
        }
    }

    /// `count` seats on `map` flying different chassis the archive's own
    /// spawns fly, the Timber Wolf first, pilot `p` in group `p`.
    fn seats(bytes: &[u8], count: u8) -> Vec<Seat> {
        let mut mechs = mercs_assets::mission_runtime::spawnable_mechs(bytes);
        mechs.sort_by_key(|mech| !mech.configuration.eq_ignore_ascii_case("tbr00std"));
        let mut chosen: Vec<&mercs_assets::mission_runtime::SpawnableMech> = Vec::new();
        for mech in &mechs {
            if chosen.len() < usize::from(count) && chosen.iter().all(|c| c.chassis != mech.chassis)
            {
                chosen.push(mech);
            }
        }
        chosen
            .iter()
            .zip(0_u8..)
            .map(|(mech, group)| Seat {
                group,
                chassis: mech.chassis.clone(),
                configuration: mech.configuration.clone(),
                label: format!("Pilot {group}"),
            })
            .collect()
    }

    /// The eleven standard flights, in name order.
    fn standard_flights() -> Vec<flight_record::Flight> {
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/perf/standard-run");
        let mut paths: Vec<_> = std::fs::read_dir(&folder)
            .expect("the standard runs")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.to_string_lossy().ends_with(".flight.json"))
            .collect();
        paths.sort();
        paths
            .iter()
            .map(|path| flight_record::Flight::load(path).expect("a recording"))
            .collect()
    }

    /// **Pilots from recorded inputs** (the plan's first test, census commit
    /// 9): `seats` on Sandbox, pilot `p` flying the recorded actions and
    /// inputs of standard flight `p` (its own pilot-0 stream), for
    /// `seconds`; the state hash at every checkpoint.
    fn fly_recorded(
        bytes: &[u8],
        map: &MercNetMap,
        seats: &[Seat],
        flights: &[flight_record::Flight],
        seconds: i32,
    ) -> Vec<u64> {
        let settings = settings(bytes, &map.scene(), "tbr00std");
        let mut built = assemble_map(bytes, &settings, map, seats).expect("the map seats them");
        let session = &mut built.session;
        let mut playbacks: Vec<flight_record::Playback> = flights
            .iter()
            .take(seats.len())
            .cloned()
            .map(flight_record::Playback::new)
            .collect();
        let mut hashes = Vec::new();
        for _ in 0..seconds * flight_record::CHECKPOINT_TICKS {
            let tick = session.runtime.tick;
            let mut actions = Vec::with_capacity(playbacks.len());
            for (p, playback) in playbacks.iter_mut().enumerate() {
                for recorded in playback.inputs_at(tick) {
                    if recorded.pilot == 0 {
                        session.apply_input_for(p, recorded.input);
                    }
                }
                actions.push(playback.actions_at(tick));
            }
            session.step_pilots(&actions);
            if session.runtime.tick % flight_record::CHECKPOINT_TICKS == 0 {
                hashes.push(flight_record::state_hash(&session.runtime));
            }
        }
        hashes
    }

    /// **Two and eight pilots from recorded inputs, twice to the same
    /// hash** (the plan's first test, census commit 9): on Sandbox each
    /// pilot flies a standard flight's recorded actions and inputs, his own
    /// stream; the run, stepped twice, hashes the same at every checkpoint.
    /// Pilot 0 alone is the single-player flight: the eleven standard
    /// flights replay through the same `step_pilots` with one pilot
    /// (`replay::tests::every_standard_flight_replays_with_nothing_drawn`).
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn pilots_from_recorded_inputs_hash_the_same_twice() {
        let _levers = crate::lever_lock();
        let bytes = archive();
        let map = map("FRE2");
        let flights = standard_flights();
        assert_eq!(flights.len(), 11);
        for count in [2_u8, 8] {
            let seats = seats(&bytes, count);
            let first = fly_recorded(&bytes, &map, &seats, &flights, 20);
            let second = fly_recorded(&bytes, &map, &seats, &flights, 20);
            println!(
                "{count} pilots: {} checkpoints, last {:#x}",
                first.len(),
                first.last().copied().unwrap_or_default()
            );
            assert_eq!(first.len(), 20);
            assert_eq!(first, second, "{count} pilots twice");
        }
    }

    /// **The split-input test** (the plan's last, census commit 11): two
    /// pilots of two groups on The Iron Skull (FRE8, an arena), each from
    /// his own stream of actions as two keyboards would give them on one
    /// machine. Pilot 1 is set down 200 m before pilot 0, facing him, and
    /// both fire every weapon as it comes ready; it passes when each takes damage from the
    /// other's fire and the one who dies is the survivor's kill.
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn two_pilots_fight_and_the_kill_is_the_survivors() {
        let _levers = crate::lever_lock();
        let bytes = archive();
        let map = map("FRE8");
        let seats = seats(&bytes, 2);
        let settings = settings(&bytes, &map.scene(), "tbr00std");
        let mut built = assemble_map(&bytes, &settings, &map, &seats).expect("the arena seats two");
        let session = &mut built.session;
        // Face to face, 200 m apart, where pilot 0 stands.
        let (from, heading) = {
            let mech = &session.runtime.pilots[0].mech;
            (mech.position, mech.heading_degrees)
        };
        let ahead = session.runtime.pilots[0].mech.aim_direction();
        let reach = 20_000.0 / ahead.x.hypot(ahead.z).max(f32::EPSILON);
        let other = &mut session.runtime.pilots[1].mech;
        other.position.x = from.x + ahead.x * reach;
        other.position.z = from.z + ahead.z * reach;
        other.position.y = from.y;
        other.heading_degrees = (heading + 180.0).rem_euclid(360.0);
        other.previous_heading_degrees = other.heading_degrees;
        let armour = |session: &crate::Session, p: usize| -> f32 {
            session.runtime.pilots[p]
                .mech
                .sections
                .iter()
                .map(|s| s.front_armor + s.rear_armor + s.internal)
                .sum()
        };
        let before = [armour(session, 0), armour(session, 1)];
        // The alpha strike is an edge: each keyboard presses it every other
        // tick, which fires every weapon as it comes ready.
        let mut seconds = 0;
        while seconds < 180
            && !session
                .runtime
                .pilots
                .iter()
                .any(|pilot| pilot.mech.destroyed)
        {
            for tick in 0..flight_record::CHECKPOINT_TICKS {
                let keyboard = ActionState {
                    fire_all: tick % 2 == 0,
                    ..ActionState::default()
                };
                session.step_pilots(&[keyboard, keyboard]);
            }
            seconds += 1;
        }
        let after = [armour(session, 0), armour(session, 1)];
        println!(
            "after {seconds} s: armour {before:?} -> {after:?}, destroyed {:?}, kills ({}, {})",
            [
                session.runtime.pilots[0].mech.destroyed,
                session.runtime.pilots[1].mech.destroyed
            ],
            session.runtime.confirmed_kills_of(0),
            session.runtime.confirmed_kills_of(1)
        );
        for p in 0..2 {
            let shooter = session.runtime.shot_source(1 - p);
            assert!(after[p] < before[p], "pilot {p} took damage");
            assert!(
                session.runtime.pilots[p].mech.last_damaged_by == Some(shooter)
                    || session.runtime.pilots[p].mech.destroyed,
                "pilot {p}'s damage was the other's"
            );
        }
        let dead: Vec<usize> = (0..2)
            .filter(|p| session.runtime.pilots[*p].mech.destroyed)
            .collect();
        assert_eq!(dead.len(), 1, "one of them died: {dead:?}");
        let (victim, survivor) = (dead[0], 1 - dead[0]);
        let handle = session.runtime.actor_handles
            [session.runtime.pilots[victim].actor_index.expect("placed")]
        .expect("a world actor");
        assert_eq!(
            session.runtime.killer_of(handle),
            Some(Some(session.runtime.shot_source(survivor)))
        );
        assert_eq!(session.runtime.confirmed_kills_of(survivor), 1);
        assert_eq!(session.runtime.confirmed_kills_of(victim), 0);
    }

    /// **A net game over a campaign scene** (ADR 0113 section 6): on
    /// bet1scn1 and lut1scn1, seated with as many pilots as each seats, the
    /// world is a network game's and every pilot sees every actor from his
    /// group's authored side: his own group friendly, a player-side pilot
    /// each actor's authored allegiance (what single player reads), and a
    /// pilot seated in an opposing group the sides the other way round.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_net_game_over_a_campaign_scene_sees_each_pilots_side() {
        use mercs_sim::ai::ActorAllegiance::{Neutral, Opposing, PlayerAligned};
        let _levers = crate::lever_lock();
        let bytes = archive();
        let one = assemble(&bytes, &settings(&bytes, "bet1scn1", "tbr00std")).expect("bet1scn1");
        assert!(
            one.session.runtime.world.multiplayer,
            "one pilot is a net game too"
        );
        assert!(one.session.runtime.world.relations.is_some());
        drop(one);
        let mut flipped = 0;
        for scene in ["bet1scn1", "lut1scn1"] {
            let settings = settings(&bytes, scene, "tbr00std");
            let built = (2..=8)
                .rev()
                .find_map(|n| assemble_pilots(&bytes, &settings, n))
                .expect("two pilots at least");
            let runtime = &built.session.runtime;
            assert!(runtime.world.multiplayer, "{scene}: a network game's world");
            let sides = runtime.world.authored_sides();
            for (p, pilot) in runtime.pilots.iter().enumerate() {
                let own = sides[usize::from(pilot.group)];
                println!(
                    "{scene}: pilot {p} of {} in group {} ({own:?})",
                    runtime.pilots.len(),
                    pilot.group
                );
                if own == Some(Opposing) {
                    flipped += 1;
                }
                for slot in 0..runtime.world.actors.len() {
                    let actor = runtime.world.actors.get(slot as i32).expect("an actor");
                    let seen = runtime.relation_to(p, slot as u8);
                    let expected = if actor.group == u32::from(pilot.group) {
                        Some(PlayerAligned)
                    } else {
                        match (own.unwrap_or(PlayerAligned), actor.allegiance) {
                            (_, None) => None,
                            (_, Some(Neutral)) => Some(Neutral),
                            (own, Some(side)) if side == own => Some(PlayerAligned),
                            _ => Some(Opposing),
                        }
                    };
                    assert_eq!(seen, expected, "{scene}: pilot {p} sees slot {slot}");
                    if own == Some(PlayerAligned) {
                        assert_eq!(
                            seen, actor.allegiance,
                            "{scene}: a player-side pilot sees as single player"
                        );
                    }
                }
            }
        }
        println!("{flipped} pilots seated on the opposing side");
    }

    /// **A pilot's death on Sandbox** (phase 2's D5, ADR 0113 section 7):
    /// eight pilots seated, each of the eight in turn destroyed. The match
    /// runs on and every pilot is down only by his own death: without
    /// regeneration each watches; with it (the host's option through the
    /// match's settings), each asked at his hold stands again at his start,
    /// whole. The mission is never over.
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn on_sandbox_a_dead_pilot_watches_or_regenerates_and_the_match_runs_on() {
        use mercs_sim::damage::BodyLocation;
        use mercs_sim::mission_end::NETWORK_ENDING_TICKS;
        let _levers = crate::lever_lock();
        let bytes = archive();
        let map = map("FRE2");
        let seats = seats(&bytes, 8);
        for regeneration in [false, true] {
            let settings = settings(&bytes, &map.scene(), "tbr00std").with_options(MatchOptions {
                regeneration,
                ..MatchOptions::default()
            });
            let mut built = assemble_map(&bytes, &settings, &map, &seats).expect("Sandbox");
            let session = &mut built.session;
            assert_eq!(session.runtime.match_options.regeneration, regeneration);
            let idle = vec![ActionState::default(); 8];
            for _ in 0..181 {
                session.step_pilots(&idle);
            }
            session.runtime.open_damage_gate();
            let starts: Vec<_> = session
                .runtime
                .pilots
                .iter()
                .map(|pilot| pilot.mech.position)
                .collect();
            for (p, start) in starts.iter().enumerate() {
                assert!(
                    session
                        .runtime
                        .strike_player(p, BodyLocation::CenterTorso, 1.0e6),
                    "pilot {p} struck"
                );
                for _ in 0..NETWORK_ENDING_TICKS + 2 {
                    session.step_pilots(&idle);
                }
                let end = session.runtime.pilot_end(p).expect("a pilot");
                assert!(end.watching(), "pilot {p} watches");
                assert_eq!(end.regeneration_offered(), regeneration);
                for q in 0..8 {
                    let down = session.runtime.pilot_end(q).and_then(|end| end.down());
                    assert_eq!(
                        down.is_some(),
                        q == p || (!regeneration && q < p),
                        "pilot {q} after pilot {p}'s death"
                    );
                }
                assert!(!session.runtime.mission_over(), "the match runs on");
                session.runtime.request_regeneration(p);
                session.step_pilots(&idle);
                let pilot = &session.runtime.pilots[p];
                assert_eq!(!pilot.mech.destroyed, regeneration, "pilot {p}");
                if regeneration {
                    let at = pilot.mech.position;
                    assert!(
                        (at.x - start.x).hypot(at.z - start.z) < 1.0,
                        "pilot {p} at his start: {at:?} against {start:?}"
                    );
                }
            }
            println!(
                "regeneration {regeneration}: eight deaths, the match runs on at tick {}",
                session.runtime.tick
            );
        }
    }

    /// **The radar shows the other pilots** (phase 2's D6, the team radar
    /// `0x1004FF5A`): on Sandbox, once every Mech has started up, pilot 0's
    /// radar holds each of the seven others, each an enemy (every group
    /// hostile to every other), and no AI actor (the map has none); a pilot
    /// gone silent (`0x4000`, the multiplayer slot bit) and a dead one drop
    /// off it.
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn on_sandbox_pilot_zeros_radar_shows_the_other_pilots() {
        use mercs_sim::damage::BodyLocation;
        use mercs_sim::sensors::ContactFlags;
        let _levers = crate::lever_lock();
        let bytes = archive();
        let map = map("FRE2");
        let seats = seats(&bytes, 8);
        let settings = settings(&bytes, &map.scene(), "tbr00std");
        let mut built = assemble_map(&bytes, &settings, &map, &seats).expect("Sandbox");
        let session = &mut built.session;
        let idle = vec![ActionState::default(); 8];
        for _ in 0..10 * 181 {
            session.step_pilots(&idle);
        }
        let handle_of = |runtime: &mercs_sim::mission_runtime::MissionRuntime, p: usize| {
            runtime.actor_handles[runtime.pilots[p].actor_index.expect("placed")]
                .expect("a world actor")
        };
        let seen = |runtime: &mercs_sim::mission_runtime::MissionRuntime| {
            mercs_app::hud::contacts(runtime, None, false)
                .into_iter()
                .flatten()
                .map(|contact| (contact.id, format!("{:?}", contact.relation)))
                .collect::<Vec<_>>()
        };
        let runtime = &session.runtime;
        assert!(runtime.ai.is_empty(), "a MercNet map spawns no AI actor");
        let others: Vec<_> = (1..8)
            .map(|p| (handle_of(runtime, p).0, "Enemy".to_owned()))
            .collect();
        assert_eq!(seen(runtime), others, "pilot 0 sees the seven others");

        let silent = handle_of(&session.runtime, 3);
        let flags = session.runtime.world.flags(silent).expect("flags");
        session
            .runtime
            .world
            .set_flags(silent, flags | ContactFlags(0x4000));
        session.runtime.open_damage_gate();
        assert!(
            session
                .runtime
                .strike_player(5, BodyLocation::CenterTorso, 1.0e6)
        );
        let dead = handle_of(&session.runtime, 5);
        let left: Vec<_> = others
            .iter()
            .filter(|(id, _)| *id != silent.0 && *id != dead.0)
            .cloned()
            .collect();
        assert_eq!(
            seen(&session.runtime),
            left,
            "the silent and the dead drop off"
        );
        // The match's radar option (`+9`): off, the whole radar is gone in a
        // net game; single player's always runs.
        assert!(mercs_app::hud::radar_runs(&session.runtime));
        session.runtime.match_options.radar = false;
        assert!(!mercs_app::hud::radar_runs(&session.runtime), "no radar");
        session.runtime.world.multiplayer = false;
        assert!(
            mercs_app::hud::radar_runs(&session.runtime),
            "single player"
        );
    }

    /// **Two of four seats filled by bots** (D11, ADR 0113 section 10): on
    /// Sandbox (FRE2), seats 1 and 3 are bots, seats 0 and 2 pilots 0 and 1.
    /// Each bot is the AI actor its seat's spawn became: its seat's group
    /// and Mech, standing at its seat's start, engaging at will, listed in
    /// seat order; pilot 0's radar shows both bots and pilot 1, each an
    /// enemy. The match is flown 60 s with the pilots firing every weapon as
    /// it comes ready, twice, and hashes the same at every checkpoint; the
    /// bots fire.
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn two_bots_and_two_pilots_fly_the_same_match_twice() {
        let _levers = crate::lever_lock();
        let bytes = archive();
        let map = map("FRE2");
        let starts = map.starts();
        let seats = seats(&bytes, 4);
        let settings = settings(&bytes, &map.scene(), "tbr00std");
        let bots = [1_usize, 3];
        let fly = || {
            let mut built =
                assemble_match(&bytes, &settings, &map, &seats, &bots).expect("Sandbox seats four");
            assert_eq!(
                built.report.pilot_chassis,
                vec![seats[0].chassis.clone(), seats[2].chassis.clone()],
                "the pilots fly seats 0 and 2"
            );
            let session = &mut built.session;
            let runtime = &session.runtime;
            let groups: Vec<u8> = runtime.pilots.iter().map(|pilot| pilot.group).collect();
            assert_eq!(groups, vec![0, 2], "two pilots, of seats 0 and 2");
            assert_eq!(runtime.bots.len(), 2, "two bots");
            for (b, &seat) in bots.iter().enumerate() {
                let actor = &runtime.ai[runtime.bots[b].ai];
                assert_eq!(
                    usize::from(actor.group),
                    seat,
                    "bot {b}'s group is seat {seat}'s"
                );
                assert!(actor.engage_at_will, "bot {b} engages at will");
                let start = starts
                    .iter()
                    .find(|start| usize::from(start.group) == seat)
                    .expect("the seat's start");
                let [x, _, z] = mercs_assets::instantiate::marker_position(&start.marker);
                let at = actor.mech.position;
                println!(
                    "bot {b} (seat {seat}, {}) at ({:.0}, {:.0}); start ({x:.0}, {z:.0})",
                    seats[seat].configuration, at.x, at.z
                );
                assert!(
                    (at.x - x).abs() < 1.0 && (at.z - z).abs() < 1.0,
                    "bot {b} stands at its seat's start"
                );
                assert_eq!(runtime.bots[b].confirmed_kills, 0);
            }
            // Each pilot set down 150 m from a bot, inside its ranges.
            for (p, b) in [(0, 0), (1, 1)] {
                let at = session.runtime.ai[session.runtime.bots[b].ai].mech.position;
                let mech = &mut session.runtime.pilots[p].mech;
                mech.position.x = at.x
                    + if at.x == 0.0 {
                        0.0
                    } else {
                        15_000.0 * -at.x.signum()
                    };
                mech.position.z = at.z
                    + if at.z == 0.0 {
                        0.0
                    } else {
                        15_000.0 * -at.z.signum()
                    };
            }
            let mut hashes = Vec::new();
            let mut ai_fired = 0;
            let mut seen = Vec::new();
            for _ in 0..60 * flight_record::CHECKPOINT_TICKS {
                let keyboard = ActionState::default();
                let stepped = session.step_pilots(&[keyboard, keyboard]);
                ai_fired += stepped.report.ai_fired;
                if session.runtime.tick == 10 * flight_record::CHECKPOINT_TICKS {
                    seen = mercs_app::hud::contacts(&session.runtime, None, false)
                        .into_iter()
                        .flatten()
                        .map(|contact| (contact.id, format!("{:?}", contact.relation)))
                        .collect::<Vec<_>>();
                }
                if session.runtime.tick % flight_record::CHECKPOINT_TICKS == 0 {
                    hashes.push(flight_record::state_hash(&session.runtime));
                }
            }
            let runtime = &session.runtime;
            let handle = |index: usize| runtime.actor_handles[index].expect("a world actor").0;
            let expected: Vec<(u16, String)> = runtime
                .bots
                .iter()
                .map(|bot| runtime.ai[bot.ai].actor_index)
                .chain(runtime.pilots[1].actor_index)
                .map(|index| (handle(index), "Enemy".to_owned()))
                .collect();
            println!(
                "60 s: the bots fired {ai_fired}; kills: pilots ({}, {}), bots ({}, {}); destroyed: pilots {:?}, bots {:?}; radar at 10 s {seen:?}",
                runtime.confirmed_kills_of(0),
                runtime.confirmed_kills_of(1),
                runtime.bots[0].confirmed_kills,
                runtime.bots[1].confirmed_kills,
                runtime
                    .pilots
                    .iter()
                    .map(|pilot| pilot.mech.destroyed)
                    .collect::<Vec<_>>(),
                runtime
                    .bots
                    .iter()
                    .map(|bot| runtime.ai[bot.ai].mech.destroyed)
                    .collect::<Vec<_>>(),
            );
            // Each pilot or bot a bot destroyed is that bot's kill, and no
            // other's (D9's rule; D11: a bot scores as a pilot, every death
            // its shots dealt to what its group sees as hostile, and each
            // seat is its own group here). Counted per bot and over the bots
            // as victims too (widened 2026-12-09 by lane wr9-archfix): under
            // the AI's backoff (`RULE` 124 and 130's walk cycle) bot 1
            // destroys pilot 1 and bot 0 in the minute, so the old sum over
            // the pilots alone read 2 against the bots' 3. With 124, 130 or 111 put back
            // alone no bot destroys a bot in the minute; a bot's kill of a bot
            // was always scored, and never met before.
            let victims: Vec<usize> = runtime
                .pilots
                .iter()
                .map(|pilot| pilot.actor_index.expect("placed"))
                .chain(
                    runtime
                        .bots
                        .iter()
                        .map(|bot| runtime.ai[bot.ai].actor_index),
                )
                .collect();
            for (b, bot) in runtime.bots.iter().enumerate() {
                let own = runtime.ai[bot.ai].actor_index;
                let source = runtime.ai_shot_source(bot.ai);
                let destroyed = victims
                    .iter()
                    .filter(|&&index| index != own)
                    .filter(|&&index| {
                        let victim = runtime.actor_handles[index].expect("a world actor");
                        runtime.killer_of(victim) == Some(Some(source))
                    })
                    .count();
                assert_eq!(
                    bot.confirmed_kills as usize, destroyed,
                    "bot {b}'s kills are its own"
                );
            }
            (hashes, ai_fired, seen, expected)
        };
        let (first, ai_fired, seen, expected) = fly();
        assert_eq!(seen, expected, "pilot 0's radar: both bots, then pilot 1");
        assert!(ai_fired > 0, "the bots fight");
        let (second, ..) = fly();
        assert_eq!(first.len(), 60);
        assert_eq!(first, second, "two bots and two pilots, twice");
    }

    /// **A net game's bot turns on the pilot who hits it** (`RULE` 136, ADR
    /// 0268; lane botdiag's instrument of 2026-12-09 turned into assertions).
    ///
    /// FRE2, four seats, pilots in seats 0 and 3 (pilots 0 and 1), bots in
    /// seats 1 and 2 ("B" and "C" below), every group its own side. Layouts
    /// along one line, 10 s of pre-roll with nobody firing, then a scripted
    /// pilot (put 150 m behind B, turned at it every tick, trigger held, a
    /// weapon each second) fires on B for 6 s and stops; the match runs 25 s
    /// more. Cases: 1 B walks at C, C is nearest the idle pilot; 2 B fights
    /// the other pilot, who fires on it from 5 s; 3 B and C are each other's
    /// nearest; 4 nobody else near. Each is flown with either pilot as the
    /// shooter (the object table's order is what the original's reactive
    /// acquisition reads), save case 4 with pilot 1, whose scripted fire never
    /// lands. Case 2 with pilot 0 as the shooter is two pilots striking B:
    /// the other pilot lands first (1273) and the shooter from 2390.
    ///
    /// Under the rule (the column, which a net game takes): B is on the
    /// shooter within two ticks of his first hit and stays on him while his
    /// last landed hit is within the hold; with two pilots it keeps the first
    /// to land while his hold lasts, then takes the one whose hit landed
    /// last; past every hold it chooses as before the rule, the
    /// nearest live Mech (it is sent at it unless that is the pilot). Under
    /// `MERCS_BOT_REACT=off`'s value (cases 1 and 3) B never turns on the
    /// shooter, as before the rule.
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn a_net_game_s_bot_turns_on_the_pilot_who_hits_it() {
        use mercs_sim::ai::{AiState, TargetHandle};
        use mercs_sim::bot_react::{BotReact, HOLD_TICKS};
        let _levers = crate::lever_lock();
        let bytes = archive();
        let map = map("FRE2");
        let seats_ = seats(&bytes, 4);
        let settings = settings(&bytes, &map.scene(), "tbr00std");
        let bot_seats = [1_usize, 2];
        let second = flight_record::CHECKPOINT_TICKS;
        let (pre, burst, tail) = (10 * second, 6 * second, 25 * second);
        let mut runs = Vec::new();
        for case in 1..=4_u8 {
            for shooter in 0..2_usize {
                if case == 4 && shooter == 1 {
                    continue;
                }
                runs.push((case, shooter, BotReact::Pilot));
                if case == 1 || case == 3 {
                    runs.push((case, shooter, BotReact::Kept));
                }
            }
        }
        let (mut turns, mut holds, mut releases, mut seconds_on) = (0, 0, 0, 0);
        for (case, shooter, rule) in runs {
            let other = 1 - shooter;
            let name = format!("case {case} shooter P{shooter} {rule:?}");
            let mut built = assemble_match(&bytes, &settings, &map, &seats_, &bot_seats)
                .expect("Sandbox seats four");
            let session = &mut built.session;
            assert_eq!(
                session.runtime.bot_react,
                BotReact::Pilot,
                "the column reaches a net game"
            );
            session.runtime.bot_react = rule;
            let (b_ai, c_ai) = (session.runtime.bots[0].ai, session.runtime.bots[1].ai);
            let anchor = session.runtime.ai[b_ai].mech.position;
            let handle_of = |runtime: &mercs_sim::mission_runtime::MissionRuntime, index: usize| {
                runtime.actor_handles[index].expect("a world actor")
            };
            let b_handle = handle_of(&session.runtime, session.runtime.ai[b_ai].actor_index);
            let c_handle = handle_of(&session.runtime, session.runtime.ai[c_ai].actor_index);
            let p_handles: Vec<TargetHandle> = (0..2)
                .map(|p| {
                    handle_of(
                        &session.runtime,
                        session.runtime.pilots[p].actor_index.expect("placed"),
                    )
                })
                .collect();
            let label = |h: u16| -> String {
                if h == b_handle.0 {
                    "B".into()
                } else if h == c_handle.0 {
                    "C".into()
                } else if let Some(p) = p_handles.iter().position(|x| x.0 == h) {
                    format!("P{p}")
                } else if h == 0 {
                    "-".into()
                } else {
                    format!("{h:#x}")
                }
            };
            println!("CASE {name}");
            // Layout along x, in centimetres from B's start.
            let far = 300_000.0_f32;
            let place_pilot = |s: &mut crate::Session, p: usize, dx: f32| {
                let m = &mut s.runtime.pilots[p].mech;
                m.position.x = anchor.x + dx;
                m.position.z = anchor.z;
            };
            let place_bot = |s: &mut crate::Session, ai: usize, dx: f32| {
                let m = &mut s.runtime.ai[ai].mech;
                m.position.x = anchor.x + dx;
                m.position.z = anchor.z;
            };
            place_bot(session, b_ai, 0.0);
            match case {
                1 => {
                    place_pilot(session, other, -22_000.0);
                    place_bot(session, c_ai, -12_000.0);
                    place_pilot(session, shooter, far);
                }
                2 => {
                    place_pilot(session, other, -15_000.0);
                    place_bot(session, c_ai, -far);
                    place_pilot(session, shooter, far);
                }
                3 => {
                    place_bot(session, c_ai, -12_000.0);
                    place_pilot(session, other, -far);
                    place_pilot(session, shooter, far);
                }
                _ => {
                    place_pilot(session, other, -far);
                    place_bot(session, c_ai, -far * 1.5);
                    place_pilot(session, shooter, far);
                }
            }
            let aim = |s: &mut crate::Session, p: usize, at: mercs_sim::movement::Vector3| {
                let m = &mut s.runtime.pilots[p].mech;
                let degrees = (at.x - m.position.x)
                    .atan2(at.z - m.position.z)
                    .to_degrees();
                m.heading_degrees = degrees;
                m.previous_heading_degrees = degrees;
            };
            let mut last = [(i16::MIN, u16::MAX); 2];
            // Each pilot's first and last landed hit on B, in the runtime's
            // ticks (its threat record, which the hold reads).
            let mut first_hit: [Option<i32>; 2] = [None; 2];
            let mut last_hit: [Option<i32>; 2] = [None; 2];
            let mut turned_at = None;
            let mut on_shooter_ticks = 0;
            let total = pre + burst + tail;
            for tick in 0..total {
                if tick == pre {
                    let b = session.runtime.ai[b_ai].mech.position;
                    let m = &mut session.runtime.pilots[shooter].mech;
                    m.position.x = b.x + 15_000.0;
                    m.position.z = b.z;
                }
                if case == 2 && tick == 5 * second {
                    let b = session.runtime.ai[b_ai].mech.position;
                    let m = &mut session.runtime.pilots[other].mech;
                    m.position.x = b.x - 15_000.0;
                    m.position.z = b.z;
                }
                let mut actions = [ActionState::default(); 2];
                let shooting = |p: usize| {
                    (p == shooter && tick >= pre && tick < pre + burst)
                        || (case == 2 && p == other && tick >= 5 * second)
                };
                for (p, action) in actions.iter_mut().enumerate() {
                    if shooting(p) && !session.runtime.pilots[p].mech.destroyed {
                        let at = session.runtime.ai[b_ai].mech.position;
                        aim(session, p, at);
                        action.fire = true;
                        if tick % 60 == 0 {
                            let weapon = (tick / 60) as usize % 4;
                            session.sim_input_for(
                                p,
                                flight_record::SimInput::SelectWeapon(Some(weapon)),
                            );
                        }
                    }
                }
                // What the bot work would choose before the rule, from the
                // positions it reads this step: the nearest live Mech, pilots
                // first, then the other bot, the first on a tie.
                let nearest = {
                    let runtime = &session.runtime;
                    let from = runtime.ai[b_ai].mech.position;
                    let mut best: Option<(f32, u16)> = None;
                    for (h, mech) in [
                        (p_handles[0].0, &runtime.pilots[0].mech),
                        (p_handles[1].0, &runtime.pilots[1].mech),
                        (c_handle.0, &runtime.ai[c_ai].mech),
                    ] {
                        let d = (mech.position.x - from.x).hypot(mech.position.z - from.z);
                        if !mech.destroyed && best.is_none_or(|(most, _)| d < most) {
                            best = Some((d, h));
                        }
                    }
                    best.map(|(_, h)| h)
                };
                let held_before = session.runtime.bots[0].turned_on;
                session.step_pilots(&actions);
                let runtime = &session.runtime;
                let now = runtime.tick;
                for p in 0..2 {
                    if let Some(at) = runtime
                        .world
                        .player_threats
                        .last_blow(b_handle.slot(), p_handles[p].slot())
                    {
                        first_hit[p].get_or_insert(at);
                        last_hit[p] = Some(at);
                    }
                }
                for (k, ai) in [b_ai, c_ai].into_iter().enumerate() {
                    let rules = &runtime.ai[ai].rules;
                    let state = (rules.state, rules.targets.working);
                    if state != last[k] {
                        println!(
                            "  t={tick:5} {} state {:2} working {}",
                            if k == 0 { "B" } else { "C" },
                            state.0,
                            label(state.1)
                        );
                        last[k] = state;
                    }
                }
                let b = &runtime.ai[b_ai];
                let engaged = b.rules.state == AiState::Target as i16
                    || b.rules.state == AiState::Attack as i16;
                let on = |p: usize| engaged && b.rules.targets.working == p_handles[p].0;
                if on(shooter) {
                    on_shooter_ticks += 1;
                }
                if b.mech.destroyed
                    || runtime.pilots[0].mech.destroyed
                    || runtime.pilots[1].mech.destroyed
                {
                    continue;
                }
                // A pilot's hold, a tick's margin either side of the rule's
                // reckoning: his last landed hit well within HOLD_TICKS, or
                // well past it (or none).
                let age = |p: usize| last_hit[p].map(|at| now - at);
                let within = |p: usize| age(p).is_some_and(|a| a < HOLD_TICKS - 2);
                let past = |p: usize| age(p).is_none_or(|a| a >= HOLD_TICKS + 2);
                if rule == BotReact::Kept {
                    // Before the rule: B keeps C while C stands.
                    if first_hit[shooter].is_some() && !runtime.ai[c_ai].mech.destroyed {
                        assert!(!on(shooter), "{name}: t={tick} B on the shooter");
                        holds += 1;
                    }
                    continue;
                }
                // The first pilot to land, and the other.
                let first = match (first_hit[0], first_hit[1]) {
                    (Some(a), Some(b)) if b < a => 1,
                    (Some(_), _) => 0,
                    (None, Some(_)) => 1,
                    (None, None) => continue,
                };
                let other_ = 1 - first;
                let since_first = now - first_hit[first].expect("landed");
                // The turn: within two ticks of the first landed hit.
                if turned_at.is_none() && on(first) {
                    turned_at = Some(now);
                    assert!(
                        since_first <= 2,
                        "{name}: B turned {since_first} ticks after the hit"
                    );
                    println!("  t={tick:5} B on P{first}, {since_first} ticks after his first hit");
                    turns += 1;
                }
                if since_first < 2 {
                    continue;
                }
                if within(first) {
                    // Held: the first pilot to land, whoever landed since.
                    assert!(
                        on(first),
                        "{name}: t={tick} B left P{first} within his hold (working {})",
                        label(b.rules.targets.working)
                    );
                    holds += 1;
                } else if past(first) && within(other_) {
                    // The first's hold over, the other's on: the other.
                    assert!(
                        on(other_),
                        "{name}: t={tick} B not on P{other_} in his hold (working {})",
                        label(b.rules.targets.working)
                    );
                    holds += 1;
                } else if past(0) && past(1) {
                    assert_eq!(runtime.bots[0].turned_on, None, "{name}: t={tick} let go");
                }
                if held_before.is_some() && runtime.bots[0].turned_on.is_none() {
                    // Let go this step: the nearest, as before the rule.
                    let gives = nearest.expect("a live Mech");
                    assert_eq!(
                        label(b.rules.targets.working),
                        label(gives),
                        "{name}: t={tick} past the hold B chooses the nearest"
                    );
                    println!("  t={tick:5} the hold let go: B on {}", label(gives));
                    releases += 1;
                }
            }
            let runtime = &session.runtime;
            let b = &runtime.ai[b_ai];
            println!(
                "SUMMARY {name}: first hits {first_hit:?}, last hits {last_hit:?}, turned at {turned_at:?}, {on_shooter_ticks} ticks on the shooter; B destroyed {}, shooter destroyed {}; end: B state {} working {}",
                b.mech.destroyed,
                runtime.pilots[shooter].mech.destroyed,
                b.rules.state,
                label(b.rules.targets.working),
            );
            if rule == BotReact::Pilot {
                assert!(
                    first_hit[shooter].is_some(),
                    "{name}: the shooter's fire landed"
                );
                assert!(turned_at.is_some(), "{name}: B turned on the first to land");
            }
            seconds_on += on_shooter_ticks / second;
        }
        println!(
            "{turns} turns, {holds} held ticks, {releases} releases, {seconds_on} s on the shooter"
        );
        assert!(releases >= 2, "the hold's end was seen");
    }

    /// **One ending per squad on the team maps** (D12, ADR 0142): on each of
    /// BAS1 to BAS4, four pilots in two squads, a team game; the statics
    /// squad `w`'s mandatory objective binds (the other squad's base, or
    /// BAS3's command post) destroyed. Squad `w`'s star succeeds, the
    /// other's fails by `w`'s control record, the match ends with `w` the
    /// winner, and each squad hears its own result alone (each machine
    /// announcing its own group's). The control: the same match outside a
    /// team game names no winner and announces pilot 0's group alone.
    #[test]
    #[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
    fn on_the_team_maps_each_squad_has_its_ending_and_the_winner_is_named() {
        use mercs_sim::mission::Status;
        let _levers = crate::lever_lock();
        let bytes = archive();
        for id in ["BAS1", "BAS2", "BAS3", "BAS4"] {
            let map = map(id);
            assert!(!map.free_for_all(), "{id} is a team map");
            let starts = map.starts();
            let mut seats = seats(&bytes, 4);
            for (k, seat) in seats.iter_mut().enumerate() {
                seat.group = starts[k / 2].group;
            }
            // BAS3's defenders win by no static: only squad A's goal is one.
            let winners: &[u8] = if id == "BAS3" { &[0] } else { &[0, 1] };
            for &w in winners {
                for team_game in [true, false] {
                    let settings =
                        settings(&bytes, &map.scene(), "tbr00std").with_options(MatchOptions {
                            team_game,
                            ..MatchOptions::default()
                        });
                    let mut built = assemble_map(&bytes, &settings, &map, &seats).expect(id);
                    let session = &mut built.session;
                    assert_eq!(session.runtime.team_game(), team_game);
                    let idle = vec![ActionState::default(); 4];
                    for _ in 0..181 {
                        session.step_pilots(&idle);
                    }
                    let runtime = &mut session.runtime;
                    let star_of = |g: u8| {
                        runtime
                            .mission
                            .spec
                            .stars
                            .iter()
                            .position(|s| s.group_index == i32::from(g))
                    };
                    let star = star_of(w).expect("the winner's star");
                    let other = star_of(1 - w).expect("the loser's star");
                    // The statics the winner's mandatory objective binds.
                    let goal = runtime.mission.spec.stars[star]
                        .objectives
                        .iter()
                        .position(|o| {
                            o.requirement == mercs_sim::mission::Requirement::Mandatory
                                && o.kind_mask & mercs_sim::mission::kind::ALL_TARGETS_PASS != 0
                        })
                        .expect("a goal of statics");
                    let handles: Vec<_> = runtime.bound[star][goal].handles().to_vec();
                    let mut felled = 0;
                    for handle in &handles {
                        let piece = runtime
                            .scenery_statics
                            .iter()
                            .position(|link| link.is_some_and(|link| link.handle == *handle));
                        if let Some(piece) = piece
                            && runtime.destroy_static_for_review(piece)
                        {
                            felled += 1;
                        }
                    }
                    let mut heard = vec![Vec::new(); 4];
                    let mut ended_at = None;
                    for _ in 0..30 * 182 {
                        session.step_pilots(&idle);
                        for (p, lines) in heard.iter_mut().enumerate() {
                            lines.extend(session.runtime.spoken_of(p).iter().map(|l| l.head));
                        }
                        if session.runtime.mission_over() {
                            ended_at = Some(session.runtime.tick);
                            break;
                        }
                    }
                    let runtime = &session.runtime;
                    let statuses = (
                        runtime.mission.stars[star].status,
                        runtime.mission.stars[other].status,
                    );
                    println!(
                        "{id} squad {w}'s goal ({} statics, {felled} felled), team game {team_game}: stars {statuses:?}, ended at {ended_at:?}, winner {:?}, heard {heard:?}",
                        handles.len(),
                        runtime.winning_team()
                    );
                    assert!(felled > 0, "{id}: statics felled");
                    assert_eq!(statuses.0, Status::Succeeded, "{id}: squad {w} succeeds");
                    assert!(statuses.1.is_failure(), "{id}: the other fails");
                    assert!(ended_at.is_some(), "{id}: the match ends");
                    let (success, _) = runtime.star_sounds[star];
                    let (_, failure) = runtime.star_sounds[other];
                    for (p, lines) in heard.iter().enumerate() {
                        let group = runtime.pilots[p].group;
                        let hears = |id: i32| lines.contains(&id);
                        if team_game {
                            assert_eq!(
                                hears(success),
                                group == w,
                                "{id}: pilot {p} and the success"
                            );
                            assert_eq!(
                                hears(failure),
                                group != w,
                                "{id}: pilot {p} and the failure"
                            );
                        } else {
                            // Pilot 0's group's result, to his group alone.
                            let own = if w == 0 { success } else { failure };
                            assert_eq!(hears(own), group == 0, "{id}: pilot {p}, the control");
                            let theirs = if w == 0 { failure } else { success };
                            assert!(!hears(theirs), "{id}: pilot {p} hears no other squad's");
                        }
                    }
                    assert_eq!(
                        runtime.winning_team(),
                        team_game.then_some(w),
                        "{id}: the winner"
                    );
                }
            }
        }
    }
}

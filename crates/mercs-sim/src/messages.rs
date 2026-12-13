//! The computer's voice: the message tables and what posting one does.
//!
//! **Recovered 2026-09-07.** Every line the cockpit computer speaks is a
//! record of twelve bytes — a `SNDS` resource and the words it says — in one
//! of five tables in the module's data, and every trigger in the game posts
//! one by *index*. Nothing in the module names a sound by symbol, which is
//! why a sweep of the sound-enqueue sites for the resource numbers found
//! none of them: the numbers live in the tables, not in the code.
//!
//! The voice is **Bitching Betty** — the resources are the `BET*` family in
//! `SNDS`, with three `GENE*` among them. See
//! `docs/behavior/computer-messages.md` for the recovery, the trigger map and
//! the addresses.
//!
//! **A posted message plays its record's sound and shows its words**, and a
//! message may carry a *suffix* record whose sound plays after it and whose
//! words are appended — which is how `Critical hit : ` + `gyro` and `MASC` +
//! `engaged` are one message each. The committer `0x10010329` calls the
//! enqueue `0x10006687` twice for exactly that reason.
//!
//! **The computer speaks to the local player alone.** Every posting site
//! that could fire for another Mech guards on `obj[+4] == [0x100AEA48]`
//! first; this crate's callers are the player's paths, so the guard is where
//! they are rather than here.

/// One message record: `0x10010329` reads the sound at `+0x00` and the words
/// at `+0x04`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Message {
    /// The `SNDS` resource the poster plays, or `0` for a silent line.
    pub sound: i32,
    /// The words the message bar shows.
    pub text: &'static str,
}

/// The computer's own lines, `0x1008CBA0` — what `0x10010AB9`'s first
/// argument indexes.
pub const COMPUTER: [Message; 39] = [
    Message {
        sound: 59,
        text: "Heat level critical",
    },
    Message {
        sound: 70,
        text: "Thermal threshold has been exceeded. Shutdown sequence initiated",
    },
    Message {
        sound: 73,
        text: "Shutdown sequence overridden",
    },
    Message {
        sound: 8,
        text: "Shutdown sequence initiated",
    },
    Message {
        sound: 9,
        text: "Self-destruct sequence initiated",
    },
    Message {
        sound: 10,
        text: "Target is currently engaged",
    },
    Message {
        sound: 11,
        text: "Chain fire",
    },
    Message {
        sound: 12,
        text: "Group fire",
    },
    Message {
        sound: 43,
        text: "Internal ammo explosion detected",
    },
    Message {
        sound: 53,
        text: "NARC missle probe",
    },
    Message {
        sound: 54,
        text: "Anti-missle suite",
    },
    Message {
        sound: 49,
        text: "Critical hit : ",
    },
    Message {
        sound: 4,
        text: "Ejecting",
    },
    Message {
        sound: 7,
        text: "Shutting down",
    },
    Message {
        sound: 102,
        text: "Enemy target of opportunity identified",
    },
    Message {
        sound: 103,
        text: "Friendly target identified",
    },
    Message {
        sound: 108,
        text: "Neutral target identified",
    },
    Message {
        sound: 61,
        text: "External camera engaged",
    },
    Message {
        sound: 62,
        text: "Satellite link established",
    },
    Message {
        sound: 63,
        text: "Inspection successful",
    },
    Message {
        sound: 64,
        text: "Target is beyond inspection radius",
    },
    Message {
        sound: 65,
        text: "Enemy mech destroyed",
    },
    Message {
        sound: 66,
        text: "Enemy vehicle destroyed",
    },
    Message {
        sound: 67,
        text: "Enemy aircraft destroyed",
    },
    Message {
        sound: 68,
        text: "Enemy target destroyed",
    },
    Message {
        sound: 68,
        text: "Enemy target destroyed",
    },
    Message {
        sound: 69,
        text: "Enemy power-up detected",
    },
    Message {
        sound: 71,
        text: "Image enhancement",
    },
    Message {
        sound: 72,
        text: "Light amplification",
    },
    Message {
        sound: 60,
        text: "Autopilot",
    },
    Message {
        sound: 55,
        text: "ECM suite",
    },
    Message {
        sound: 56,
        text: "MASC",
    },
    Message {
        sound: 58,
        text: "Atmosphere hostile : ejection aborted",
    },
    Message {
        sound: 57,
        text: "Alotted mission time has been exceeded",
    },
    Message {
        sound: 599,
        text: "Jettisoning Ammo",
    },
    Message {
        sound: 600,
        text: "Nuclear Missile Launched",
    },
    Message {
        sound: 601,
        text: "Narc Lock Aquired",
    },
    Message {
        sound: 602,
        text: "Enemy has acquired Narc beacon lock",
    },
    Message {
        sound: 607,
        text: "Reactor, Sensors, and Weapons on-line",
    },
];

/// The suffix, `0x1008CB78` — `0x10010AB9`'s second argument, or `-1` for
/// none. Two of the three are the same word, which is the module's own
/// duplication and not a transcription slip.
pub const SUFFIX: [Message; 3] = [
    Message {
        sound: 79,
        text: "disengaged",
    },
    Message {
        sound: 75,
        text: "engaged",
    },
    Message {
        sound: 79,
        text: "disengaged",
    },
];

/// The critical-hit vocabulary, `0x1008CD78` — what `0x10010B01` indexes,
/// always as the suffix of [`CRITICAL_HIT`].
pub const COMPONENT: [Message; 39] = [
    Message {
        sound: 13,
        text: "weapon destroyed",
    },
    Message {
        sound: 43,
        text: "internal ammo explosion detected",
    },
    Message {
        sound: 53,
        text: "NARC missle probe",
    },
    Message {
        sound: 54,
        text: "anti-missle suite",
    },
    Message {
        sound: 14,
        text: "jump-jet exhaust port",
    },
    Message {
        sound: 15,
        text: "heat-sink",
    },
    Message {
        sound: 16,
        text: "life-support",
    },
    Message {
        sound: 17,
        text: "engine",
    },
    Message {
        sound: 20,
        text: "gyro",
    },
    Message {
        sound: 21,
        text: "sensors",
    },
    Message {
        sound: 22,
        text: "leg",
    },
    Message {
        sound: 23,
        text: "hip",
    },
    Message {
        sound: 24,
        text: "arm",
    },
    Message {
        sound: 25,
        text: "torso",
    },
    Message {
        sound: 26,
        text: "left leg",
    },
    Message {
        sound: 27,
        text: "right leg",
    },
    Message {
        sound: 28,
        text: "left arm",
    },
    Message {
        sound: 31,
        text: "right arm",
    },
    Message {
        sound: 32,
        text: "left torso",
    },
    Message {
        sound: 33,
        text: "right torso",
    },
    Message {
        sound: 34,
        text: "center torso",
    },
    Message {
        sound: 35,
        text: "head",
    },
    Message {
        sound: 36,
        text: "LRM",
    },
    Message {
        sound: 38,
        text: "SRM",
    },
    Message {
        sound: 39,
        text: "streak SRM",
    },
    Message {
        sound: 40,
        text: "machine gun",
    },
    Message {
        sound: 41,
        text: "gauss rifle",
    },
    Message {
        sound: 42,
        text: "LBX auto cannon",
    },
    Message {
        sound: 44,
        text: "Ultra auto cannon",
    },
    Message {
        sound: 45,
        text: "particle cannon",
    },
    Message {
        sound: 46,
        text: "ER large laser",
    },
    Message {
        sound: 47,
        text: "ER medium laser",
    },
    Message {
        sound: 48,
        text: "ER small laser",
    },
    Message {
        sound: 50,
        text: "large pulse laser",
    },
    Message {
        sound: 51,
        text: "medium pulse laser",
    },
    Message {
        sound: 52,
        text: "small pulse laser",
    },
    Message {
        sound: 60,
        text: "autopilot",
    },
    Message {
        sound: 55,
        text: "ECM suite",
    },
    Message {
        sound: 56,
        text: "MASC",
    },
];

/// A lancemate's reports, `0x1008CA98` — `0x10010985`'s first argument,
/// addressed to one of [`ADDRESSEE`].
///
/// **Authored, complete, and posted by nothing.** Only the report dispatch's
/// default arm reads this table, reports `0`, `7` and `8` reach that arm, and
/// no site in the module passes any of the three — established by a complete
/// enumeration of the seven call sites and again by a byte-level scan of the
/// file. What a lancemate really says is in [`crate::lance_voices`]. The
/// table is kept because a dead table read from the module is a measurement,
/// and because a future call site passing 0, 7 or 8 would need it.
pub const LANCE: [Message; 11] = [
    Message {
        sound: 0,
        text: "cannot do this",
    },
    Message {
        sound: 2,
        text: "attacking your target",
    },
    Message {
        sound: 168,
        text: "joining formation",
    },
    Message {
        sound: 289,
        text: "patrolling your target",
    },
    Message {
        sound: 97,
        text: "running awayyyyyy",
    },
    Message {
        sound: 29,
        text: "reports target destroyed",
    },
    Message {
        sound: 30,
        text: "destroyed",
    },
    Message {
        sound: 49,
        text: "critical hit",
    },
    Message {
        sound: 4,
        text: "ejecting",
    },
    Message {
        sound: 6,
        text: "reports system shutdown",
    },
    Message {
        sound: 37,
        text: "reports task complete. Rejoining formation",
    },
];

/// Who a lancemate's report is addressed to, `0x1008CA70` —
/// `0x10010985`'s second argument, and dead for the same reason [`LANCE`] is.
///
/// Three records against four accepted addressees: `4`, the player's own
/// formation slot, would index past the end into [`LANCE`]. Unreachable,
/// because the only arm that reads either table is.
pub const ADDRESSEE: [Message; 3] = [
    Message {
        sound: 1,
        text: "All points",
    },
    Message {
        sound: 287,
        text: "Point 2",
    },
    Message {
        sound: 288,
        text: "Point 3",
    },
];

/// `Critical hit : `, the fixed prefix `0x10010B01` posts every component
/// under: index 11 of [`COMPUTER`], which `0x1008CC24` is a pointer into.
pub const CRITICAL_HIT: usize = 11;

#[cfg(test)]
mod tests {
    use super::*;

    /// **The tables are the module's, transcribed whole.** Their lengths and
    /// three spot values are what a later reader checks a re-dump against.
    #[test]
    fn the_tables_are_the_lengths_the_module_holds() {
        assert_eq!(COMPUTER.len(), 39);
        assert_eq!(SUFFIX.len(), 3);
        assert_eq!(COMPONENT.len(), 39);
        assert_eq!(LANCE.len(), 11);
        assert_eq!(ADDRESSEE.len(), 3);
        assert_eq!(
            COMPUTER[0],
            Message {
                sound: 59,
                text: "Heat level critical"
            }
        );
        assert_eq!(COMPUTER[CRITICAL_HIT].text, "Critical hit : ");
        assert_eq!(
            COMPONENT[8],
            Message {
                sound: 20,
                text: "gyro"
            }
        );
    }

    /// **A message is its line and its tail**, in that order, and a record
    /// with no sound plays nothing.
    #[test]
    fn a_posted_message_joins_its_words_and_plays_both_sounds() {
        let masc = Posted {
            line: computer::MASC,
            tail: Tail::Suffix(suffix::ENGAGED),
        };
        assert_eq!(masc.words(), "MASC engaged");
        assert_eq!(masc.sounds(), vec![56, 75]);

        let plain = Posted {
            line: computer::JETTISONING_AMMO,
            tail: Tail::None,
        };
        assert_eq!(plain.words(), "Jettisoning Ammo");
        assert_eq!(plain.sounds(), vec![599]);

        // The head carries its own separator, so a component does not get a
        // second one.
        let critical = Posted {
            line: CRITICAL_HIT,
            tail: Tail::Component(8),
        };
        assert_eq!(critical.words(), "Critical hit : gyro");
        assert_eq!(critical.sounds(), vec![49, 20]);

        // A lancemate's "cannot do this" carries sound 0, which the enqueue
        // refuses; the words still stand.
        assert_eq!(LANCE[0].sound, 0);
    }

    /// **Every equipment class the switch names, and the one it does not.**
    /// `0x10036B7F`'s byte table and jump table, flattened: thirty classes,
    /// twenty-nine of them spoken and class 28 falling to the default.
    #[test]
    fn the_critical_hit_switch_names_every_class_but_one() {
        assert_eq!(critical_component_for_class(0), Some(22)); // LRM
        assert_eq!(critical_component_for_class(10), Some(25)); // machine gun
        assert_eq!(critical_component_for_class(20), Some(0)); // weapon destroyed
        assert_eq!(critical_component_for_class(27), Some(35)); // small pulse laser
        assert_eq!(critical_component_for_class(29), Some(3)); // anti-missle suite
        assert_eq!(critical_component_for_class(28), None, "the default arm");
        for class in 30..66 {
            assert_eq!(
                critical_component_for_class(class),
                None,
                "class {class} is past the switch's bound"
            );
        }
        for class in 0..30 {
            if class == 28 {
                continue;
            }
            let component = critical_component_for_class(class).expect("named");
            assert!(component < COMPONENT.len(), "class {class} names a record");
        }
    }
}

/// Index into [`COMPONENT`] by name, for the equipment criticals.
///
/// The weapon arm indexes this table through
/// [`critical_component_for_class`]; the installed-equipment arms name their
/// entry outright (`0x10010B01(n)`), and these are those `n`. See
/// `MissionRuntime::equipment_critical`.
pub mod component {
    pub const WEAPON_DESTROYED: usize = 0;
    pub const JUMP_JET_EXHAUST_PORT: usize = 4;
    pub const HEAT_SINK: usize = 5;
    pub const LIFE_SUPPORT: usize = 6;
    pub const ENGINE: usize = 7;
    pub const GYRO: usize = 8;
    pub const SENSORS: usize = 9;
    pub const LEG: usize = 10;
    pub const HIP: usize = 11;
    pub const ARM: usize = 12;
}

/// Index into [`COMPUTER`] by name, for the callers that post one.
///
/// Named rather than numbered at the call site because an index is not
/// readable and the tables are long; the numbers are the module's own and
/// the doc above says where they come from.
pub mod computer {
    pub const HEAT_LEVEL_CRITICAL: usize = 0;
    pub const THERMAL_THRESHOLD_EXCEEDED: usize = 1;
    pub const SHUTDOWN_OVERRIDDEN: usize = 2;
    pub const SHUTDOWN_INITIATED: usize = 3;
    pub const SELF_DESTRUCT: usize = 4;
    pub const TARGET_ALREADY_ENGAGED: usize = 5;
    pub const CHAIN_FIRE: usize = 6;
    pub const GROUP_FIRE: usize = 7;
    pub const AMMO_EXPLOSION: usize = 8;
    pub const NARC_PROBE: usize = 9;
    pub const ANTI_MISSILE_SUITE: usize = 10;
    pub const CRITICAL_HIT: usize = 11;
    pub const EJECTING: usize = 12;
    pub const SHUTTING_DOWN: usize = 13;
    pub const ENEMY_IDENTIFIED: usize = 14;
    pub const FRIENDLY_IDENTIFIED: usize = 15;
    pub const NEUTRAL_IDENTIFIED: usize = 16;
    pub const EXTERNAL_CAMERA: usize = 17;
    pub const SATELLITE_LINK: usize = 18;
    pub const INSPECTION_SUCCESSFUL: usize = 19;
    pub const BEYOND_INSPECTION_RADIUS: usize = 20;
    pub const ENEMY_MECH_DESTROYED: usize = 21;
    pub const ENEMY_VEHICLE_DESTROYED: usize = 22;
    pub const ENEMY_AIRCRAFT_DESTROYED: usize = 23;
    pub const ENEMY_TARGET_DESTROYED: usize = 24;
    /// The **second** *Enemy target destroyed*, and the one the kill
    /// dispatch actually posts (`0x10036395` pushes `0x19`). Records 24 and
    /// 25 are byte-for-byte identical — the same sound `68` and the same
    /// words — so nothing distinguishes them but which site posts which.
    pub const ENEMY_TARGET_DESTROYED_ALT: usize = 25;
    pub const ENEMY_POWER_UP: usize = 26;
    pub const IMAGE_ENHANCEMENT: usize = 27;
    pub const LIGHT_AMPLIFICATION: usize = 28;
    pub const AUTOPILOT: usize = 29;
    pub const ECM_SUITE: usize = 30;
    pub const MASC: usize = 31;
    pub const EJECTION_ABORTED: usize = 32;
    pub const MISSION_TIME_EXCEEDED: usize = 33;
    pub const JETTISONING_AMMO: usize = 34;
    pub const NUCLEAR_MISSILE_LAUNCHED: usize = 35;
    pub const NARC_LOCK_ACQUIRED: usize = 36;
    pub const ENEMY_NARC_LOCK: usize = 37;
    pub const REACTOR_ONLINE: usize = 38;
}

/// Index into [`SUFFIX`].
pub mod suffix {
    pub const DISENGAGED: usize = 0;
    pub const ENGAGED: usize = 1;
    /// The second *disengaged*, the one `TOGGLE_AMS` posts (`0x1000CC89`):
    /// the poster returns at once on suffix 0, so the toggle's is voiced and
    /// shown where the empty bin's is not.
    pub const DISENGAGED_SPOKEN: usize = 2;
}

/// What a message carries after its line: the record the committer plays
/// second and whose words are appended.
///
/// **Two tables, because the two posters use two.** `0x10010AB9` takes its
/// tail from [`SUFFIX`] and `0x10010B01` from [`COMPONENT`], and both hand it
/// to the same committer as `0x1000FEC0`'s second argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tail {
    /// `-1`: the line alone.
    #[default]
    None,
    /// An index into [`SUFFIX`] — `engaged`, `disengaged`.
    Suffix(usize),
    /// An index into [`COMPONENT`], which only `Critical hit : ` takes.
    Component(usize),
}

impl Tail {
    fn record(self) -> Option<&'static Message> {
        match self {
            Self::None => None,
            Self::Suffix(i) => SUFFIX.get(i),
            Self::Component(i) => COMPONENT.get(i),
        }
    }
}

/// One message as a caller posts it: a line, and the record appended to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Posted {
    /// Index into [`COMPUTER`].
    pub line: usize,
    /// What follows it. See [`Tail`].
    pub tail: Tail,
}

impl Posted {
    /// The words, joined as the message bar shows them.
    ///
    /// **No separator between the two**, because the module's own strings
    /// carry it: `Critical hit : ` ends in a space and `MASC` does not, so
    /// joining with one would give `MASC engaged` and `Critical hit :  gyro`.
    /// The head is written to be concatenated.
    #[must_use]
    pub fn words(&self) -> String {
        let head = COMPUTER.get(self.line).map_or("", |m| m.text);
        match self.tail.record() {
            Some(tail) if head.ends_with(' ') => format!("{head}{}", tail.text),
            Some(tail) => format!("{head} {}", tail.text),
            None => head.to_owned(),
        }
    }

    /// The resources the poster plays, in order: the line's, then the tail's.
    /// A record whose sound is not positive plays nothing, which is the
    /// enqueue's own rule.
    #[must_use]
    pub fn sounds(&self) -> Vec<i32> {
        [
            COMPUTER.get(self.line).map(|m| m.sound),
            self.tail.record().map(|m| m.sound),
        ]
        .into_iter()
        .flatten()
        .filter(|sound| *sound > 0)
        .collect()
    }
}

/// Which line announces an enemy's destruction, by the victim's **raw actor
/// class**.
///
/// `0x10036370` dispatches through an eight-entry table at `0x1003653D` on
/// `class - 1`, refusing anything above `7`:
///
/// | Class | What the archive authors it as | Line |
/// | ---: | --- | --- |
/// | 1 | every Mech, battle armour included | *Enemy mech destroyed* |
/// | 2 | aircraft, dropships, minelayers | *Enemy aircraft destroyed* |
/// | 3 | buildings, turrets, SAM sites | *Enemy target destroyed* |
/// | 4 | tanks | *Enemy vehicle destroyed* |
/// | 5 | aircraft **and submarines** | *Enemy aircraft destroyed* |
/// | 6 | nothing authored | — |
/// | 7 | nothing authored | — |
/// | 8 | `AIRCRFTC`, `DROPZ` | *Enemy aircraft destroyed* |
///
/// **The table and the archive agree**, which is the check worth having: the
/// two classes that say nothing are exactly the two
/// `docs/behavior/non-mech-movement-classes.md` finds no authored chassis
/// for, so the silence is unreachable rather than a gap. The one oddity is
/// class 5, whose submarines are announced as aircraft — the module's own
/// conflation, not a mapping error here.
#[must_use]
pub fn kill_line(actor_class: i32) -> Option<usize> {
    Some(match actor_class {
        1 => computer::ENEMY_MECH_DESTROYED,
        2 | 5 | 8 => computer::ENEMY_AIRCRAFT_DESTROYED,
        3 => computer::ENEMY_TARGET_DESTROYED_ALT,
        4 => computer::ENEMY_VEHICLE_DESTROYED,
        _ => return None,
    })
}

/// The component a critical hit on this equipment class is announced as
/// (`0x10036B7F`–`0x10036C66`), or `None` for a class the switch's default
/// arm says nothing for.
///
/// **The class is `equipment_code / 100`**, the same quantity
/// `MissionRuntime::critical_hit` already computes and under the same `< 66`
/// gate; the module's own switch is a byte table at `0x10037B1F` indexing a
/// jump table at `0x10037ADB`, and this is that composition flattened. Class
/// `28` alone falls to the default and is silent.
#[must_use]
pub fn critical_component_for_class(class: u32) -> Option<usize> {
    Some(match class {
        0..=3 => 22,   // LRM
        4..=6 => 23,   // SRM
        7..=9 => 24,   // streak SRM
        10 => 25,      // machine gun
        11 => 26,      // gauss rifle
        12..=15 => 27, // LBX auto cannon
        16..=19 => 28, // Ultra auto cannon
        20 => 0,       // weapon destroyed
        21 => 29,      // particle cannon
        22 => 30,      // ER large laser
        23 => 31,      // ER medium laser
        24 => 32,      // ER small laser
        25 => 33,      // large pulse laser
        26 => 34,      // medium pulse laser
        27 => 35,      // small pulse laser
        29 => 3,       // anti-missle suite
        _ => return None,
    })
}

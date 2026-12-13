//! **A net game's match options** (phase 2, the census's 3.2): the host's
//! options as the original's simulation reads them. At launch the shell
//! writes them to `MW2NET.CFG` and in a network game the loader `0x10024CF0`
//! fills the difficulty record `[0x100AEA44]` from it; the shell's options
//! flag byte lands in the record's bytes (`docs/behavior/netmech.md`, *Host
//! options* and *Where the options go*).
//!
//! Single player's record is the default: every option a net game can turn
//! off is on there (the loader sets `+2`, `+3` and `+9` to 1 and zeroes the
//! words at `+0xB`, `+0xF` and `+0x13`, `0x10024D68`), heat tracking is on
//! and regeneration and unlimited ammunition are off (`mw2dif.cfg`'s `+8`,
//! `+0` and `+4` ship 0, 0 and 1). So a runtime whose options are the
//! default runs every law exactly as single player does.
//!
//! **Where each is read** (ADR 0113 section 11):
//!
//! | Option | Record | Read by |
//! | --- | --- | --- |
//! | regeneration | `+8` | [`crate::mission_end::PilotEnd`], the runtime's `regenerate` |
//! | unlimited ammunition | `+0` | every pilot's round-taking (`MechState::unlimited_ammunition`) |
//! | heat tracking | `+4` | every pilot's heat update (`MechState::heat_held`) |
//! | splash | `+2` | the effect pool's sweep (`EffectPool::set_splash_bypass`) |
//! | collision damage | `+3` | a contact's impact, an actor collision's and a landing's |
//! | radar | `+9` | the app's HUD: no radar at all in a net game with it off |
//! | team game | `+0xA` | the score's leader (none in a team game) |
//! | time of day | `+0xB` | carried: [`MatchOptions::start_hour`]; no law here runs a day clock |
//! | gravity | `+0xF` | in place of the planet's ([`MatchOptions::gravity_of`]) |
//! | temperature | `+0x13` | carried: no law here reads the planet's temperature |

use crate::movement::ClassicGravity;

/// **The match's options**, by the shell's flag byte (bit 0 regeneration,
/// 1 unlimited ammunition, 2 heat tracking, 3 splash, 4 collision damage,
/// 5 radar) and its three words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchOptions {
    /// **Regeneration**, the flag byte's bit 0 into the record's `+8`: a
    /// destroyed warrior comes back by pressing `SPACEBAR` at the viewpoint
    /// hold (`0x100266B4`), and without it he watches. See
    /// [`crate::mission_end::PilotEnd`].
    pub regeneration: bool,
    /// **Unlimited ammunition**, bit 1 into `+0`: the round-taking routines
    /// `0x1000CE3F` and `0x1006C554` skip the local player's Mech while it
    /// is set, and an empty bin then no longer stops it firing. Every pilot
    /// is a local player here (the server runs each one's Mech); an AI
    /// actor, a bot's included, spends as ever.
    pub unlimited_ammunition: bool,
    /// **Heat tracking**, bit 2 into `+4`: with it clear the heat update
    /// `0x10035A9B` holds the local player's heat at zero. Every pilot's.
    pub heat_tracking: bool,
    /// **Splash damage**, bit 3 into `+2`: clear, only the effects 22
    /// (`cNUKE`) and 35 (`ArrowIV`) sweep (`0x10012953`,
    /// [`crate::effects::SPLASH_INDICES`]).
    pub splash: bool,
    /// **Collision damage**, bit 4 into `+3`: the collision and landing
    /// gate (`0x100354AF`): clear, no Mech takes damage from a contact, a
    /// collision or a fall.
    pub collision_damage: bool,
    /// **The radar**, bit 5 into `+9`: in a network game it gates the whole
    /// radar, set-up, step, draw and shrink (`0x10016F32` to `0x10017B6A`).
    pub radar: bool,
    /// **A team game**, `+0xA`, the shell's mode bit 1 (`0x1001C556`): set,
    /// no leader is named by the score (`0x100410DC`).
    pub team_game: bool,
    /// **The time of day**, `+0xB`, the shell's 0-based choice (dawn, day,
    /// dusk, night, *inferred*): in a network game it replaces the planet's
    /// `INIT` start stage (`0x10071253`). `None` is the planet's, single
    /// player's.
    pub time_of_day: Option<u8>,
    /// **Gravity** in sixteenths of a g, `+0xF` shifted left twelve bits:
    /// in a network game it replaces the planet's (`0x10070F2F`). The
    /// shell's spinner runs 4 to 64 by 4, default 16. `None` is the
    /// planet's.
    pub gravity: Option<u8>,
    /// **The temperature**, `+0x13`: -50, 10 or 70 for cold, normal and hot
    /// (`0x1001C53A`); in a network game it replaces the planet's
    /// `[0x10090160]` (`0x10070F95`). `None` is the planet's.
    pub temperature: Option<i8>,
}

impl Default for MatchOptions {
    /// Single player's record.
    fn default() -> Self {
        Self {
            regeneration: false,
            unlimited_ammunition: false,
            heat_tracking: true,
            splash: true,
            collision_damage: true,
            radar: true,
            team_game: false,
            time_of_day: None,
            gravity: None,
            temperature: None,
        }
    }
}

/// How many bytes [`MatchOptions::to_bytes`] writes.
pub const ENCODED_LEN: usize = 5;

/// The shell's start hours for the time of day's four choices, through the
/// day thresholds of `0x1001F546`.
pub const START_HOURS: [u8; 4] = [5, 7, 17, 19];

impl MatchOptions {
    /// The shell's options flag byte for these options (`saveOptions`,
    /// `0x1001C490`).
    #[must_use]
    pub fn flags(self) -> u8 {
        [
            self.regeneration,
            self.unlimited_ammunition,
            self.heat_tracking,
            self.splash,
            self.collision_damage,
            self.radar,
        ]
        .iter()
        .enumerate()
        .fold(0, |flags, (bit, on)| flags | (u8::from(*on) << bit))
    }

    /// The flag byte's six options over single player's words: no team
    /// game, the planet's time, gravity and temperature.
    #[must_use]
    pub fn from_flags(flags: u8) -> Self {
        let bit = |n: u8| flags & (1 << n) != 0;
        Self {
            regeneration: bit(0),
            unlimited_ammunition: bit(1),
            heat_tracking: bit(2),
            splash: bit(3),
            collision_damage: bit(4),
            radar: bit(5),
            ..Self::default()
        }
    }

    /// **The options as bytes** for the match's settings: the flag byte, the
    /// team byte, then the time of day (`0xFF` the planet's), the gravity
    /// (`0` the planet's) and the temperature (`0x80` the planet's).
    #[must_use]
    pub fn to_bytes(self) -> [u8; ENCODED_LEN] {
        [
            self.flags(),
            u8::from(self.team_game),
            self.time_of_day.unwrap_or(0xFF),
            self.gravity.unwrap_or(0),
            self.temperature.unwrap_or(i8::MIN).to_le_bytes()[0],
        ]
    }

    /// The options back from [`Self::to_bytes`].
    #[must_use]
    pub fn from_bytes(bytes: [u8; ENCODED_LEN]) -> Self {
        let [flags, team, time, gravity, temperature] = bytes;
        let temperature = i8::from_le_bytes([temperature]);
        Self {
            team_game: team != 0,
            time_of_day: (time != 0xFF).then_some(time),
            gravity: (gravity != 0).then_some(gravity),
            temperature: (temperature != i8::MIN).then_some(temperature),
            ..Self::from_flags(flags)
        }
    }

    /// **The gravity the match flies under**: the option's in place of the
    /// planet's, `value / 65536 × 0.0296` of the record's word, which is the
    /// planet record's own arithmetic over the byte shifted left twelve
    /// bits (`0x10070F2F`); the planet's `planet` without the option.
    #[must_use]
    pub fn gravity_of(self, planet: ClassicGravity) -> ClassicGravity {
        self.gravity.map_or(planet, |sixteenths| {
            ClassicGravity::from_authored(i32::from(sixteenths) << 12)
        })
    }

    /// **The hour the match's clock starts at**, by the time of day: 05:00,
    /// 07:00, 17:00 or 19:00 (`0x1001F546`); `None` the planet's own stage,
    /// or a choice past the shell's four.
    #[must_use]
    pub fn start_hour(self) -> Option<u8> {
        self.time_of_day
            .and_then(|choice| START_HOURS.get(usize::from(choice)).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_byte_round_trips_and_single_player_does_not_regenerate() {
        assert!(!MatchOptions::default().regeneration);
        let options = MatchOptions {
            regeneration: true,
            ..MatchOptions::default()
        };
        assert_eq!(MatchOptions::from_flags(options.flags()), options);
        assert!(MatchOptions::from_flags(0b11_1111).regeneration);
        assert!(!MatchOptions::from_flags(0b11_1110).regeneration);
    }

    #[test]
    fn single_players_record_has_every_switchable_law_on() {
        let options = MatchOptions::default();
        assert_eq!(options.flags(), 0b11_1100, "heat, splash, collision, radar");
        assert_eq!(
            options.gravity_of(ClassicGravity::MULTIPLIER_ONE),
            ClassicGravity::MULTIPLIER_ONE
        );
        assert_eq!(options.start_hour(), None);
        assert_eq!(MatchOptions::from_bytes(options.to_bytes()), options);
    }

    #[test]
    fn every_option_round_trips_through_its_bytes() {
        for flags in 0..64u8 {
            for (team_game, time_of_day, gravity, temperature) in [
                (false, None, None, None),
                (true, Some(0), Some(4), Some(-50)),
                (true, Some(3), Some(64), Some(70)),
                (false, Some(1), Some(16), Some(10)),
            ] {
                let options = MatchOptions {
                    team_game,
                    time_of_day,
                    gravity,
                    temperature,
                    ..MatchOptions::from_flags(flags)
                };
                assert_eq!(options.flags(), flags);
                assert_eq!(MatchOptions::from_bytes(options.to_bytes()), options);
            }
        }
    }

    #[test]
    fn the_gravity_option_is_the_planet_records_arithmetic() {
        let one_g = MatchOptions {
            gravity: Some(16),
            ..MatchOptions::default()
        };
        let mars = ClassicGravity::from_authored(0x6000);
        assert!((one_g.gravity_of(mars).multiplier() - 1.0).abs() < 1e-6);
        let quarter = MatchOptions {
            gravity: Some(4),
            ..MatchOptions::default()
        };
        assert!((quarter.gravity_of(mars).multiplier() - 0.25).abs() < 1e-6);
        let hours: Vec<_> = (0..5)
            .map(|choice| {
                MatchOptions {
                    time_of_day: Some(choice),
                    ..MatchOptions::default()
                }
                .start_hour()
            })
            .collect();
        assert_eq!(hours, [Some(5), Some(7), Some(17), Some(19), None]);
    }
}

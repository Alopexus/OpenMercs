//! **What kind of sound a sound is, and how loud the player has each kind.**
//!
//! Every call that starts a sound names its [`Kind`], so a new one cannot be
//! written without one. A voice is heard at its own gain times its kind's
//! level ([`Levels::of`]); with every level at full that product is the gain
//! itself, so the mix is what it was before there were levels.
//!
//! The original has two such levels, sound effects and music
//! (`mw2snd.cfg`); the split of its effects into three here is this
//! project's.

/// Where a sound comes from, as the player's levels tell sounds apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The world and the Mech in it, and a room's ambience.
    Effects,
    /// Someone speaking: the Mech's computer, the lance, a briefing, an
    /// announcement.
    Speech,
    /// The missions' tracks and the shell's.
    Music,
    /// The shell answering the player: its chimes, its letters writing in.
    Interface,
    /// A film's own sound, already mixed: the master alone.
    Film,
}

/// The player's levels, each `0.0` (off) to `1.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    pub master: f32,
    pub effects: f32,
    pub speech: f32,
    pub music: f32,
    pub interface: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            master: 1.0,
            effects: 1.0,
            speech: 1.0,
            music: 1.0,
            interface: 1.0,
        }
    }
}

impl Levels {
    /// What a sound of `kind` is multiplied by.
    #[must_use]
    pub fn of(&self, kind: Kind) -> f32 {
        self.master
            * match kind {
                Kind::Effects => self.effects,
                Kind::Speech => self.speech,
                Kind::Music => self.music,
                Kind::Interface => self.interface,
                Kind::Film => 1.0,
            }
    }
}

/// How long a sounding voice takes over the whole range when the player
/// moves its level, so that a step of it does not click.
const RAMP_SECONDS: f32 = 0.05;

/// **One voice's kind, and the level it is heard at now**: its kind's from
/// its first sample, and moved toward it while the player changes it.
#[derive(Debug, Clone, Copy)]
pub struct Heard {
    pub kind: Kind,
    now: Option<f32>,
}

impl Heard {
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        Self { kind, now: None }
    }

    /// The level for the next output frame.
    #[allow(clippy::cast_possible_truncation)]
    pub fn step(&mut self, levels: &Levels, output_rate: f64) -> f32 {
        let wanted = levels.of(self.kind);
        let now = self.now.unwrap_or(wanted);
        let most = (1.0 / (f64::from(RAMP_SECONDS) * output_rate.max(1.0))) as f32;
        let next = if (wanted - now).abs() <= most {
            wanted
        } else {
            now + most.copysign(wanted - now)
        };
        self.now = Some(next);
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 5] = [
        Kind::Effects,
        Kind::Speech,
        Kind::Music,
        Kind::Interface,
        Kind::Film,
    ];

    #[test]
    fn each_level_moves_its_own_kind_and_the_master_moves_all() {
        let half = |edit: fn(&mut Levels)| {
            let mut levels = Levels::default();
            edit(&mut levels);
            KINDS.map(|kind| levels.of(kind))
        };
        assert_eq!(half(|_| {}), [1.0; 5]);
        assert_eq!(half(|l| l.effects = 0.5), [0.5, 1.0, 1.0, 1.0, 1.0]);
        assert_eq!(half(|l| l.speech = 0.5), [1.0, 0.5, 1.0, 1.0, 1.0]);
        assert_eq!(half(|l| l.music = 0.5), [1.0, 1.0, 0.5, 1.0, 1.0]);
        assert_eq!(half(|l| l.interface = 0.5), [1.0, 1.0, 1.0, 0.5, 1.0]);
        assert_eq!(half(|l| l.master = 0.5), [0.5; 5]);
    }

    #[test]
    fn a_voice_starts_at_its_level_and_moves_to_a_new_one_without_a_step() {
        let mut levels = Levels {
            effects: 0.25,
            ..Levels::default()
        };
        let mut heard = Heard::new(Kind::Effects);
        assert_eq!(heard.step(&levels, 48_000.0), 0.25, "no rise at its start");
        levels.effects = 1.0;
        let mut last = 0.25;
        for _ in 0..2_400 {
            let next = heard.step(&levels, 48_000.0);
            assert!(next >= last && next - last < 0.001, "{last} to {next}");
            last = next;
        }
        assert_eq!(last, 1.0, "at the level itself, not near it");
    }
}

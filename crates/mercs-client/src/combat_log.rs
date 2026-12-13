//! **The combat log** for the cockpit's LOG page (the Enhanced HUD's E6, the
//! board's quiet page). Presentation only: the simulation counts hits
//! (`StepReport`) but does not list them, so the client **compares what it
//! can see from one look to the next** and writes a line where something
//! changed: armour down past a fifth, structure first reached, a section
//! lost, a weapon lost to a critical hit, a weapon's ammunition out, a
//! lancemate or another Mech destroyed. Each line keeps the mission tick it
//! was written at, so the page can light a fresh one and stamp them all.

use mercs_render::hud::{SECTIONS, SectionState, WEAPON_NAME};
use std::collections::VecDeque;

/// How a line reads: a kill, a warning, or a loss (the board's green, amber
/// and red).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Kill,
    Warning,
    Loss,
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub tick: i32,
    pub words: String,
    pub kind: Kind,
}

/// The sections' short names, in `HudState::sections`' order.
pub const SECTION_NAMES: [&str; SECTIONS] = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];

/// How many lines the log keeps.
const KEPT: usize = 32;

/// **What one look saw**, to compare the next against.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    /// The own Mech's sections.
    pub sections: [SectionState; SECTIONS],
    /// Raw names are formatted only for entries the player will see.
    pub weapons: Vec<(u8, [u8; WEAPON_NAME], bool, Option<i32>)>,
    /// Actor indices in display order. Missing and living actors both
    /// count as not destroyed when comparing the next look.
    pub destroyed: Vec<usize>,
    /// **The own chassis's tags are mirrored**, so each section is named
    /// by the side it stands on (`mech_silhouette::named_by_side`).
    pub mirrored: bool,
}

/// **The log**: its lines, newest last, and the look before.
#[derive(Debug, Default)]
pub struct CombatLog {
    entries: VecDeque<Entry>,
    last: Option<Look>,
}

/// A section's armour in fifths, so a line is written as it crosses one.
fn fifth(share: f32) -> i32 {
    (share.clamp(0.0, 1.0) * 5.0).ceil() as i32
}

impl CombatLog {
    /// The lines, newest first.
    pub fn newest_first(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().rev()
    }

    fn write(&mut self, tick: i32, words: String, kind: Kind) {
        self.entries.push_back(Entry { tick, words, kind });
        while self.entries.len() > KEPT {
            self.entries.pop_front();
        }
    }

    /// **Compare a look with the last** and write what changed, at `tick`.
    /// The first look writes nothing: it is where the mission starts.
    pub fn look(
        &mut self,
        tick: i32,
        now: Look,
        mut identify: impl FnMut(usize) -> Option<(String, bool)>,
    ) {
        let Some(before) = self.last.take() else {
            self.last = Some(now);
            return;
        };
        for (index, (was, is)) in before.sections.iter().zip(&now.sections).enumerate() {
            let name = SECTION_NAMES[crate::mech_silhouette::named_by_side(index, now.mirrored)];
            if is.destroyed && !was.destroyed {
                self.write(tick, format!("{name} DESTROYED"), Kind::Loss);
                continue;
            }
            if is.destroyed {
                continue;
            }
            if is.internal < 1.0 && was.internal >= 1.0 {
                self.write(tick, format!("{name} STRUCTURE HIT"), Kind::Loss);
            } else if fifth(is.armour) < fifth(was.armour) {
                let percent = (is.armour.clamp(0.0, 1.0) * 100.0).round() as i32;
                let words = if percent == 0 {
                    format!("{name} ARMOUR GONE")
                } else {
                    format!("{name} ARMOUR DOWN TO {percent} %")
                };
                self.write(tick, words, Kind::Warning);
            }
        }
        for (slot, name, lost, rounds) in &now.weapons {
            let Some((_, _, was_lost, was_rounds)) = before.weapons.iter().find(|w| w.0 == *slot)
            else {
                continue;
            };
            if *lost && !was_lost {
                let name = crate::cockpit_instruments::weapon_label(name);
                self.write(tick, format!("CRITICAL \u{b7} {name} LOST"), Kind::Loss);
            } else if *rounds == Some(0) && was_rounds.is_some_and(|r| r > 0) {
                let name = crate::cockpit_instruments::weapon_label(name);
                self.write(tick, format!("{name} OUT OF AMMO"), Kind::Warning);
            }
        }
        for &index in &now.destroyed {
            if !before.destroyed.contains(&index)
                && let Some((label, lancemate)) = identify(index)
            {
                if lancemate {
                    self.write(tick, format!("LANCEMATE LOST \u{b7} {label}"), Kind::Loss);
                } else {
                    self.write(tick, format!("DESTROYED \u{b7} {label}"), Kind::Kill);
                }
            }
        }
        self.last = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look {
            sections: [SectionState::default(); SECTIONS],
            weapons: vec![
                (0, *b"LRM15\0\0\0", false, Some(8)),
                (2, *b"MLAS\0\0\0\0", false, None),
            ],
            destroyed: Vec::new(),
            mirrored: false,
        }
    }

    fn identify(index: usize) -> Option<(String, bool)> {
        match index {
            3 => Some(("SHD-2D".into(), false)),
            1 => Some(("CN9-A".into(), true)),
            _ => None,
        }
    }

    #[test]
    fn names_are_resolved_once_per_new_loss_even_with_repeated_views() {
        let mut log = CombatLog::default();
        let mut calls = Vec::new();
        let mut observed = |index| {
            calls.push(index);
            identify(index)
        };
        let mut snapshot = look();
        snapshot.destroyed.push(3);
        log.look(0, snapshot.clone(), &mut observed);
        log.look(0, snapshot.clone(), &mut observed);
        snapshot.destroyed.push(1);
        log.look(0, snapshot.clone(), &mut observed);
        snapshot.destroyed.reverse();
        log.look(1, snapshot.clone(), &mut observed);
        log.look(2, look(), &mut observed);
        log.look(3, snapshot, &mut observed);
        assert_eq!(calls, [1, 1, 3]);
        let events: Vec<_> = log.newest_first().map(|e| (e.tick, e.kind)).collect();
        assert_eq!(events, [(3, Kind::Kill), (3, Kind::Loss), (0, Kind::Loss)]);
    }

    /// **On a mirrored chassis the line names the side the part stands
    /// on**: the section tagged the left arm is the Mech's right arm.
    #[test]
    fn a_mirrored_chassis_logs_the_side_its_part_stands_on() {
        let mut log = CombatLog::default();
        let mut first = look();
        first.mirrored = true;
        log.look(0, first.clone(), identify);
        let mut next = first;
        next.sections[4].destroyed = true;
        log.look(10, next, identify);
        let lines: Vec<_> = log.newest_first().map(|e| e.words.clone()).collect();
        assert_eq!(lines, ["RA DESTROYED"]);
    }

    #[test]
    fn the_first_look_writes_nothing() {
        let mut log = CombatLog::default();
        log.look(0, look(), identify);
        assert_eq!(log.newest_first().count(), 0);
    }

    #[test]
    fn each_change_writes_its_line_once() {
        let mut log = CombatLog::default();
        log.look(0, look(), identify);
        let mut next = look();
        next.sections[5].armour = 0.55;
        next.sections[4].destroyed = true;
        next.weapons[0].3 = Some(0);
        next.weapons[1].2 = true;
        next.destroyed = vec![3, 1];
        log.look(10, next.clone(), identify);
        log.look(20, next, identify);
        let lines: Vec<_> = log
            .newest_first()
            .map(|e| (e.words.clone(), e.kind))
            .collect();
        assert_eq!(lines.len(), 6, "{lines:?}");
        assert!(lines.contains(&("LA DESTROYED".into(), Kind::Loss)));
        assert!(lines.contains(&("RA ARMOUR DOWN TO 55 %".into(), Kind::Warning)));
        assert!(lines.contains(&("LRM 15 OUT OF AMMO".into(), Kind::Warning)));
        assert!(lines.contains(&("CRITICAL \u{b7} M LASER LOST".into(), Kind::Loss)));
        assert!(lines.contains(&("DESTROYED \u{b7} SHD-2D".into(), Kind::Kill)));
        assert!(lines.contains(&("LANCEMATE LOST \u{b7} CN9-A".into(), Kind::Loss)));
    }

    /// **Armour writes a line a fifth**, not every hit.
    #[test]
    fn armour_writes_by_the_fifth() {
        let mut log = CombatLog::default();
        log.look(0, look(), identify);
        for (tick, share) in [(1, 0.97), (2, 0.9), (3, 0.79), (4, 0.75), (5, 0.6)] {
            let mut next = look();
            next.sections[2].armour = share;
            log.look(tick, next, identify);
        }
        let lines: Vec<_> = log.newest_first().map(|e| e.words.clone()).collect();
        assert_eq!(lines, ["CT ARMOUR DOWN TO 60 %", "CT ARMOUR DOWN TO 79 %"]);
    }
}

//! **`sol1scn1`'s three champions start in their caves** (both presets,
//! `RULE` version 154, ADR 0328; a player's report: "In the first Solaris
//! mission the enemy mechs are not currently spawning in their respective
//! 'cave' starting locations as they should"): a correction of the
//! original's data, from the original's other releases.
//!
//! The arena has a cave on each of its four sides. The player starts in one,
//! at the marker `SOL1ST01`, (27000, 2700, 0). Each champion is a group of
//! one, placed at its own marker. In the DOS release (v1.05) and in
//! Titanium's own 8-bit archive the three markers stand in the three other
//! caves ([`MOVED`]). In Titanium's 16-bit archive, the one this project
//! reads, they are at (0, 0, 0), (20, 0, 20) and (-20, 0, -20): the three
//! start inside one another in the middle of the arena. The rest of each
//! marker, its heading with it, and every other resource of the scene are
//! the same in the three archives.
//!
//! [`ArenaStarts::Dos`], both columns, puts the three markers where the
//! other releases have them. Every recording made before 154 replays
//! [`ArenaStarts::Titanium`], the default of every harness. The other start
//! markers the 16-bit archive changed, in nine other missions, stay as they
//! are, a decision of ADR 0328. No `classic_*` routine is edited.

/// Where `sol1scn1`'s three champions start (`RULE` version 154).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArenaStarts {
    /// At the 16-bit Titanium archive's markers, together in the middle of
    /// the arena: every recording made before `RULE` version 154, and every
    /// harness.
    #[default]
    Titanium,
    /// At the DOS release's and the 8-bit Titanium's, each in its cave: both
    /// columns.
    Dos,
}

/// The three markers and the position the DOS release gives each, in the
/// archive's own units and frame. The names are the scene's own: no other
/// scene's closure carries them.
pub const MOVED: [(&str, [i32; 3]); 3] = [
    ("SOL1ST11", [-27_000, 2_700, 0]),
    ("SOL1ST21", [0, 2_700, 27_000]),
    ("SOL1ST31", [0, 2_700, -27_000]),
];

/// The position the marker resource `name` takes under `rule`, in the
/// archive's own units and frame; `None` where it keeps its authored one.
#[must_use]
pub fn position(rule: ArenaStarts, name: &str) -> Option<[i32; 3]> {
    (rule == ArenaStarts::Dos)
        .then(|| {
            MOVED
                .iter()
                .find(|(marker, _)| marker.eq_ignore_ascii_case(name))
        })
        .flatten()
        .map(|(_, at)| *at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titaniums_markers_stay_where_they_are() {
        assert_eq!(ArenaStarts::default(), ArenaStarts::Titanium);
        for (marker, _) in MOVED {
            assert_eq!(position(ArenaStarts::Titanium, marker), None);
        }
    }

    #[test]
    fn the_dos_markers_move_the_three_champions_and_nothing_else() {
        assert_eq!(
            position(ArenaStarts::Dos, "sol1st11"),
            Some([-27_000, 2_700, 0])
        );
        assert_eq!(
            position(ArenaStarts::Dos, "SOL1ST21"),
            Some([0, 2_700, 27_000])
        );
        assert_eq!(
            position(ArenaStarts::Dos, "Sol1St31"),
            Some([0, 2_700, -27_000])
        );
        // The player's own, another arena's, and one of the nine missions'
        // the 16-bit archive changed too.
        for name in ["sol1st01", "sol2st11", "bet1st11", "gra4st21", ""] {
            assert_eq!(position(ArenaStarts::Dos, name), None, "{name}");
        }
    }
}

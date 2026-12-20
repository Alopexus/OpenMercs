//! **Luthien's first trap goes off on its bait** (both presets, `RULE`
//! version 146, ADR 0309; a tester of `lut1scn1`: "the "dummy Atlas" mechs
//! get destroyed by the SJ forces, but do not trigger an explosion that
//! damages/destroys them during the initial encounter"): a correction of the
//! original's data, from the original's own earlier release.
//!
//! **What the scene authors.** `lut1scn1` opens with two "Dummy Mech" Atlases
//! (groups 1 and 2, at the markers `LUT1ST11` and `LUT1ST21`) as bait for the
//! Smoke Jaguars, and two hidden groups of "Boom" emplacements (groups 8 and
//! 9, at `LUT1ST81` and `LUT1ST91`). Each Boom group's record 2 is a timed
//! order that succeeds 13 seconds in; its nuke record then fires a scripted
//! nuke from one of its members (`MissionRuntime::scripted_nukes`): a sweep
//! whose radius grows to 10,000 units (about 100 m) round that member,
//! 4,096 damage to whatever it reaches. Beside the sweep the nuke spawns
//! effect 22, whose own pool splash grows 28 units a tick over its 1,810
//! ticks (`crate::effects::NUKE_RADIUS_PER_TICK`) to about 507 m.
//!
//! **Where the markers stand.** In both Windows releases (Titanium, the 16-
//! and 8-bit builds) `LUT1ST81` is at (135900, 0, 0) and `LUT1ST91` at
//! (148600, 0, 0): 1,300 m east of the bait, so the blast lands on empty
//! ground about a kilometre from every Jaguar and hurts nobody. In the DOS
//! release (v1.05) the same two markers are at (5900, 0, 0) and
//! (18600, 0, 0), **the bait's own markers**; every other marker and table
//! key of the scene is the same in the three archives. With the DOS markers
//! the blast takes the Jaguars round the bait.
//!
//! **Why not the DOS release's whole effect.** The player's start is the
//! same in all three archives, 180 m and 211 m from the two blasts' centres
//! in the DOS placement: the sweep does not reach him, but the effect's
//! spreading fire does, 3.4 s after the fire, and destroys him at 18.3 s; it
//! destroys a player anywhere within about 400 m of the blasts, at full
//! throttle in reverse from his start too (19.8 s).
//!
//! [`TrapMarkers::Dos`], both columns, the owner's two decisions of 20
//! December ("Yes, both presets"; then, shown the player's death, "Trap on
//! the dummies, short blast only"): in `lut1scn1` each Boom group stands
//! where the DOS release puts it: its own marker, heading and all, at its
//! bait's position ([`MOVED`]). Its members keep their formation slots round
//! it, as every group does, so the nukes fire from the second members, at
//! (144, 85) and (271, 85) m, as in the DOS data. **And the nukes those two
//! groups fire deal their sweep's damage only**: their effect 22 is drawn
//! and heard as any other, its fire rolling out over the ground, but its
//! pool splash damages nobody (`crate::effects::Effect::splash_withheld`).
//! That is a departure from every release of the original. The groups are
//! named to the runtime by the assembly
//! (`MissionRuntime::sweep_only_nuke_groups`), which knows them by their
//! markers; every other nuke in the game, a scene's or a weapon's, keeps
//! its splash. [`TrapMarkers::DosFull`], a lever's only, is the DOS
//! release's placement with the whole effect. Every recording made before
//! 146 replays [`TrapMarkers::Windows`], the default of every harness, so
//! the trap lands where it always did. No `classic_*` routine is edited.

/// Where `lut1scn1`'s two Boom groups stand (`RULE` version 146).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrapMarkers {
    /// At their own markers, as both Windows releases place them, 1,300 m
    /// east of the bait: every recording made before `RULE` version 146, and
    /// every harness.
    #[default]
    Windows,
    /// At the bait's markers, as the DOS release places them, **their nukes'
    /// sweep alone dealing damage**: both columns.
    Dos,
    /// At the bait's markers with the nuke effect's whole splash, the DOS
    /// release as it is: a lever's only (`MERCS_TRAP_MARKERS=full`).
    DosFull,
}

impl TrapMarkers {
    /// Whether the Boom groups stand on the bait.
    #[must_use]
    pub const fn on_the_bait(self) -> bool {
        matches!(self, Self::Dos | Self::DosFull)
    }

    /// Whether the Boom groups' nukes deal their sweep's damage alone, the
    /// effect's own splash withheld.
    #[must_use]
    pub const fn sweep_only(self) -> bool {
        matches!(self, Self::Dos)
    }
}

/// Whether `key`, the marker a group's record 0 names, is one of
/// `lut1scn1`'s two Boom groups' ([`MOVED`]).
#[must_use]
pub fn is_boom_marker(key: &str) -> bool {
    MOVED.iter().any(|(boom, _)| boom.eq_ignore_ascii_case(key))
}

/// Whether a group whose record 0 names `key` fires its nukes with the
/// sweep alone under `rule`: a Boom group under [`TrapMarkers::Dos`].
#[must_use]
pub fn sweep_only_group(rule: TrapMarkers, key: &str) -> bool {
    rule.sweep_only() && is_boom_marker(key)
}

/// The Boom groups' markers and the bait marker whose position the DOS
/// release gives each (`LUT1ST81` and `LUT1ST91` at (5900, 0, 0) and
/// (18600, 0, 0) there, exactly `LUT1ST11` and `LUT1ST21`; nothing else in
/// the records differs). The names are the scene's own: no other scene's
/// closure carries them.
pub const MOVED: [(&str, &str); 2] = [("LUT1ST81", "LUT1ST11"), ("LUT1ST91", "LUT1ST21")];

/// The marker whose **position** a group whose record 0 names `key` takes
/// under `rule`: the bait's for a Boom group under [`TrapMarkers::Dos`] and
/// [`TrapMarkers::DosFull`], else `key` itself. The group keeps its own
/// marker's heading.
#[must_use]
pub fn position_key(rule: TrapMarkers, key: &str) -> &str {
    if !rule.on_the_bait() {
        return key;
    }
    MOVED
        .iter()
        .find(|(boom, _)| boom.eq_ignore_ascii_case(key))
        .map_or(key, |(_, bait)| bait)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_markers_place_every_group_at_its_own() {
        for key in ["lut1st81", "LUT1ST91", "lut1st11", "bet1st11"] {
            assert_eq!(position_key(TrapMarkers::Windows, key), key);
        }
        assert_eq!(TrapMarkers::default(), TrapMarkers::Windows);
    }

    #[test]
    fn the_dos_markers_put_each_boom_group_on_its_bait() {
        for rule in [TrapMarkers::Dos, TrapMarkers::DosFull] {
            assert_eq!(position_key(rule, "lut1st81"), "LUT1ST11");
            assert_eq!(position_key(rule, "LUT1ST91"), "LUT1ST21");
        }
    }

    #[test]
    fn the_dos_markers_move_nothing_else() {
        for rule in [TrapMarkers::Dos, TrapMarkers::DosFull] {
            for key in [
                "lut1st11", "lut1st21", "lut1nuk1", "lut1st82", "med1st81", "x",
            ] {
                assert_eq!(position_key(rule, key), key);
            }
        }
    }

    /// **Only the Boom groups under the columns' rule fire with the sweep
    /// alone**: not under the Windows markers, not under the DOS release's
    /// whole effect, and no other group's marker under any rule.
    #[test]
    fn only_the_boom_groups_under_the_columns_rule_fire_with_the_sweep_alone() {
        assert!(sweep_only_group(TrapMarkers::Dos, "lut1st81"));
        assert!(sweep_only_group(TrapMarkers::Dos, "LUT1ST91"));
        for rule in [TrapMarkers::Windows, TrapMarkers::DosFull] {
            assert!(!sweep_only_group(rule, "lut1st81"));
            assert!(!sweep_only_group(rule, "lut1st91"));
        }
        for rule in [TrapMarkers::Windows, TrapMarkers::Dos, TrapMarkers::DosFull] {
            for key in [
                "lut1st11", "lut1st21", "med1st21", "sig2st61", "wol1st51", "x",
            ] {
                assert!(!sweep_only_group(rule, key), "{rule:?} {key}");
            }
        }
    }
}

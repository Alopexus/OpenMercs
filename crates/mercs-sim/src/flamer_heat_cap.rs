//! **A flamer or a PPC brings a Mech's heat no higher than 90** (wave 5's
//! D10 and D10b; `RULE` version 65 and ADR 0092, placeholders; the owner's Q1
//! of stage 11, 2026-10-23: "we should set a maximum cap of 90 for how high a
//! flamer is able to bring another mech's heat. if the mech being hit is at
//! or above a heat level of 90, no additional heat may be added by the
//! flamer", and "Yes, classic too for the flamer's 90 cap."; then of the
//! PPCs, "Yes, cap them at 90 if so also. The nuke, no, if you get caught in
//! a nuke, that's probably it for you.").
//!
//! **A departure from both original builds, in both presets.** Both builds
//! add a projectile's `+0x48` payload to the struck Mech's heat input
//! `+0xDC4` whatever its heat (16-bit `0x100114BA`-`0x100114D0`, 8-bit
//! `0x1000BF70`-`0x1000BF7E`; [`crate::splash_heat`]): a flamer's 3 a
//! projectile, 30 a trigger pull, and a PPC's 3.5 a bolt, on a Mech at any
//! heat.
//!
//! **Which 90.** The heat the cockpit shows is the Mech's current heat
//! `+0xDCC` itself, on a scale whose full width is 100: the 16-bit heat bar
//! (`0x10029747`) draws `int(heat) * width / 100.0` (`0x1002976F`,
//! `0x100297D5`, the divisor `[0x10087314]` = 100.0) and its dial
//! (`0x10029521`) `heat * 65536 * count / 100` (`0x10029593`-`0x1002959F`);
//! the 8-bit bar and dial (`0x1001D4C0`, `0x1001D650`) multiply the 16.16
//! heat by the width and divide by `0x64` (`0x1001D501`-`0x1001D508`,
//! `0x1001D6B4`-`0x1001D6BB`). The thresholds the heat update reacts at, 40,
//! 65, 80 and 100 ([`crate::heat`]), are on that scale, and so is the
//! flamer's 3 (the 8-bit record's `0x30000`). This project's HUDs read
//! [`crate::heat::HeatState::current`] unchanged (the Enhanced HUD's number
//! is it rounded, its bar it over 100). So the owner's 90 is **90.0 of
//! internal heat**: ten short of the severe band, ten past the overheat
//! latch's 80.
//!
//! **What it caps.** A projectile of weapon type 8, [`FLAMER_WEAPON_TYPE`]
//! (`FLAMER` and `cFLAMER`, the only two records of that type), or of
//! weapon type 6, [`PPC_WEAPON_TYPE`] (`PPC`, `erPPC` and `cerPPC`, the only
//! three, and the only records besides the flamers and `cNUKE` that carry a
//! target heat), that strikes a Mech, the player's or an AI's, by any firer:
//! its payload is cut to what takes the Mech's heat, counted with the heat
//! its input already holds this update, to the cap, and to nothing at or
//! above it (`weapon_catalog`'s `the_capped_records_are_the_flamers_and_the_ppcs`).
//! Nothing else is touched: the Mech's own weapons, its movement and terrain
//! heat, the nuke's 50 (the owner's "no"), and the infernos (which carry no
//! payload and set the flamer's fire, whose heat reaches no Mech;
//! [`crate::splash_heat`]). A Mech can still pass 90 by its own doing.
//!
//! [`FlamerHeatCap::Uncapped`] is both builds' rule and this project's
//! before: every recording made before `RULE` version 65, and
//! `MERCS_FLAMER_HEAT_CAP=off` (or `MERCS_TARGET_HEAT_CAP=off`); a number
//! tries another cap.

/// The flamers' weapon type, record `+0x10`: `FLAMER` and `cFLAMER`, and no
/// other record.
pub const FLAMER_WEAPON_TYPE: i32 = 8;

/// The PPCs' weapon type, record `+0x10`: `PPC`, `erPPC` and `cerPPC`, and
/// no other record.
pub const PPC_WEAPON_TYPE: i32 = 6;

/// The owner's cap, in the heat the cockpit shows (which is the internal
/// heat; see the module's *Which 90*).
pub const OWNER_CAP: f32 = 90.0;

/// Which capped weapon a projectile of `weapon_type` is, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capped {
    Flamer,
    Ppc,
}

impl Capped {
    /// The capped weapon of `weapon_type`: the flamers' 8 and the PPCs' 6.
    #[must_use]
    pub fn of(weapon_type: i32) -> Option<Self> {
        match weapon_type {
            FLAMER_WEAPON_TYPE => Some(Self::Flamer),
            PPC_WEAPON_TYPE => Some(Self::Ppc),
            _ => None,
        }
    }
}

/// How high a flamer's or a PPC's projectiles may bring a struck Mech's
/// heat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FlamerHeatCap {
    /// **Both original builds, and this project before `RULE` version 65**:
    /// a flamer's and a PPC's payload is added whole, whatever the Mech's
    /// heat.
    Uncapped,
    /// **The owner's departure, in both presets, at 90**: a flamer's and a
    /// PPC's payload is added only up to this heat, and none at or above
    /// it.
    At(f32),
}

impl Default for FlamerHeatCap {
    fn default() -> Self {
        Self::At(OWNER_CAP)
    }
}

impl FlamerHeatCap {
    /// The heat a projectile of `weapon_type` carrying `payload` adds to a
    /// struck Mech whose heat, with what its input already holds this
    /// update, is `heat`.
    #[must_use]
    pub fn admitted(self, weapon_type: i32, payload: f32, heat: f32) -> f32 {
        match self {
            Self::At(cap) if Capped::of(weapon_type).is_some() && payload > 0.0 => {
                payload.min((cap - heat).max(0.0))
            }
            _ => payload,
        }
    }
}

/// **What one capped weapon did to the Mechs of one side**, counted by
/// [`FlamerHeat::admit`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FlamerHits {
    /// Projectiles that struck a Mech of the side with a payload.
    pub hits: u32,
    /// The heat they carried, and the heat the rule let in.
    pub carried: f32,
    pub admitted: f32,
    /// Hits the cap cut, and of those, hits it refused whole (the Mech
    /// already at or above it). Under [`FlamerHeatCap::Uncapped`], the hits
    /// the owner's 90 would have cut and refused, counted against
    /// [`OWNER_CAP`] while nothing is cut.
    pub bound: u32,
    pub refused: u32,
}

/// **What the flamers and the PPCs did**, on the player's Mech and on the
/// AI's: a diagnostic, read by the census and the replay check, and by
/// nothing in the simulation. `player` and `ai` are the flamers'.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FlamerHeatTally {
    pub player: FlamerHits,
    pub ai: FlamerHits,
    pub ppc_player: FlamerHits,
    pub ppc_ai: FlamerHits,
}

/// The rule and its tally, the runtime's one field.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FlamerHeat {
    pub cap: FlamerHeatCap,
    pub tally: FlamerHeatTally,
}

impl FlamerHeat {
    /// The heat a projectile adds to a struck Mech at `heat` (its current
    /// heat and what its input holds this update), counted on the player's
    /// side or the AI's when it is a flamer's or a PPC's. See
    /// [`FlamerHeatCap::admitted`].
    pub fn admit(&mut self, on_player: bool, weapon_type: i32, payload: f32, heat: f32) -> f32 {
        let admitted = self.cap.admitted(weapon_type, payload, heat);
        if let Some(kind) = Capped::of(weapon_type)
            && payload > 0.0
        {
            let against = match self.cap {
                FlamerHeatCap::At(cap) => cap,
                FlamerHeatCap::Uncapped => OWNER_CAP,
            };
            let tally = &mut self.tally;
            let side = match (kind, on_player) {
                (Capped::Flamer, true) => &mut tally.player,
                (Capped::Flamer, false) => &mut tally.ai,
                (Capped::Ppc, true) => &mut tally.ppc_player,
                (Capped::Ppc, false) => &mut tally.ppc_ai,
            };
            side.hits += 1;
            side.carried += payload;
            side.admitted += admitted;
            if heat + payload > against {
                side.bound += 1;
                if heat >= against {
                    side.refused += 1;
                }
            }
        }
        admitted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAMER: i32 = FLAMER_WEAPON_TYPE;
    const PPC: i32 = PPC_WEAPON_TYPE;

    /// **Below the cap a hit adds heat only up to it; at or above it, none**;
    /// a hit well below it is whole: a flamer's 3 and a PPC's 3.5 alike.
    #[test]
    fn a_flamer_s_or_a_ppc_s_hit_stops_at_90() {
        let cap = FlamerHeatCap::default();
        assert_eq!(cap, FlamerHeatCap::At(90.0));
        assert_eq!(cap.admitted(FLAMER, 3.0, 0.0), 3.0);
        assert_eq!(cap.admitted(FLAMER, 3.0, 60.0), 3.0);
        assert_eq!(cap.admitted(FLAMER, 3.0, 87.0), 3.0);
        assert_eq!(cap.admitted(FLAMER, 3.0, 88.5), 1.5);
        assert_eq!(cap.admitted(FLAMER, 3.0, 90.0), 0.0);
        assert_eq!(cap.admitted(FLAMER, 3.0, 120.0), 0.0);
        assert_eq!(cap.admitted(PPC, 3.5, 0.0), 3.5);
        assert_eq!(cap.admitted(PPC, 3.5, 86.5), 3.5);
        assert_eq!(cap.admitted(PPC, 3.5, 88.0), 2.0);
        assert_eq!(cap.admitted(PPC, 3.5, 90.0), 0.0);
        assert_eq!(cap.admitted(PPC, 3.5, 120.0), 0.0);
    }

    /// **Only the flamers and the PPCs**: the nuke's 50 (its type 4, the
    /// LRMs') and every other type at 95 are whole, and so is everything
    /// under the old rule.
    #[test]
    fn only_a_flamer_and_a_ppc_are_capped() {
        let cap = FlamerHeatCap::default();
        for other in [0, 1, 2, 3, 4, 5, 7, 9, 10, 11, 12] {
            assert_eq!(cap.admitted(other, 3.5, 95.0), 3.5, "type {other}");
            assert_eq!(cap.admitted(other, 50.0, 95.0), 50.0, "type {other}");
        }
        assert_eq!(FlamerHeatCap::Uncapped.admitted(FLAMER, 3.0, 120.0), 3.0);
        assert_eq!(FlamerHeatCap::Uncapped.admitted(PPC, 3.5, 120.0), 3.5);
        assert_eq!(FlamerHeatCap::At(50.0).admitted(FLAMER, 3.0, 49.0), 1.0);
        assert_eq!(FlamerHeatCap::At(50.0).admitted(PPC, 3.5, 49.0), 1.0);
        assert_eq!(Capped::of(FLAMER), Some(Capped::Flamer));
        assert_eq!(Capped::of(PPC), Some(Capped::Ppc));
    }

    /// **The tally counts the flamers' and the PPCs' hits by side**, and
    /// under the old rule the hits the owner's 90 would have cut, without
    /// cutting them.
    #[test]
    fn the_tally_counts_the_hits_the_cap_binds() {
        let mut rule = FlamerHeat::default();
        assert_eq!(rule.admit(false, FLAMER, 3.0, 50.0), 3.0);
        assert_eq!(rule.admit(false, FLAMER, 3.0, 89.0), 1.0);
        assert_eq!(rule.admit(false, FLAMER, 3.0, 90.0), 0.0);
        assert_eq!(rule.admit(false, 5, 3.5, 99.0), 3.5);
        assert_eq!(rule.admit(true, FLAMER, 3.0, 95.0), 0.0);
        assert_eq!(rule.admit(true, PPC, 3.5, 88.0), 2.0);
        assert_eq!(rule.admit(false, PPC, 3.5, 10.0), 3.5);
        assert_eq!(
            rule.tally.ai,
            FlamerHits {
                hits: 3,
                carried: 9.0,
                admitted: 4.0,
                bound: 2,
                refused: 1,
            }
        );
        assert_eq!(
            rule.tally.player,
            FlamerHits {
                hits: 1,
                carried: 3.0,
                admitted: 0.0,
                bound: 1,
                refused: 1,
            }
        );
        assert_eq!(
            rule.tally.ppc_player,
            FlamerHits {
                hits: 1,
                carried: 3.5,
                admitted: 2.0,
                bound: 1,
                refused: 0,
            }
        );
        assert_eq!(
            rule.tally.ppc_ai,
            FlamerHits {
                hits: 1,
                carried: 3.5,
                admitted: 3.5,
                bound: 0,
                refused: 0,
            }
        );
        let mut before = FlamerHeat {
            cap: FlamerHeatCap::Uncapped,
            ..FlamerHeat::default()
        };
        assert_eq!(before.admit(true, FLAMER, 3.0, 89.0), 3.0);
        assert_eq!(before.admit(true, FLAMER, 3.0, 120.0), 3.0);
        assert_eq!(before.admit(true, PPC, 3.5, 120.0), 3.5);
        let player = before.tally.player;
        assert_eq!((player.admitted, player.bound, player.refused), (6.0, 2, 1));
        let ppc = before.tally.ppc_player;
        assert_eq!((ppc.admitted, ppc.bound, ppc.refused), (3.5, 1, 1));
        assert_eq!(before.tally.ai, FlamerHits::default());
    }
}

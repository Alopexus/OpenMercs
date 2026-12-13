//! Ammunition bins: which weapons need rounds, how many they hold, and what
//! happens when a bin runs out.
//!
//! **All of it is recovered, capacity included.** The firing callback at
//! `0x1006C554` and the AI's availability check at `0x10006032` resolve a slot's
//! bin the same way; the construction at `0x10030534` fills it.
//!
//! ```text
//! ; 0x1006C59B, resolving the bin
//! bin = (slot+0x20 < mech+0x1A0) ? mech + slot+0x20 * 0xDA + 0x1A4 : null
//!
//! ; 0x1006C640, and then spending a round
//! if bin == null:         fire        ; an energy weapon
//! if bin.rounds == -1:    fire        ; unlimited
//! bin.rounds -= 1
//! if bin.rounds <= 0:     empty the critical slot it came from
//! ```
//!
//! A callback that cannot fire returns zero, and the cadence loop **cancels the
//! whole firing cycle** rather than skipping one projectile. See
//! `docs/behavior/weapons-and-projectiles.md`.
//!
//! Consumption follows the MEK's physical records in order within each class.
//! The aggregate total controls firing; physical loads determine cook-off and
//! which exhausted bins the mission-end configuration writer removes.

use std::ops::RangeInclusive;

/// A bin holding this many rounds never empties.
///
/// The firing callback compares against `-1` before it spends, so the sentinel is
/// a value rather than a flag.
pub const UNLIMITED: i32 = -1;

/// The catalog indices of the clan energy weapons.
///
/// `0x10006032` hard-codes two class ranges as needing no bin, and they are
/// exactly the two contiguous runs of energy weapons in the catalog.
pub const CLAN_ENERGY: RangeInclusive<u32> = 0x14..=0x1B;

/// The same, for the Inner Sphere energy weapons.
pub const INNER_SPHERE_ENERGY: RangeInclusive<u32> = 0x33..=0x3C;

/// Whether a weapon class draws from a bin at all.
///
/// **Reproduced as the two hard-coded ranges rather than as a property**, because
/// that is what the original tests. The catalog encodes the same fact a second way
/// — those eighteen records and only those hold `-1` rounds per ton — and the two
/// encodings agreeing exactly is what says either reading is right. A test pins
/// the agreement so a later catalog edit cannot quietly break it.
#[must_use]
pub fn needs_a_bin(class_index: u32) -> bool {
    !(CLAN_ENERGY.contains(&class_index) || INNER_SPHERE_ENERGY.contains(&class_index))
}

/// What a slot has to draw on this update.
///
/// **Three cases, not two.** An `Option<&mut Bin>` would conflate the first and
/// the last, and the difference between them is whether a chassis whose
/// ammunition failed to resolve gets infinite rounds or none — a failure that
/// flatters the player silently. The AI's own availability check at `0x10006032`
/// keeps them apart for exactly this reason: it passes an energy class
/// unconditionally and refuses anything else without a live bin.
#[derive(Debug)]
pub enum Supply<'a> {
    /// Original record-order consumption within a class's shared total.
    Tracked {
        bin: &'a mut Bin,
        loads: &'a mut [Load],
    },
    /// An energy weapon: the original resolves a null bin and skips every check.
    NotRequired,
    /// The class's bin, with rounds to spend or not.
    Bin(&'a mut Bin),
    /// The class needs a bin and the chassis has none.
    Missing,
}

impl Supply<'_> {
    /// Whether a shot can be taken, spending a round if one is needed.
    pub fn spend(&mut self) -> bool {
        match self {
            Supply::Tracked { bin, loads } => {
                if !bin.spend() {
                    return false;
                }
                if bin.rounds != UNLIMITED
                    && let Some(load) = loads
                        .iter_mut()
                        .find(|l| l.class_index == bin.class_index && l.rounds > 0)
                {
                    load.rounds -= 1;
                }
                true
            }
            Supply::NotRequired => true,
            Supply::Bin(bin) => bin.spend(),
            Supply::Missing => false,
        }
    }

    /// Whether a shot could be taken, without spending.
    #[must_use]
    pub fn available(&self) -> bool {
        match self {
            Supply::Tracked { bin, .. } => bin.has_rounds(),
            Supply::NotRequired => true,
            Supply::Bin(bin) => bin.has_rounds(),
            Supply::Missing => false,
        }
    }
}

/// One ammunition bin, shared by every mounted weapon of its class.
///
/// **Per class rather than per mount**, which is what the archive's records
/// describe: a configuration lists one record per ton, several tons may name the
/// same weapon instance, and several weapons of one class draw on the same pile.
/// An Atlas carries two tons for its `LRM20` and one for its `SRM6`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bin {
    /// The catalog index the bin feeds.
    pub class_index: u32,
    /// Rounds remaining, or [`UNLIMITED`].
    pub rounds: i32,
}

/// One serialized ammunition record, identified independently of its weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Load {
    pub code: u16,
    pub class_index: u32,
    pub rounds: i32,
}

impl Bin {
    /// The rounds a number of tons of a class holds.
    ///
    /// **Recovered**, from the construction at `0x10030534`. It walks the
    /// configuration's ammunition records, and for each one computes a per-ton
    /// figure straight out of the catalog before adding it to the class's bin:
    ///
    /// ```text
    /// ; 0x10030534 - the record's linked weapon code gives the class
    /// class          = ammunition_record.weapon_code / 100
    ///
    /// ; 0x10030553 - the per-ton figure, from two catalog fields
    /// per_ton        = catalog[class].rounds_per_ton * catalog[class].projectiles_per_cycle
    ///
    /// ; 0x10030736 - accumulated into the class's bin, one record at a time
    /// bin.rounds    += per_ton
    /// ```
    ///
    /// **The cycle factor is the part that was in doubt and it is in the code.** A
    /// bin is spent one round per projectile, an `LRM20` emits twenty projectiles a
    /// cycle and its record holds `6` per ton — so a straight product would give a
    /// launcher twelve rounds against a twenty-projectile cycle, which cannot
    /// complete one salvo however much it carries. The original multiplies by the
    /// cycle, which gives 240 projectiles, twelve salvos, the tabletop figure.
    ///
    /// Bins are keyed by **class**, so several tons and several mounted weapons of
    /// one class share one pile, and `tons` here is the count of the configuration's
    /// ammunition records naming that class. Summing a constant is a product.
    ///
    /// # The original stores the per-ton figure in sixteen bits
    ///
    /// `0x10030571` writes it as a word and `0x10030739` reads it back **signed**,
    /// so a class whose per-ton figure reached 32,768 would wrap negative. None
    /// does: the largest in the catalog is `cAMS` at 480, and the largest that any
    /// shipped configuration actually carries ammunition for is smaller still. The
    /// narrowing is therefore unobservable and is not reproduced — a test pins that
    /// so a later catalog edit cannot quietly walk into it.
    ///
    /// # A negative rounds-per-ton is not [`UNLIMITED`]
    ///
    /// The eighteen energy records hold `-1` per ton, and the original applies the
    /// same product to them as to everything else: a flamer's cycle of ten would
    /// give `-10`, and `-10` is not the sentinel the firing path compares against.
    /// Such a bin reads as **empty**, not infinite.
    ///
    /// That is reproduced rather than guarded, because the guard would be the
    /// invention here and it would fail in the direction that flatters the player.
    /// What keeps it from ever arising is [`needs_a_bin`], which is the gate the
    /// original uses too — an energy weapon resolves a null bin and never looks.
    #[must_use]
    pub fn capacity_for(rounds_per_ton: i32, projectiles_per_cycle: i32, tons: i32) -> i32 {
        // Saturating rather than wrapping, which is a choice about overflow and
        // not about the rule: the largest product the catalog can reach is 480 a
        // ton, so nothing here comes within six orders of magnitude of the edge.
        rounds_per_ton
            .saturating_mul(projectiles_per_cycle)
            .saturating_mul(tons)
    }

    /// Whether the bin can supply a round.
    #[must_use]
    pub fn has_rounds(&self) -> bool {
        self.rounds == UNLIMITED || self.rounds > 0
    }

    /// Spend one round, and report whether there was one to spend.
    ///
    /// An unlimited bin spends nothing, which is what the `-1` compare before the
    /// decrement is for: without it the sentinel walks down into a real count and
    /// the weapon runs dry after one shot.
    pub fn spend(&mut self) -> bool {
        if self.rounds == UNLIMITED {
            return true;
        }
        if self.rounds <= 0 {
            return false;
        }
        self.rounds -= 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon_catalog::{CATALOG, index_of};

    fn per_ton(name: &str) -> i32 {
        CATALOG[index_of(name).expect("a named record") as usize]
            .class
            .ammunition_per_ton
    }

    /// **The two encodings of "energy weapon" agree exactly.** The firing path
    /// hard-codes two class ranges; the catalog marks the same records with `-1`
    /// rounds per ton. Eighteen records, both ways, and nothing else.
    #[test]
    fn the_hard_coded_ranges_are_exactly_the_records_with_no_rounds_per_ton() {
        let by_range: Vec<&str> = CATALOG
            .iter()
            .enumerate()
            .filter(|(index, _)| !needs_a_bin(*index as u32))
            .map(|(_, record)| record.name)
            .collect();
        let by_field: Vec<&str> = CATALOG
            .iter()
            .filter(|record| record.class.ammunition_per_ton < 0)
            .map(|record| record.name)
            .collect();
        assert_eq!(by_range, by_field);
        assert_eq!(by_range.len(), 18);
    }

    /// A ballistic or missile weapon needs a bin; an energy weapon does not.
    #[test]
    fn only_the_energy_weapons_are_exempt() {
        assert!(needs_a_bin(index_of("LRM20").unwrap()));
        assert!(needs_a_bin(index_of("AC20").unwrap()));
        assert!(needs_a_bin(index_of("MGun").unwrap()));
        assert!(!needs_a_bin(index_of("MLAS").unwrap()));
        assert!(!needs_a_bin(index_of("erPPC").unwrap()));
        assert!(!needs_a_bin(index_of("cFLAMER").unwrap()));
    }

    fn cycle(name: &str) -> i32 {
        CATALOG[index_of(name).expect("a named record") as usize]
            .class
            .projectiles_per_cycle
    }

    fn capacity(name: &str, tons: i32) -> i32 {
        Bin::capacity_for(per_ton(name), cycle(name), tons)
    }

    /// **A bin holds projectiles, and the tabletop figure counts salvos.** Every
    /// case here is `per ton x cycle x tons`, and the salvo count it implies is the
    /// canonical one — which is what says the cycle factor belongs in the product.
    #[test]
    fn tonnage_lands_on_the_tabletop_salvo_counts() {
        // Two tons of LRM20: twelve salvos of twenty missiles.
        assert_eq!(capacity("LRM20", 2), 240);
        assert_eq!(capacity("LRM20", 2) / cycle("LRM20"), 12);
        // One ton of SRM6: fifteen salvos of six.
        assert_eq!(capacity("SRM6", 1), 90);
        assert_eq!(capacity("SRM6", 1) / cycle("SRM6"), 15);
        // Single-projectile weapons are untouched by the factor.
        assert_eq!(capacity("AC20", 2), 10);
        assert_eq!(capacity("MGun", 2), 400);
        assert_eq!(capacity("GAUSS", 1), 8);
    }

    /// **No weapon may hold less than one cycle from a single ton.** That is the
    /// check the straight product failed: two tons of `LRM20` gave twelve rounds
    /// against a twenty-projectile cycle, so the launcher could not complete one
    /// salvo however much ammunition it carried.
    #[test]
    fn one_ton_is_always_at_least_one_full_cycle() {
        for record in &CATALOG {
            if record.class.ammunition_per_ton < 0 {
                continue;
            }
            let held = Bin::capacity_for(
                record.class.ammunition_per_ton,
                record.class.projectiles_per_cycle,
                1,
            );
            assert!(
                held >= record.class.projectiles_per_cycle,
                "{} holds {held} against a cycle of {}",
                record.name,
                record.class.projectiles_per_cycle
            );
        }
    }

    /// **A negative rounds-per-ton is not [`UNLIMITED`], and that is the original's
    /// arithmetic rather than an oversight here.** The construction applies one
    /// product to every class, so a flamer's `-1` per ton over a cycle of ten gives
    /// `-10` — which the firing path's `== -1` compare does not accept, so the bin
    /// reads as empty. Only [`needs_a_bin`] keeps such a bin from being built, and
    /// this is what says the gate is load-bearing rather than an optimisation.
    #[test]
    fn a_negative_rounds_per_ton_reads_as_empty_rather_than_unlimited() {
        let flamer = index_of("cFLAMER").expect("a named record");
        let record = &CATALOG[flamer as usize].class;
        let held = Bin::capacity_for(record.ammunition_per_ton, record.projectiles_per_cycle, 1);
        assert_eq!(held, -10, "one ton of a flamer, by the original's product");
        assert_ne!(held, UNLIMITED, "and that is not the unlimited sentinel");
        assert!(
            !Bin {
                class_index: flamer,
                rounds: held,
            }
            .has_rounds(),
            "a bin holding it would read as empty, not infinite"
        );
        assert!(!needs_a_bin(flamer), "which is why the gate exists");
    }

    /// **The original stores the per-ton figure in sixteen bits and reads it back
    /// signed**, so a class reaching 32,768 would wrap negative and turn a full bin
    /// into an empty one. No record comes close — the largest is `cAMS` at 480 —
    /// which is what makes the narrowing safe to leave out. A later catalog edit
    /// that broke this would be a divergence from the original, not from this test.
    #[test]
    fn the_originals_sixteen_bit_per_ton_store_is_unobservable() {
        for (index, record) in CATALOG.iter().enumerate() {
            let per_ton = Bin::capacity_for(
                record.class.ammunition_per_ton,
                record.class.projectiles_per_cycle,
                1,
            );
            assert_eq!(
                per_ton,
                i32::from(i16::try_from(per_ton).unwrap_or_else(|_| panic!(
                    "record {index} ({}) holds {per_ton} a ton, past a signed word",
                    record.name
                ))),
                "{} does not survive the original's word store",
                record.name
            );
        }
    }

    /// **The three supply cases are distinct**, and the middle one is the only one
    /// that can change. A missing bin refuses; an exempt class never asks.
    #[test]
    fn a_missing_bin_refuses_where_an_exempt_class_does_not() {
        assert!(Supply::NotRequired.available());
        assert!(Supply::NotRequired.spend());
        assert!(!Supply::Missing.available());
        assert!(!Supply::Missing.spend());

        let mut bin = Bin {
            class_index: 0,
            rounds: 1,
        };
        let mut supply = Supply::Bin(&mut bin);
        assert!(supply.available());
        assert!(supply.spend());
        assert!(!supply.available());
        assert!(!supply.spend());
    }

    /// Spending walks a bin down and then refuses.
    #[test]
    fn a_bin_spends_down_to_empty_and_then_refuses() {
        let mut bin = Bin {
            class_index: 0,
            rounds: 2,
        };
        assert!(bin.has_rounds());
        assert!(bin.spend());
        assert!(bin.spend());
        assert_eq!(bin.rounds, 0);
        assert!(!bin.has_rounds());
        assert!(!bin.spend(), "an empty bin has nothing to give");
        assert_eq!(bin.rounds, 0, "and does not go negative");
    }

    /// **An unlimited bin never depletes.**
    #[test]
    fn an_unlimited_bin_never_depletes() {
        let mut bin = Bin {
            class_index: 0,
            rounds: UNLIMITED,
        };
        for _ in 0..1_000 {
            assert!(bin.spend());
        }
        assert_eq!(bin.rounds, UNLIMITED);
    }
}

#[cfg(test)]
mod physical_tests {
    use super::*;
    #[test]
    fn spends_records_in_order_skips_other_classes_and_stops_at_empty() {
        let mut bin = Bin {
            class_index: 35,
            rounds: 3,
        };
        let mut loads = [
            Load {
                code: 10001,
                class_index: 35,
                rounds: 1,
            },
            Load {
                code: 10002,
                class_index: 36,
                rounds: 9,
            },
            Load {
                code: 10003,
                class_index: 35,
                rounds: 2,
            },
        ];
        assert!(
            Supply::Tracked {
                bin: &mut bin,
                loads: &mut loads
            }
            .spend()
        );
        assert_eq!(loads.map(|l| l.rounds), [0, 9, 2]);
        assert!(
            Supply::Tracked {
                bin: &mut bin,
                loads: &mut loads
            }
            .spend()
        );
        assert_eq!(loads.map(|l| l.rounds), [0, 9, 1]);
        assert!(
            Supply::Tracked {
                bin: &mut bin,
                loads: &mut loads
            }
            .spend()
        );
        assert!(
            !Supply::Tracked {
                bin: &mut bin,
                loads: &mut loads
            }
            .spend()
        );
        assert_eq!(bin.rounds, 0);
        assert_eq!(loads.map(|l| l.rounds), [0, 9, 0]);
    }
    #[test]
    fn unlimited_fire_does_not_spend_physical_records() {
        let mut bin = Bin {
            class_index: 35,
            rounds: UNLIMITED,
        };
        let mut loads = [Load {
            code: 10001,
            class_index: 35,
            rounds: 1,
        }];
        for _ in 0..50 {
            assert!(
                Supply::Tracked {
                    bin: &mut bin,
                    loads: &mut loads
                }
                .spend()
            );
        }
        assert_eq!(loads[0].rounds, 1);
        assert_eq!(bin.rounds, UNLIMITED);
    }
}

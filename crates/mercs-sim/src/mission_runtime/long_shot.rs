//! **An AI pilot's long shot** (`RULE` 161, ADR 0335): the runtime's half of
//! [`crate::long_fire`].

use super::{ALPHA_STRIKE_GROUP, MissionRuntime, Struck};
use crate::ai::TargetHandle;
use crate::long_fire::{HEAT_SHARE, LongFire, answers, reach};
use crate::pilot;
use crate::weapons::SlotPhase;

impl MissionRuntime {
    /// **Who hit whose group**, kept under this rule alone.
    pub(super) fn note_attacker(&mut self, struck: Struck, by: u32) {
        if self.long_fire == LongFire::Long {
            let group = match struck {
                Struck::Ai(index) => self.ai[index].group,
                Struck::Pilot(p) => self.pilots[p].group,
            };
            self.attackers.insert((group, by));
        }
    }

    /// **The weapon AI actor `index` answers `target` with from past its
    /// listed range**, where the recovered choice found none.
    pub(super) fn long_shot(
        &mut self,
        index: usize,
        distance: f32,
        target: TargetHandle,
    ) -> Option<usize> {
        let actor = &self.ai[index];
        if self.long_fire != LongFire::Long
            || !self.attackers.contains(&(actor.group, u32::from(target.0)))
        {
            return None;
        }
        let tolerance = pilot::record(actor.config.pilot_index).heat_tolerance();
        let heat = actor.mech.heat.current;
        if heat >= tolerance * HEAT_SHARE {
            return None;
        }
        let loaded = |slot: usize| {
            let slot = &actor.mech.slots[slot];
            !slot.destroyed
                && slot
                    .mount
                    .catalog_index
                    .filter(|class| crate::ammunition::needs_a_bin(*class))
                    .is_none_or(|class| {
                        let mut bins = actor.mech.ammunition.iter();
                        bins.any(|bin| bin.class_index == class && bin.has_rounds())
                    })
        };
        let class = |slot: usize| actor.mech.slots[slot].mount.class;
        let mut fit = (0..actor.mech.slots.len()).filter(|&slot| loaded(slot));
        if fit.any(|slot| class(slot).offers_at(distance)) {
            return None;
        }
        // The one that does the most from here, the first of equals.
        let mut best: Option<(f32, usize)> = None;
        for slot in (0..actor.mech.slots.len()).filter(|&slot| loaded(slot)) {
            let class = class(slot);
            if actor.mech.slots[slot].phase != SlotPhase::Ready
                || !answers(&class)
                || distance <= class.maximum_range_units
                || distance > reach(&class)
                || heat + class.heat_per_shot >= tolerance
            {
                continue;
            }
            let left = crate::range_falloff::damage_left(distance, class.maximum_range_units);
            let does = class.damage_per_projectile * left;
            if best.is_none_or(|(most, _)| does > most) {
                best = Some((does, slot));
            }
        }
        let (_, slot) = best?;
        // The recovered choice's own preference draw, so he is no quicker at
        // it than inside his range.
        let modulus = class(slot).recycle_ticks / super::AI_WEAPON_PREFERENCE_DIVISOR + 1;
        if self.random.modulo(modulus) != 0 {
            return None;
        }
        // A pilot who strikes with a group fires the group his cursor is in:
        // this weapon alone, his choice having cleared the rest.
        if self.takes_the_alpha_strike(index) {
            for (n, other) in self.ai[index].mech.slots.iter_mut().enumerate() {
                other.mount.group = if n == slot { ALPHA_STRIKE_GROUP } else { 0 };
            }
        }
        Some(slot)
    }
}

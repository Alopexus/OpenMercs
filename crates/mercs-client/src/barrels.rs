//! **A remade Mech's gun barrels recoil, and glow as they heat** (the owner,
//! 2026-12-23, of the Warhawk's four: "Could we have each of the weapon (PPC)
//! barrels recoil on each shot before resetting to their correct position half
//! a second later? ... We could also add a slight red glow and heat effect to
//! the ends of the barrels that gets more exaggerated with repeated firings
//! without enough time to cool between shots").
//!
//! **Which barrels**: those a package cuts from their arm as meshes of their
//! own (`remake.json`'s `barrels`, `tools/remake/export.py --barrels`;
//! `remake::Barrel`), so another chassis has them by its export alone.
//!
//! **The shots are read off the projectile pool** ([`Barrels::fired`] from
//! `Client::observe_barrels`): each new projectile, the actor it left and the
//! weapon slot noted with it, whose barrel is the one the shot is drawn from
//! (`remake::barrel_of`). So the player's Mech, an AI pilot's, another
//! pilot's in a net game and a replay's all move alike.
//!
//! **Presentation only**: nothing here is read by the simulation or kept in a
//! recording, and the shots still leave where they left. The places and the
//! heat are functions of the mission's ticks, so a pause holds them. The
//! recoil follows the Enhanced HUD's look, as the seat's does
//! (`recoil::in_force`); the glow and the haze follow the Options row *Heat
//! glow and shimmer* (`hardware::mech_glow`).

use crate::recoil::{self, Class};
use mercs_sim::weapons::WeaponClass;
use std::collections::BTreeMap;

/// **`MERCS_BARREL_RECOIL=<strength>`**: how far the barrels slide, a factor
/// (1 unset; `0` or `off` none; at most [`recoil::MAX_STRENGTH`]).
pub const LEVER: &str = "MERCS_BARREL_RECOIL";

/// The simulation's ticks a second.
const TICKS_PER_SECOND: f32 = crate::boot::TICKS_PER_SECOND;

/// **The slide back**: how long the kick takes, how long the barrel is held
/// at its furthest, and when it is home again, seconds from the shot. The
/// owner's half a second.
pub const KICK_SECONDS: f32 = 0.05;
pub const HELD_SECONDS: f32 = 0.10;
pub const HOME_SECONDS: f32 = 0.5;

/// **What a shot adds to its barrel's heat**, 1 the hottest shown: a Clan ER
/// PPC's 7.5 heat this much, another weapon's in proportion, at most
/// [`MOST_A_SHOT`].
pub const HEAT_A_PPC: f32 = 0.36;
const PPC_HEAT: f32 = 7.5;
const MOST_A_SHOT: f32 = 0.45;

/// **How a barrel cools**: its heat falls by e in this many seconds, so one
/// shot's glow has gone in about eight, and a PPC fired each time it is ready
/// (2.6 s) climbs over five shots to nine tenths of the most.
pub const COOLING_SECONDS: f32 = 5.0;

/// Heat under this is drawn as none.
const COLD: f32 = 0.02;

/// The record's `weapon_type` of the missile launchers, which heat no barrel.
const LAUNCHERS: [i32; 5] = [3, 4, 9, 10, 12];

/// **How far a weapon's shot throws its barrel back**, archive units
/// (centimetres), by the seat's own classes: a laser's never (his rule for
/// the seat's recoil: "Lasers shouldn't have any kick, ever"), nor a
/// launcher's.
#[must_use]
pub fn throw_of(class: &WeaponClass, name: Option<&str>) -> f32 {
    match recoil::class_of(class, name) {
        Some(Class::Ppc) => 60.0,
        Some(Class::Gauss) => 75.0,
        Some(Class::Autocannon20) => 65.0,
        Some(Class::Autocannon10) => 45.0,
        Some(Class::LightAutocannon) => 25.0,
        Some(Class::Salvo | Class::HeavySalvo | Class::ArrowIv) | None => 0.0,
    }
}

/// What a shot of `class` adds to its barrel's heat.
#[must_use]
pub fn heat_of(class: &WeaponClass) -> f32 {
    if LAUNCHERS.contains(&class.weapon_type) || !class.heat_per_shot.is_finite() {
        return 0.0;
    }
    (HEAT_A_PPC * class.heat_per_shot / PPC_HEAT).clamp(0.0, MOST_A_SHOT)
}

/// The share of its throw a barrel stands back, `seconds` after its shot: a
/// quarter sine out, held, and a smooth return.
#[must_use]
pub fn slide_at(seconds: f32) -> f32 {
    if !(0.0..HOME_SECONDS).contains(&seconds) {
        0.0
    } else if seconds < KICK_SECONDS {
        (seconds / KICK_SECONDS * std::f32::consts::FRAC_PI_2).sin()
    } else if seconds < HELD_SECONDS {
        1.0
    } else {
        let t = (seconds - HELD_SECONDS) / (HOME_SECONDS - HELD_SECONDS);
        1.0 - t * t * (3.0 - 2.0 * t)
    }
}

/// One barrel's last shot: when, how far it was thrown and stood already,
/// and its heat then.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shot {
    at: i32,
    throw: f32,
    heat: f32,
}

#[allow(clippy::cast_precision_loss)]
fn seconds(from: i32, tick: i32) -> f32 {
    (tick - from) as f32 / TICKS_PER_SECOND
}

impl Shot {
    fn heat(&self, tick: i32) -> f32 {
        let left = self.heat * (-seconds(self.at, tick).max(0.0) / COOLING_SECONDS).exp();
        if left < COLD { 0.0 } else { left }
    }
}

/// **Every barrel that has fired**, by the actor and the barrel's place in
/// its package.
#[derive(Debug, Default)]
pub struct Barrels {
    shots: BTreeMap<(usize, usize), Shot>,
    /// The pool's entries already taken, each with the tick it was fired at.
    taken: BTreeMap<usize, i32>,
    last: Option<i32>,
}

impl Barrels {
    /// **Whether pool entry `entry`, fired at `at`, is new**: once each. The
    /// first look, a loaded mission's, takes what is already in flight as
    /// old.
    pub fn is_new(&mut self, entry: usize, at: i32) -> bool {
        let seen = self.taken.insert(entry, at) == Some(at);
        !seen && self.last.is_some()
    }

    /// The step's entries all looked at, at `tick`; `live` says which are
    /// still in the pool. A clock gone back (a restart) forgets everything.
    pub fn looked(&mut self, tick: i32, live: impl Fn(usize) -> bool) {
        if self.last.is_some_and(|last| tick < last) {
            self.shots.clear();
        }
        self.taken.retain(|&entry, _| live(entry));
        self.last = Some(tick);
        self.shots
            .retain(|_, s| seconds(s.at, tick) < HOME_SECONDS || s.heat(tick) > 0.0);
    }

    /// **Actor `actor`'s barrel `barrel` fired** at `tick`: thrown back by
    /// `throw` units and heated by `heat` over what it still held.
    pub fn fired(&mut self, actor: usize, barrel: usize, tick: i32, throw: f32, heat: f32) {
        let held = self
            .shots
            .get(&(actor, barrel))
            .map_or(0.0, |s| s.heat(tick));
        self.shots.insert(
            (actor, barrel),
            Shot {
                at: tick,
                throw,
                heat: (held + heat).min(1.0),
            },
        );
    }

    /// **How far back barrel `barrel` stands** at `tick`, units, and **how
    /// hot it is**, 0 to 1.
    #[must_use]
    pub fn now(&self, actor: usize, barrel: usize, tick: i32) -> (f32, f32) {
        self.shots.get(&(actor, barrel)).map_or((0.0, 0.0), |s| {
            (s.throw * slide_at(seconds(s.at, tick)), s.heat(tick))
        })
    }
}

/// The lever's strength, read once.
#[must_use]
pub fn strength() -> f32 {
    static STRENGTH: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *STRENGTH.get_or_init(|| recoil::factor_from(LEVER, std::env::var(LEVER).ok().as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::weapon_catalog::{class, index_of};

    fn weapon(name: &str) -> WeaponClass {
        class(index_of(name).expect("a record")).expect("its class")
    }

    #[allow(clippy::cast_possible_truncation)]
    fn ticks(seconds: f32) -> i32 {
        (seconds * TICKS_PER_SECOND).round() as i32
    }

    /// **A barrel goes back at once and is home half a second later** (the
    /// owner's words), never past its throw nor ahead of its place.
    #[test]
    fn a_barrel_is_home_half_a_second_after_its_shot() {
        let mut b = Barrels::default();
        b.fired(3, 1, 1000, 60.0, 0.3);
        assert_eq!(b.now(3, 1, 1000).0, 0.0);
        assert!((b.now(3, 1, 1000 + ticks(0.07)).0 - 60.0).abs() < 1e-3);
        assert!(b.now(3, 1, 1000 + ticks(0.45)).0 < 6.0);
        assert_eq!(b.now(3, 1, 1000 + ticks(0.5)).0, 0.0);
        for t in 0..200 {
            let (slide, _) = b.now(3, 1, 1000 + t);
            assert!((0.0..=60.0).contains(&slide), "{t}: {slide}");
        }
        // The other barrels, and another Mech's, stay where they are.
        assert_eq!(b.now(3, 0, 1010), (0.0, 0.0));
        assert_eq!(b.now(2, 1, 1010), (0.0, 0.0));
    }

    /// **The glow grows with firing that leaves no time to cool, and one
    /// shot's fades**: a Clan ER PPC fired each 2.6 s is hotter at every
    /// shot, never past the most; left alone it goes cold.
    #[test]
    fn repeated_firing_heats_a_barrel_and_a_rest_cools_it() {
        let (heat, cycle) = (heat_of(&weapon("cerPPC")), ticks(2.6));
        assert!((heat - HEAT_A_PPC).abs() < 1e-6);
        let mut b = Barrels::default();
        let mut before = 0.0;
        for n in 0..6 {
            b.fired(0, 0, n * cycle, 60.0, heat);
            let now = b.now(0, 0, n * cycle).1;
            assert!(now > before && now <= 1.0, "shot {n}: {now}");
            before = now;
        }
        assert!(before > 0.8, "{before}");
        let mut one = Barrels::default();
        one.fired(0, 0, 0, 60.0, heat);
        assert!(one.now(0, 0, ticks(4.0)).1 < heat / 2.0);
        assert_eq!(one.now(0, 0, ticks(15.0)).1, 0.0);
    }

    /// **A laser never kicks but warms its barrel, a launcher does
    /// neither**, and the heavier guns kick further.
    #[test]
    fn what_kicks_and_what_heats() {
        assert_eq!(throw_of(&weapon("cerLLAS"), None), 0.0);
        assert!(heat_of(&weapon("cerLLAS")) > 0.0);
        assert_eq!(throw_of(&weapon("cLRM10"), None), 0.0);
        assert_eq!(heat_of(&weapon("cLRM10")), 0.0);
        assert!(throw_of(&weapon("GAUSS"), None) > throw_of(&weapon("cerPPC"), None));
        assert!(throw_of(&weapon("cerPPC"), None) > throw_of(&weapon("AC5"), None));
    }

    /// **Each shot counts once**, however many steps it flies; one already
    /// in flight at the first look is old; a pool entry used again is new;
    /// and a restart forgets.
    #[test]
    fn each_shot_counts_once() {
        let mut b = Barrels::default();
        assert!(!b.is_new(5, 90), "in flight before the first look");
        b.looked(100, |_| true);
        assert!(!b.is_new(5, 90));
        assert!(b.is_new(6, 102));
        b.looked(103, |_| true);
        assert!(!b.is_new(6, 102));
        b.looked(106, |entry| entry != 6);
        assert!(b.is_new(6, 107), "the entry used again");
        b.fired(0, 0, 107, 60.0, 0.3);
        b.looked(108, |_| true);
        assert!(b.now(0, 0, 112).0 > 0.0);
        b.looked(3, |_| true);
        assert_eq!(b.now(0, 0, 112), (0.0, 0.0));
    }
}

//! **Launchers fired together add up** (Enhanced, `RULE` version 101, ADR
//! 0204; round twenty-two, the owner's "Several launchers fired together
//! should actually stack up correctly, not do less than their sum in
//! enhanced mode").
//!
//! **What both original builds do.** The effect spawner (`0x10011EA8`)
//! refuses a fourth live effect of one index within 5 m of the spawn point
//! ([`crate::effects::CROWD_LIMIT`] of [`crate::effects::CROWD_RADIUS`],
//! `0x10012218`), and a slot is taken from the eight or so the world bound
//! to the index (`docs/formats/bwd-effect-bindings.md`). Neither test asks
//! who fired. A missile's impact (effect 3) and a PPC's (effect 6) splash
//! every Mech in reach for the burst's life, so a refused burst is splash
//! that never lands. One launcher's salvo is capped by its own ripple (an
//! LRM 20 places three bursts of twenty), and that cap is what every
//! single-launcher figure in `docs/BALANCE_PROPOSAL_RANGE.md` measures. But
//! launchers fired together share the one crowd: measured under Enhanced
//! (`mercs-session`'s `locked_lrms`, `volleys_of_equal_tonnage`), two LRM 10s
//! fired together did 75.5 a volley in a fight where each alone does 51.0,
//! and five LRM 5s 57.9 where each alone does 25.6.
//!
//! **The departure, Enhanced only.** Under [`SplashCrowd::PerLauncher`] a
//! shot's impact effect is still put to the original's spawner, so **what is
//! drawn, lit and heard is the original's**: the same cards, in the same
//! slots, with the same bursts of debris after them and the same draws from
//! the shared stream. **Its splash is decided per launcher**: the spawn is put
//! to the spawner's two tests again against the splashes of that launcher
//! alone (a fourth of the index within 5 m refused; a slot of the index's it
//! does not already hold, or refused), and where they pass, a splash is
//! placed at the point for the record's life, with the reach of the slot it
//! took, whether or not the card was drawn
//! ([`crate::effects::EffectPool::spawn_from`]). The card, where one was
//! drawn, then splashes nothing itself. So each launcher's salvo splashes
//! exactly as it does fired alone (the same bursts, the same reach, the same
//! order; to the bit where it is the only launcher), and a volley splashes
//! the sum of its launchers'.
//!
//! **Why not the crowd counted per launcher with every burst drawn.** That
//! form adds volleys up only while the index's slots last, and they are few:
//! eight for the missile impact, six for the PPC's. Five LRM 5s fired
//! together want fifteen bursts at once, so the slots would refuse seven of
//! them and the volley would still fall short of its sum. It would also
//! draw more bursts than the original ever drew in one place. Lifting the
//! cap altogether would multiply every salvo's splash (an LRM 20's twenty
//! bursts rather than three) and break every single-launcher figure.
//!
//! **Which spawns it reaches**: a shot's impact, the player's, an AI's,
//! another pilot's, for an effect that splashes and that the crowd test
//! governs: the missile impact 3, the PPC's 6 and the torpedo's 34 (and
//! the damaging records no weapon selects). Not the Arrow IV's 35 or the
//! cNUKE's 22, which the crowd test already passes
//! ([`crate::effects::CROWD_EXEMPT_FLAG`]); not a flamer's fire (exempt too,
//! and set on the Mech it struck); not a muzzle flash or a ballistic burst,
//! which splash nothing; not a death or a wreck's fire, which no launcher
//! fires. [`SplashCrowd::Shared`] is both builds' (Classic, every
//! recording made before `RULE` version 101, `MERCS_SPLASH_CROWD=shared`).

/// Whose bursts the spawner's crowd counts for the splash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplashCrowd {
    /// **Both original builds'**: one crowd of every live burst of an
    /// index, whoever fired it; a refused burst never splashes.
    #[default]
    Shared,
    /// **Enhanced's**: each launcher's splash as if it fired alone; the
    /// drawn picture stays the original's.
    PerLauncher,
}

/// **A launcher**: the actor whose shot it was (the shot's source, its
/// world handle) and the weapon slot on that actor it left from
/// ([`crate::mech::FiredShot::slot`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Launcher {
    pub source: u32,
    pub slot: u16,
}

//! The animated sky channel's scroll offset, accumulated per frame.
//!
//! **The only piece of `SKYGND.PAR` that is runtime state rather than a
//! constant.** The mission authors two rates, `mercs_formats::skygnd` converts
//! them to per-tick quantities on the original's `181.0` divisor, and this adds
//! them up.
//!
//! # Where the original keeps it, which is not where a reader would look
//!
//! At the top of the **ground quad's** per-frame driver, `0x100555CD`–
//! `0x10055647` — before anything about the ground is touched, and nowhere near
//! the sky. It turned up while the floor was being built, which is the only
//! reason it is written down at all. The sky's scroll is authored in
//! `SKYGND.PAR`, accumulated in the ground path, and consumed in the model
//! normaliser; three files, and no one of them names the other two.
//!
//! ```text
//! scroll_u = scroll_u + f32(frame_delta_ticks) * rate_u      /* 0x100555CD */
//! scroll_v = scroll_v + f32(frame_delta_ticks) * rate_v      /* 0x100555E5 */
//! if scroll_u > 1.0: scroll_u = scroll_u - 1.0               /* 0x100555FD */
//! if scroll_v > 1.0: scroll_v = scroll_v - 1.0               /* 0x10055622 */
//! ```
//!
//! # The wrap is a subtract and not a modulus
//!
//! Reproduced strictly, because the two differ on a frame long enough to run the
//! offset more than a whole tile past the wrap: a modulus brings it back inside
//! `0..1` and this brings it back by exactly one. At the shipped rates that
//! needs a frame of thousands of ticks, so nothing real reaches it — but a
//! reimplementation that tidies it into `fract()` has changed the behaviour of a
//! stalled or paused frame, and the tidy version is not the one that was read.
//!
//! The comparison is strict — `>`, not `>=` — which is `0x10055603`'s
//! `fcomp`/`test ah, 0x41` reading equal as "do not subtract".

use mercs_formats::skygnd::MissionParameters;

/// Whether a textured backdrop face is rejected before device submission.
///
/// The 16-bit class 5/6/7 submitter returns on a failed image lookup at
/// 0x1000114C-0x10001160; its caller has no flat-colour fallback. Authored
/// untextured classes remain distinct. Scope here is the backdrop (owner D12).
#[must_use]
pub fn missing_backdrop_image(surface_word: u16, image_bound: bool) -> bool {
    matches!(surface_word >> 12, 5..=7) && !image_bound
}

/// The value the scroll wraps at, and the amount one wrap subtracts.
///
/// `0x1008821C`. The offsets live in normalised texture space, so one is one
/// whole repeat of the image.
pub const WRAP: f32 = 1.0;

/// A mission's scroll rates and how far they have run.
///
/// **Zero rates for a mission that authors none**, which 16 of the 94 shipped
/// records are, and for a scene the file does not key. That is the original's
/// answer too: the rate globals are `.bss` and the compiled fallback divides
/// them without writing them, so an unauthored sky simply does not move.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SkyScroll {
    /// Per tick, already divided by `mercs_formats::skygnd::SCROLL_RATE_DIVISOR`.
    rates: [f32; 2],
    offsets: [f32; 2],
}

impl SkyScroll {
    /// The accumulator for a mission's record, or a still sky for none.
    #[must_use]
    pub fn from_record(record: Option<&MissionParameters>) -> Self {
        Self {
            rates: record
                .and_then(MissionParameters::scroll_per_tick)
                .unwrap_or([0.0, 0.0]),
            offsets: [0.0, 0.0],
        }
    }

    /// The rates this is running at, per tick.
    #[must_use]
    pub fn rates(&self) -> [f32; 2] {
        self.rates
    }

    /// Whether this sky moves at all.
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.rates == [0.0, 0.0]
    }

    /// Advance by one frame's worth of ticks.
    ///
    /// **Called once a frame with the whole delta, not once per tick**, because
    /// that is the shape the wrap is written for: one add and at most one
    /// subtract. Advancing tick by tick would wrap more often and drift from the
    /// original on exactly the long frames the wrap's strictness is about.
    pub fn advance(&mut self, ticks: u32) {
        let delta = ticks as f32;
        for (offset, rate) in self.offsets.iter_mut().zip(self.rates) {
            *offset += delta * rate;
            if *offset > WRAP {
                *offset -= WRAP;
            }
        }
    }

    /// How far the sky has scrolled, in image repeats.
    #[must_use]
    pub fn offsets(&self) -> [f32; 2] {
        self.offsets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_textures_are_not_authored_flat_faces() {
        for class in 0..16 {
            for channel in [0, 0x7C, 0x7D, 0x8C, 0xFF] {
                let word = (class << 12) | channel;
                assert_eq!(
                    missing_backdrop_image(word, false),
                    (5..=7).contains(&class)
                );
                assert!(!missing_backdrop_image(word, true));
            }
        }
    }

    fn running(rate: f32) -> SkyScroll {
        SkyScroll {
            rates: [rate, rate * 2.0],
            offsets: [0.0, 0.0],
        }
    }

    /// The two axes advance at their own rates and independently.
    #[test]
    fn each_axis_advances_at_its_own_rate() {
        let mut scroll = running(0.01);
        scroll.advance(10);
        let [u, v] = scroll.offsets();
        assert!((u - 0.1).abs() < 1e-6, "u {u}");
        assert!((v - 0.2).abs() < 1e-6, "v {v}");
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_advance_fixture_holds() {
        // the_wrap_subtracts_one_and_does_not_take_a_remainder
        // **The wrap subtracts one rather than taking a remainder**, and the
        // difference shows on a frame long enough to run past the wrap twice. A
        // `fract()` would give `0.5`; the original gives `1.5`.
        {
            let mut scroll = SkyScroll {
                rates: [2.5, 0.0],
                offsets: [0.0, 0.0],
            };
            scroll.advance(1);
            assert_eq!(
                scroll.offsets()[0],
                1.5,
                "the_wrap_subtracts_one_and_does_not_take_a_remainder"
            );
        }
        // an_offset_exactly_at_the_wrap_is_not_subtracted
        // And the comparison is strict, so landing exactly on the wrap stays there.
        {
            let mut scroll = SkyScroll {
                rates: [1.0, 0.0],
                offsets: [0.0, 0.0],
            };
            scroll.advance(1);
            assert_eq!(
                scroll.offsets()[0],
                1.0,
                "an_offset_exactly_at_the_wrap_is_not_subtracted"
            );
        }
    }

    /// Advancing repeatedly keeps the offset bounded, which is the point of the
    /// wrap: nothing here may drift off into a magnitude that loses precision.
    #[test]
    fn a_long_run_stays_bounded() {
        let mut scroll = running(0.05);
        for _ in 0..10_000 {
            scroll.advance(3);
        }
        for offset in scroll.offsets() {
            assert!(
                (0.0..=WRAP).contains(&offset),
                "offset {offset} left the unit interval"
            );
        }
    }

    /// A mission that authors no rate has a still sky, and says so.
    #[test]
    fn a_mission_with_no_authored_rate_does_not_move() {
        let mut scroll = SkyScroll::from_record(None);
        assert!(scroll.is_still());
        scroll.advance(1_000);
        assert_eq!(scroll.offsets(), [0.0, 0.0]);
    }

    /// And one that does takes the per-tick rates, divisor already applied.
    #[test]
    fn an_authored_rate_arrives_per_tick() {
        let parsed = mercs_formats::skygnd::parse(b"mission=bet1 skyAnim=.01,.05\n");
        let scroll = SkyScroll::from_record(parsed.get("bet1"));
        assert!(!scroll.is_still());
        let [u, v] = scroll.rates();
        assert!((u - 0.01 / 181.0).abs() < 1e-9, "u {u}");
        assert!((v - 0.05 / 181.0).abs() < 1e-9, "v {v}");
    }
}

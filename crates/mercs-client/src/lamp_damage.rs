//! **The cockpit's panels as the Mech is hurt** (the owner's, 2026-10-02;
//! `docs/PLAN_ENHANCED_HUD.md`, after E6's four stages). The original
//! changes no cockpit lamp for damage in either build
//! (`docs/behavior/damage-resolution.md`, *What the player sees of a
//! blow*), so this is this project's, as the owner accepted it:
//!
//! - **Lasting, with the displays' wear** (stage 4's share of the
//!   structure gone, worn from a quarter to fully at three quarters): one
//!   panel dead from half worn and two when fully worn, and one to three
//!   others flickering, each now and then dropping out for a moment, more
//!   often as the wear grows.
//! - **A blow stutters them** with the displays' own shake
//!   (`cockpit_instruments::shaken`), so they jolt together and settle in
//!   the same second and a half.
//!
//! **The panels** are the lamps the game lights: the annunciators, the
//! stack's lamps, the keypad's keys, the stick's and the throttle's; not
//! the displays, which have their own wear, nor the gauges' segments.
//! Under less flashing (E8) nothing flickers or stutters: a flickering
//! panel and a blow only dim.

/// A panel dead from this wear, and a second at full wear.
const ONE_DEAD: f32 = 0.5;
const TWO_DEAD: f32 = 1.0;
/// The most panels flickering at once, at full wear; one just worn.
const MOST_FLICKERING: f32 = 3.0;
/// The time between a flickering panel's drop-outs, seconds on average,
/// just worn and fully worn; each drawn between half and one and a half of
/// it.
const FLICKER_INTERVAL_SECONDS: [f32; 2] = [3.0, 1.0];
/// A drop-out: the panel's light at a level in this range, for this long;
/// and the chance it comes back for a second, a stutter of two.
const DROP_LEVEL: [f32; 2] = [0.0, 0.3];
const DROP_SECONDS: [f32; 2] = [0.04, 0.16];
const SECOND_DROP_CHANCE: f32 = 0.4;
const SECOND_DROP_AFTER_SECONDS: [f32; 2] = [0.05, 0.12];
/// A blow's stutter: each frame a panel drops with this share of the
/// displays' shake as its chance, to a level in [`DROP_LEVEL`].
const STUTTER_SHARE: f32 = 0.5;
/// Under less flashing a flickering panel holds at this level, and a
/// blow dims every panel by this share of the shake.
const CALM_FLICKER_LEVEL: f32 = 0.6;
const CALM_STUTTER_DIM: f32 = 0.4;

/// **Whether a channel is a panel**, by its name: not a display and not a
/// gauge's segment or screen; nor the Clan band's light bar, the master
/// warning (`crate::clan_pages::BAR_CHANNEL`), which neither dies nor
/// flickers with the wear; nor the Clan cockpit's screens, which the kit
/// names for their piece, not as displays (the band's `dash_*/band`, the
/// displays' over the window `over_*/overhead` and the standby's
/// `standby/standby`): a whole screen would otherwise die or
/// flicker as a lamp (found 2026-11-01).
#[must_use]
pub fn is_panel(name: &str) -> bool {
    !name.contains("display")
        && !name.contains("gauge")
        && name != crate::clan_pages::BAR_CHANNEL
        && !name.ends_with("/band")
        && !name.ends_with("/overhead")
        && name != "standby/standby"
}

/// How many panels are dead at `wear` (`0` to `1`).
#[must_use]
pub fn dead_panels(wear: f32) -> usize {
    if wear >= TWO_DEAD {
        2
    } else if wear >= ONE_DEAD {
        1
    } else {
        0
    }
}

/// How many panels flicker at `wear`: none unworn, one just worn, up to
/// [`MOST_FLICKERING`].
#[must_use]
pub fn flickering_panels(wear: f32) -> usize {
    if wear <= 0.0 {
        0
    } else {
        (wear * MOST_FLICKERING).ceil() as usize
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Flicker {
    /// Whether its first drop-out is drawn.
    started: bool,
    /// Seconds to the next drop-out.
    next: f32,
    /// Seconds left of the one showing.
    left: f32,
    /// Its level.
    level: f32,
}

/// **The panels' damage**: which are dead and which flicker (an order drawn
/// once, the first time the Mech is worn, so the same panels stay dead),
/// and each flickering one's drop-outs on a shared stream.
#[derive(Debug, Clone, PartialEq)]
pub struct LampDamage {
    panels: Vec<usize>,
    order: Option<Vec<usize>>,
    flickers: Vec<Flicker>,
    state: u32,
}

impl LampDamage {
    /// Over these channels, on a stream seeded by `seed`.
    #[must_use]
    pub fn new(panels: Vec<usize>, seed: u32) -> Self {
        Self {
            panels,
            order: None,
            flickers: Vec::new(),
            state: seed | 1,
        }
    }

    /// A draw between the two, xorshift.
    fn between(&mut self, [low, high]: [f32; 2]) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        low + (high - low) * (x as f32 / u32::MAX as f32)
    }

    /// **The panels on `channels`, `elapsed` seconds on**, at `wear` (the
    /// displays', `0` to `1`) with the displays' `shaking` (`0` to `1`).
    /// `held` keeps every flickering panel dropped out, for a render, where
    /// no time passes.
    pub fn apply(
        &mut self,
        channels: &mut [[f32; 4]],
        wear: f32,
        shaking: f32,
        elapsed: f32,
        less_flashing: bool,
        held: bool,
    ) {
        if wear > 0.0 && self.order.is_none() {
            let mut order = self.panels.clone();
            for i in (1..order.len()).rev() {
                let j = (self.between([0.0, 1.0]) * (i + 1) as f32) as usize;
                order.swap(i, j.min(i));
            }
            self.order = Some(order);
        }
        let order = self.order.clone().unwrap_or_default();
        let dead = dead_panels(wear).min(order.len());
        let flickering = flickering_panels(wear).min(order.len() - dead);
        self.flickers.resize(flickering, Flicker::default());
        let mean = FLICKER_INTERVAL_SECONDS[0]
            + (FLICKER_INTERVAL_SECONDS[1] - FLICKER_INTERVAL_SECONDS[0]) * wear.min(1.0);
        let dim = |channel: &mut [f32; 4], by: f32| channel[3] *= by;
        for (k, &channel) in order.iter().enumerate() {
            let Some(light) = channels.get_mut(channel) else {
                continue;
            };
            if k < dead {
                light[3] = 0.0;
                continue;
            }
            let Some(index) = k.checked_sub(dead).filter(|&i| i < flickering) else {
                continue;
            };
            if held {
                dim(light, DROP_LEVEL[1] * 0.5);
                continue;
            }
            if less_flashing {
                dim(light, CALM_FLICKER_LEVEL);
                continue;
            }
            let mut flicker = self.flickers[index];
            if !flicker.started {
                // Its first: within one interval.
                flicker.started = true;
                flicker.next = self.between([0.0, mean]);
            }
            flicker.next -= elapsed;
            flicker.left -= elapsed;
            if flicker.next <= 0.0 {
                flicker.level = self.between(DROP_LEVEL);
                flicker.left = self.between(DROP_SECONDS);
                flicker.next = if self.between([0.0, 1.0]) < SECOND_DROP_CHANCE {
                    flicker.left + self.between(SECOND_DROP_AFTER_SECONDS)
                } else {
                    self.between([0.5 * mean, 1.5 * mean])
                };
            }
            if flicker.left > 0.0 {
                dim(light, flicker.level);
            }
            self.flickers[index] = flicker;
        }
        // **A blow's stutter**, every panel still lit.
        if shaking > 0.0 {
            for channel in self.panels.clone() {
                let Some(light) = channels.get_mut(channel) else {
                    continue;
                };
                if light[3] <= 0.0 {
                    continue;
                }
                if less_flashing {
                    dim(light, 1.0 - CALM_STUTTER_DIM * shaking.min(1.0));
                } else if self.between([0.0, 1.0]) < STUTTER_SHARE * shaking.min(1.0) {
                    let level = self.between(DROP_LEVEL);
                    dim(light, level);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIT: [f32; 4] = [-1.0, -1.0, -1.0, 1.0];

    fn panels(n: usize) -> LampDamage {
        LampDamage::new((1..=n).collect(), 0x1234)
    }

    /// **The panels are the lamps**: not the displays, not the gauges.
    #[test]
    fn the_displays_and_the_gauges_are_not_panels() {
        assert!(is_panel("dash/annunciator_0"));
        assert!(is_panel("keypad/key_04"));
        assert!(is_panel("stick/stick_ready"));
        assert!(!is_panel("dash_centre/display_large"));
        assert!(!is_panel("heat/gauge_arc_3"));
        assert!(!is_panel("speed/gauge"));
        assert!(!is_panel(crate::clan_pages::BAR_CHANNEL));
        // The Clan cockpit's screens are not lamps; its stack's legends are.
        for screen in [
            "dash_centre/band",
            "dash_left/band",
            "dash_right/band",
            "standby/standby",
        ] {
            assert!(!is_panel(screen), "{screen}");
        }
        assert!(is_panel("stack/stack_0"));
    }

    /// **Unworn and unshaken, nothing changes**; worn, the same panels stay
    /// dead frame after frame: one from half worn, two fully worn.
    #[test]
    fn the_dead_panels_follow_the_wear_and_stay_the_same() {
        let mut damage = panels(20);
        let mut channels = vec![LIT; 21];
        damage.apply(&mut channels, 0.0, 0.0, 0.016, false, false);
        assert!(channels.iter().all(|c| *c == LIT), "unworn");
        let dead = |channels: &[[f32; 4]]| -> Vec<usize> {
            (0..channels.len())
                .filter(|&c| channels[c][3] == 0.0)
                .collect()
        };
        let mut before: Vec<usize> = Vec::new();
        for wear in [0.3, 0.5, 0.5, 1.0] {
            let mut channels = vec![LIT; 21];
            damage.apply(&mut channels, wear, 0.0, 0.016, true, false);
            let now = dead(&channels);
            assert_eq!(now.len(), dead_panels(wear), "at {wear}");
            assert!(
                before.iter().all(|c| now.contains(c)),
                "the dead stay dead: {before:?} then {now:?}"
            );
            before = now;
        }
    }

    /// **A flickering panel is lit most of the time**: over a simulated
    /// minute at full wear, three panels each drop out now and then and
    /// are lit more than four fifths of it; just worn, one drops out less
    /// often. And under less flashing none drops out at all.
    #[test]
    fn a_flickering_panel_drops_out_now_and_then() {
        let minute = |wear: f32, less: bool| {
            let mut damage = panels(20);
            let (mut frames, mut out, mut drops) = (0, vec![0u32; 21], 0);
            let mut was = [false; 21];
            for _ in 0..3_600 {
                let mut channels = vec![LIT; 21];
                damage.apply(&mut channels, wear, 0.0, 1.0 / 60.0, less, false);
                frames += 1;
                for c in 0..21 {
                    let dropped = channels[c][3] > 0.0 && channels[c][3] < 1.0;
                    if dropped {
                        out[c] += 1;
                        if !was[c] {
                            drops += 1;
                        }
                    }
                    was[c] = dropped;
                }
            }
            let flickering = out.iter().filter(|&&n| n > 0).count();
            let worst = *out.iter().max().unwrap() as f32 / frames as f32;
            (flickering, worst, drops)
        };
        let (flickering, worst, drops) = minute(1.0, false);
        assert_eq!(flickering, 3);
        assert!(worst < 0.2, "lit most of the time: out {worst}");
        assert!((60..=400).contains(&drops), "{drops} drop-outs a minute");
        let (one, _, few) = minute(0.1, false);
        assert_eq!(one, 1);
        assert!(few < drops / 3, "{few} just worn against {drops}");
        let (calm, worst, _) = minute(1.0, true);
        assert_eq!(calm, 3, "dimmed");
        assert_eq!(worst, 1.0, "held dim, never flickering");
    }

    /// **A blow stutters the panels with the displays' shake**: some drop
    /// in a frame of a full shake, none without one; under less flashing
    /// all dim alike.
    #[test]
    fn a_blow_stutters_the_panels_with_the_shake() {
        let mut damage = panels(40);
        let mut channels = vec![LIT; 41];
        damage.apply(&mut channels, 0.0, 1.0, 0.016, false, false);
        let dropped = channels.iter().filter(|c| c[3] < 1.0).count();
        assert!((5..=35).contains(&dropped), "{dropped} of 40 dropped");
        let mut channels = vec![LIT; 41];
        damage.apply(&mut channels, 0.0, 1.0, 0.016, true, false);
        assert!(channels[1..].iter().all(|c| (c[3] - 0.6).abs() < 1e-6));
        assert_eq!(channels[0], LIT, "a channel not a panel");
    }
}

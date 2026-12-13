//! Loading a chassis's walk cycle, and playing it for one actor.
//!
//! This is the join between the three pieces that already exist and did not talk
//! to each other: [`mercs_formats::anim`] reads the resource and its bindings,
//! [`mercs_sim::animation`] plays a track, and [`crate::pose`] turns the result
//! into geometry that moves. See `docs/behavior/animation.md`.

use mercs_formats::anim::{self, ChannelKind};
use mercs_formats::{bwd, prj_directory};
use mercs_sim::animation::{self as evaluator, GaitLink, Key, TrackPlayer};
use mercs_sim::movement::{self, Gait, GaitRate};

use crate::chassis_model::ChassisModel;
use crate::pose::{Channel, Pose};

/// One bound track: a channel, the node it drives, and its samples.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundTrack {
    /// The **authored** node instance key the binding names.
    pub node_key: i32,
    /// What this channel drives, or `None` for a kind the original does not
    /// dispatch. A track with no kind is played but moves nothing.
    pub kind: Option<ChannelKind>,
    /// The track's per-key deltas, exactly as stored.
    pub samples: Vec<i32>,
    /// Whether this track drives the gait state machine. Exactly one per model.
    pub primary: bool,
}

/// A chassis's walk cycle, resolved and ready to play.
#[derive(Debug, Clone, PartialEq)]
pub struct ChassisAnimation {
    /// The shared key timeline.
    pub keys: Vec<Key>,
    /// One entry per binding, in binding order — which is track order.
    pub tracks: Vec<BoundTrack>,
    /// The authored keyframe period, before the gait rate scales it.
    pub period: i32,
}

/// Load a chassis's animation: its `ANIM` chunk, its bindings, and the resource
/// they name.
///
/// **Resolves by resource id, never by the symbol that looks like the chassis
/// name.** 112 models bind only 28 resources, and five resources carry the name
/// of a chassis that ships and animates with a different one — `TIMBRWLF` binds
/// `maddanim`. See `docs/formats/anim.md`.
///
/// Returns `None` when the model carries no animation, which is ordinary: 16
/// models have model states and no `ANIM` binding at all.
/// The chassis's footstep sound: the `SNDS` resource its `ASND` chunk names,
/// which the walk cycle's footstep key plays at the actor (`0x10028BE3`,
/// gated on the actor's `+0x90` the loader fills at `0x100711C5`). `None`
/// for a chassis that authors none, which is every one but the 67 actors.
/// See `docs/formats/bwd-audio-records.md`.
#[must_use]
pub fn step_sound(archive: &[u8], chassis_resource: &str) -> Option<i32> {
    let bwd_group = prj_directory::parse_group(archive, "BWD").ok()?;
    let symbol = bwd_group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(chassis_resource))?;
    let entry = bwd_group
        .resources
        .iter()
        .find(|r| r.id == symbol.resource_id)?;
    let content = prj_directory::resource_content(archive, entry).ok()?;
    let file = bwd::parse(content).ok()?;
    file.chunks.iter().find_map(|chunk| {
        if chunk.tag != "ASND" {
            return None;
        }
        let start = usize::try_from(chunk.offset).ok()? + 8;
        let payload = content.get(start..start + 2)?;
        let id = i16::from_le_bytes([payload[0], payload[1]]);
        (id > 0).then_some(i32::from(id))
    })
}

#[must_use]
pub fn animation(archive: &[u8], chassis_resource: &str) -> Option<ChassisAnimation> {
    let bwd_group = prj_directory::parse_group(archive, "BWD").ok()?;
    let anim_group = prj_directory::parse_group(archive, "ANIM").ok()?;

    let symbol = bwd_group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(chassis_resource))?;
    let entry = bwd_group
        .resources
        .iter()
        .find(|r| r.id == symbol.resource_id)?;
    let content = prj_directory::resource_content(archive, entry).ok()?;
    let file = bwd::parse(content).ok()?;

    let mut reference = None;
    let mut bindings = Vec::new();
    for chunk in &file.chunks {
        let start = usize::try_from(chunk.offset).ok()? + 8;
        let end = start.checked_add(usize::try_from(chunk.size).ok()?.checked_sub(8)?)?;
        let Some(payload) = content.get(start..end) else {
            continue;
        };
        match chunk.tag.as_str() {
            "ANIM" => reference = anim::parse_reference(payload).ok(),
            // Only task type 3 is an animation binding; the filter is structural
            // in `animation_binding`, and this is the reason it needs to be.
            "TSK\u{0}" => {
                if let Some(binding) = anim::parse_task(payload)
                    .ok()
                    .and_then(|task| task.animation_binding())
                {
                    bindings.push(binding);
                }
            }
            _ => {}
        }
    }

    let reference = reference?;
    if bindings.is_empty() {
        return None;
    }
    let bound = anim_group
        .resources
        .iter()
        .find(|r| i32::from(r.id) == i32::from(reference.id))?;
    let resource = anim::parse(prj_directory::resource_content(archive, bound).ok()?).ok()?;

    let keys = resource
        .keys
        .iter()
        .map(|key| Key {
            flags: key.flags,
            states: key.bytes,
        })
        .collect();

    let period = bindings[0].period;
    let tracks = bindings
        .iter()
        .map(|binding| {
            let track = usize::try_from(binding.track)
                .ok()
                .and_then(|index| resource.tracks.get(index));
            BoundTrack {
                node_key: binding.node_key,
                kind: track.and_then(|track| track.kind),
                samples: track.map(|track| track.samples.clone()).unwrap_or_default(),
                primary: binding.is_primary(),
            }
        })
        .collect();

    Some(ChassisAnimation {
        keys,
        tracks,
        period,
    })
}

/// One actor's playback: a player per track, and the gait they share.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorAnimation {
    players: Vec<TrackPlayer>,
    /// Each track's accumulated channel value, in raw sample units.
    values: Vec<f32>,
    gait: GaitLink,
    rate: GaitRate,
    started: bool,
    /// The primary track's key on the last advance, so a footstep counts
    /// once, on the key it sits on: the original raises `actor->[0x80]`
    /// bit 3 at the key boundary and its reader clears it after playing.
    last_primary_key: i32,
    /// Footsteps raised since the caller last took them.
    footsteps: u32,
}

impl ActorAnimation {
    /// Seat a fresh actor **stopped**, every track in step.
    ///
    /// **A Mech that spawns standing still must not be walking.** Seating a new
    /// actor at the walk segment's `TARGET` made one march on the spot for the
    /// five seconds its segment takes to run out — reported from a cold start on
    /// a `WARHAWK`, which settled only once the throttle had been touched and
    /// released.
    ///
    /// So a fresh actor holds at [`evaluator::NO_KEY`] with its channels at
    /// zero, which draws the chassis in its authored stance, and the revive in
    /// [`Self::advance`] seats it at the walk `TARGET` the moment the selector
    /// asks for a gait. **The entry chain is still played** — the seat when
    /// walking begins is unchanged, and that is the part an earlier experiment
    /// broke by moving it to the loop head.
    ///
    /// **The original does the same, read 2026-09-18.** Its constructor
    /// seats every track at key `-1` and the gait at `-1` (`0x1000D487`,
    /// `0x1000D4C0`). No track pays out until `actor->[0x80]` bit 0 is set
    /// (`0x1000D674`), and the primary sets it only once a gait is asked for
    /// or reached (`0x1000DD80`–`0x1000DDBF`).
    #[must_use]
    pub fn new(animation: &ChassisAnimation) -> Self {
        let players = animation
            .tracks
            .iter()
            .map(|track| TrackPlayer {
                key: evaluator::NO_KEY,
                primary: track.primary,
                ..TrackPlayer::default()
            })
            .collect();
        Self {
            players,
            values: vec![0.0; animation.tracks.len()],
            gait: GaitLink {
                current: evaluator::STATE_NONE,
                requested: evaluator::STATE_NONE,
            },
            rate: GaitRate::Normal,
            started: false,
            last_primary_key: evaluator::NO_KEY,
            footsteps: 0,
        }
    }

    /// The footsteps the primary track raised since the last call: one per
    /// footstep key entered. The caller plays the chassis's `ASND` for each.
    pub fn take_footsteps(&mut self) -> u32 {
        std::mem::take(&mut self.footsteps)
    }

    /// The gait the cycle has actually reached — `actor->[0x84]`.
    ///
    /// **This is what the drive should gate reverse on**, not the command: the
    /// original halves and negates only once this reads `Reverse`, which is the
    /// whole of the measured reverse delay.
    #[must_use]
    pub fn current_gait(&self) -> i8 {
        self.gait.current
    }

    /// Advance every track to `now`.
    ///
    /// `forward_speed` is the normalized throttle ramp's current **on the
    /// original's scale**, neutral `1/64` plus up to `1/64` — this project's
    /// `0..=1` ramp goes through [`movement::classic_gait_throttle`] first — and
    /// `reverse_requested` the pilot command block's `+0x30`; together they are
    /// what [`movement::classic_select_gait`] needs.
    pub fn advance(
        &mut self,
        animation: &ChassisAnimation,
        now: i32,
        forward_speed: f32,
        reverse_requested: bool,
    ) {
        let current = match self.gait.current {
            -1 => Gait::Idle,
            1 => Gait::Run,
            2 => Gait::Reverse,
            _ => Gait::Walk,
        };
        let selection = movement::classic_select_gait(forward_speed, current, reverse_requested);
        self.gait.requested = selection.gait as i8;
        self.rate = selection.rate;

        // Seat the players on the first advance so they do not see the whole
        // mission's ticks as one enormous frame.
        if !self.started {
            self.started = true;
            for player in &mut self.players {
                player.last_tick = now;
            }
            return;
        }

        let keyframe_ticks = movement::classic_keyframe_period(self.rate, animation.period);

        // **Every track decides against the same gait, the one this tick opened
        // with.** The tracks share one key array and are meant to move through
        // it in lockstep, and the state machine's jumps are decided from
        // `gait.current` — the JCHG test compares it against the request, and
        // the transition search matches a `FROM` key's `b7` against it. The
        // primary track runs first and *writes* `gait.current`, so evaluating
        // the rest against the live value showed them a state that had already
        // moved: their JCHG could no longer fire and their transition search
        // hunted for the state being entered instead of the one being left.
        //
        // **The limbs then played a different segment from the state machine.**
        // Reversing and coming back to forward left a Timber Wolf's geometry
        // running the reverse segment while the gait said walk, and it never
        // settled — all 3,249 toggle timings failed. Snapshotting is what keeps
        // the array shared in fact as well as in principle.
        let entry = self.gait;
        let mut primary_gait = self.gait;
        for (index, track) in animation.tracks.iter().enumerate() {
            let Some(player) = self.players.get_mut(index) else {
                continue;
            };
            let mut gait = entry;
            if player.key == evaluator::NO_KEY {
                // **The cycle ran to an END, and a stop is allowed to stay
                // stopped.** `0x1000D828` sets `actor->[0x84] = 0` when it
                // revives a player, and that is reproduced — but reviving
                // *unconditionally* makes a halted Mech replay its whole walk
                // segment forever, entry chain and wind-down included, which is
                // what the owner saw as "a walk cycle at a stop".
                //
                // The evaluator has already settled the question: on reaching
                // [`evaluator::NO_KEY`] with nothing requested it writes
                // `gait.current = STATE_NONE`, because state `-1` has no
                // segment — it *is* the stop. Reviving over the top of that
                // contradicts it. So the revive is gated on the selector
                // actually asking for a gait.
                if entry.requested == evaluator::STATE_NONE {
                    gait.current = evaluator::STATE_NONE;
                } else {
                    *player = evaluator::start_at_state(
                        &animation.keys,
                        &track.samples,
                        0,
                        track.primary,
                    );
                    player.last_tick = now;
                    gait.current = 0;
                }
                if track.primary {
                    primary_gait = gait;
                }
                continue;
            }
            let tick = evaluator::advance(
                player,
                now,
                &animation.keys,
                &track.samples,
                keyframe_ticks,
                &mut gait,
            );
            // **Only the primary track writes the gait.** That is the recovered
            // rule — the others are pure geometry — and the revive above used to
            // break it, letting a secondary track that had run out stamp
            // `current = 0` over a state machine sitting in the reverse segment.
            if track.primary {
                primary_gait = gait;
                // The footstep, once per key it sits on.
                if player.key != self.last_primary_key {
                    self.last_primary_key = player.key;
                    if tick.events.footstep {
                        self.footsteps += 1;
                    }
                }
            }
            if let Some(value) = self.values.get_mut(index) {
                *value += tick.delta;
            }
        }
        self.gait = primary_gait;
    }

    /// Each track's accumulated value, in raw sample units. For diagnostics.
    #[must_use]
    pub fn channel_values(&self) -> &[f32] {
        &self.values
    }

    /// The key index the primary track is playing — `+0x24` on the task that
    /// drives the state machine — or [`evaluator::NO_KEY`].
    ///
    /// **Which key an actor is on is the only way to tell one gait's segment
    /// from another's**, because the three segments share one key array and the
    /// gait field alone does not say whether the cycle has actually reached the
    /// segment it was asked for. For diagnostics.
    #[must_use]
    pub fn primary_key(&self) -> i32 {
        self.players
            .iter()
            .find(|player| player.primary)
            .map_or(evaluator::NO_KEY, |player| player.key)
    }

    /// The gait the selector is asking for — `actor->[0x88]`. For diagnostics.
    #[must_use]
    pub fn requested_gait(&self) -> i8 {
        self.gait.requested
    }

    /// The pose this actor's channels describe, with the pilot's torso
    /// articulation composed on top.
    ///
    /// `pitch` and `yaw` are [`mercs_sim::movement::classic_torso_articulation`]'s
    /// output. See [`crate::pose::torso_channels`], which owns both signs.
    #[must_use]
    pub fn pose_articulated(
        &self,
        model: &ChassisModel,
        animation: &ChassisAnimation,
        pitch_degrees: f32,
        yaw_degrees: f32,
    ) -> Pose {
        self.pose_with(
            model,
            animation,
            crate::pose::torso_channels(model, pitch_degrees, yaw_degrees),
        )
    }

    /// The pose this actor's channels describe, with `extra` composed on top:
    /// a torso articulation built for a chassis that is not a Mech, say
    /// [`crate::pose::mount_torso_channels`].
    #[must_use]
    pub fn pose_with(
        &self,
        model: &ChassisModel,
        animation: &ChassisAnimation,
        extra: Vec<Channel>,
    ) -> Pose {
        let mut channels = self.channels(animation);
        channels.extend(extra);
        crate::pose::compose(model, &channels)
    }

    /// The walk cycle's own channels, scaled: what [`Self::pose`] composes,
    /// for a caller that composes them about other pivots
    /// ([`crate::pose::compose_about`]).
    #[must_use]
    pub fn channels(&self, animation: &ChassisAnimation) -> Vec<Channel> {
        animation
            .tracks
            .iter()
            .zip(&self.values)
            .filter_map(|(track, &value)| {
                let kind = track.kind?;
                // The evaluator works in raw sample units; the `2^-16` scale on
                // a rotation channel belongs to the reader, and this is where it
                // is applied. Without it a leg turns by sixty-five thousand
                // degrees a key.
                let scaled = if kind.is_rotation() {
                    value * anim::ROTATION_SCALE
                } else {
                    value
                };
                Some(Channel {
                    node_key: track.node_key,
                    kind,
                    value: scaled,
                })
            })
            .collect()
    }

    /// The pose this actor's channels currently describe.
    #[must_use]
    pub fn pose(&self, model: &ChassisModel, animation: &ChassisAnimation) -> Pose {
        crate::pose::compose(model, &self.channels(animation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn animation_of(period: i32) -> ChassisAnimation {
        // Two tracks on one node, one primary, over a minimal three-key loop.
        let keys = vec![
            Key {
                flags: evaluator::TARGET | evaluator::LOOP_START,
                states: [0, -1, -1, -1],
            },
            Key {
                flags: 0,
                states: [-1; 4],
            },
            Key {
                flags: evaluator::LOOP_CONDITIONAL,
                states: [0, -1, -1, -1],
            },
        ];
        ChassisAnimation {
            keys,
            tracks: vec![
                BoundTrack {
                    node_key: 1,
                    kind: Some(ChannelKind::Rotate(mercs_formats::anim::Axis::X)),
                    samples: vec![65_536, -65_536, 0],
                    primary: true,
                },
                BoundTrack {
                    node_key: 4,
                    kind: None,
                    samples: vec![0, 0, 0],
                    primary: false,
                },
            ],
            period,
        }
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_animation_of_fixture_holds() {
        // the_first_advance_only_seats_the_players
        // A fresh actor is seated at rest and does not replay the mission's whole
        // history on its first frame.
        {
            let animation = animation_of(42);
            let mut actor = ActorAnimation::new(&animation);
            actor.advance(&animation, 10_000, 0.05, false);
            assert!(
                actor.values.iter().all(|&value| value == 0.0),
                "the_first_advance_only_seats_the_players: the first frame should not pay out ten thousand ticks"
            );
            for player in &actor.players {
                assert_eq!(
                    player.last_tick, 10_000,
                    "the_first_advance_only_seats_the_players"
                );
            }
        }
        // the_gait_follows_the_throttle
        // An idle actor requests the idle gait, and a moving one does not.
        {
            let animation = animation_of(42);
            let mut actor = ActorAnimation::new(&animation);
            actor.advance(&animation, 0, 0.0, false);

            actor.advance(&animation, 1, 0.0, false);
            assert_eq!(
                actor.gait.requested,
                Gait::Idle as i8,
                "the_gait_follows_the_throttle"
            );

            actor.advance(&animation, 2, 0.05, false);
            assert_ne!(
                actor.gait.requested,
                Gait::Idle as i8,
                "the_gait_follows_the_throttle"
            );
        }
    }

    /// **The rotation scale is applied once, at the pose.** A raw sample of
    /// `65536` is one degree, and a channel that forgot the scale would ask for
    /// sixty-five thousand.
    #[test]
    fn a_raw_sample_becomes_one_degree() {
        let animation = animation_of(42);
        let mut actor = ActorAnimation::new(&animation);
        actor.values[0] = 65_536.0;

        let channels: Vec<Channel> = animation
            .tracks
            .iter()
            .zip(&actor.values)
            .filter_map(|(track, &value)| {
                let kind = track.kind?;
                Some(Channel {
                    node_key: track.node_key,
                    kind,
                    value: if kind.is_rotation() {
                        value * anim::ROTATION_SCALE
                    } else {
                        value
                    },
                })
            })
            .collect();
        assert_eq!(channels.len(), 1, "the kindless track contributes nothing");
        assert!(
            (channels[0].value - 1.0).abs() < 1e-6,
            "{}",
            channels[0].value
        );
    }

    /// **A Mech that spawns standing still stands still.**
    ///
    /// It used to walk on the spot until its segment ran out, which is what a
    /// cold start on a `WARHAWK` showed.
    #[test]
    fn a_fresh_actor_holds_still_until_a_gait_is_asked_for() {
        let animation = animation_of(4);
        let mut actor = ActorAnimation::new(&animation);
        assert_eq!(actor.primary_key(), evaluator::NO_KEY);

        for tick in 0..200 {
            actor.advance(&animation, tick, 0.0, false);
        }
        assert_eq!(
            actor.primary_key(),
            evaluator::NO_KEY,
            "a standing Mech must not seat itself in the walk segment"
        );
        assert!(
            actor.channel_values().iter().all(|&value| value == 0.0),
            "and nothing may move: {:?}",
            actor.channel_values()
        );

        // The moment a gait is asked for it seats at the walk TARGET, entry
        // chain and all.
        actor.advance(&animation, 200, 0.05, false);
        assert_eq!(
            actor.primary_key(),
            0,
            "the walk segment opens at its TARGET"
        );
    }

    /// **A stopped cycle stays stopped, and a restarted one starts again.**
    ///
    /// Reviving unconditionally made a halted Mech walk on the spot forever —
    /// the whole walk segment, entry chain and wind-down, on a loop.
    #[test]
    fn a_cycle_that_ends_with_nothing_requested_does_not_restart_itself() {
        let animation = animation_of(4);
        let mut actor = ActorAnimation::new(&animation);

        // Walk until the cycle runs out, then hold the throttle at zero.
        for tick in 0..40 {
            actor.advance(&animation, tick, 0.05, false);
        }
        for tick in 40..400 {
            actor.advance(&animation, tick, 0.0, false);
        }
        assert_eq!(
            actor.primary_key(),
            evaluator::NO_KEY,
            "a stopped cycle must not seat itself back at the walk segment"
        );
        assert_eq!(
            actor.current_gait(),
            evaluator::STATE_NONE,
            "and the gait it reports must be the stop"
        );

        // The channels stop moving with it.
        let held: Vec<f32> = actor.channel_values().to_vec();
        for tick in 400..600 {
            actor.advance(&animation, tick, 0.0, false);
        }
        assert_eq!(actor.channel_values(), held.as_slice());

        // Throttle up and it revives.
        for tick in 600..640 {
            actor.advance(&animation, tick, 0.05, false);
        }
        assert_ne!(
            actor.primary_key(),
            evaluator::NO_KEY,
            "a gait was requested, so the cycle must come back"
        );
    }
}

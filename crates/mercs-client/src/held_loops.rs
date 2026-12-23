//! **A sound library's held loops** (ADR 0275): a sound that goes on for as
//! long as what makes it does, on voices of its own
//! (`mercs_audio::FIRST_HELD_VOICE`), Enhanced's library only.
//!
//! - **A machine gun's burst**: the gun asks for its sound every shot, 11
//!   ticks apart (61 ms). A shot of a weapon whose pool is held starts the
//!   loop where none of it sounds from that place, and otherwise only keeps
//!   it going; the loop is let go once no shot has come for its hold (and
//!   not before its `least_s`, a tap's burst), fading over its `release_s`.
//!   The hold is the longer of the pool's `hold_s` and a quarter more than
//!   the gap between its last two shots ([`hold_for`]): Enhanced's paced
//!   machine gun fires every 60 ticks (0.33 s, ADR 0176), the recovered one
//!   every 11 (61 ms). A
//!   loop is the shooter's by its place: the cockpit's own shot has none
//!   and is the player's; a placed one is the loop of its pool sounding
//!   within [`MATCH_UNITS`] of it.
//! - **The player's jump jets**, from the state the client reads (the
//!   Mech's `jets_firing`): the file plays from its start as they light and
//!   goes round from its loop start while they burn; as they stop it fades
//!   and its tail (the delivered end) plays. Stereo and unplaced: the pilot
//!   hears them from his own cockpit (the owner, 2026-12-10). The
//!   simulation's roar requests (`JUMP_JET_SOUND`) are not played while the
//!   library holds the jets.
//! - **A burning wreck's fire**, from the simulation's wrecks still burning:
//!   placed at the wreck, at the level and the range of the original's fire
//!   cards' crackle (`mecfire1`'s sound task: the emitter's law, quartered,
//!   to 400 m), rising over its `fade_in_s` and fading over its `release_s`
//!   when the burn ends. **A stand-in**: no burning wreck sounds in the
//!   original.
//!
//! - **Two machine guns together** (lane sfxc): a second shot of a pool on
//!   the frame of its loop's last, from the same place, is a second gun, and
//!   the burst goes to the pool's `together` (`MG loopHQ` for the Inner
//!   Sphere gun; the Clan gun has none).
//! - **The placed loops** (lane sfxc, [`SoundHost::hold_placed`]): each
//!   vehicle's engine while it is alive, placed at it, and a sound task
//!   whose sound the library replaces (the fire cards' `mecfire1`, the
//!   helicopter's `helicptr`), levelled as a sound task is; the
//!   [`PLACED_MOST`] nearest sound.
//!
//! - **A stereo one-shot** (ADR 0208): the player's own gait changes and
//!   his landings heard from the cockpit, a stereo pool's sample played
//!   once, both channels, unplaced, on a held voice as the jets' tail is.
//!
//! **Presentation, not simulation**: nothing here is read by the
//! simulation. `MERCS_AUDIO_LOOPS=off` plays every loop here as flown (the
//! one-shots are the manifest's: `MERCS_AUDIO_LIBRARY_MANIFEST`).

use mercs_audio::Kind;
use mercs_sim::audio::SoundRequest;
use mercs_sim::movement::Vector3;

use super::{PanLaw, SoundHost};
use crate::sound_library::{JUMP_JETS, WRECK_FIRE};

/// A placed shot keeps the loop of its pool sounding within this many world
/// units of it (fifteen metres): a Mech's guns are one loop.
pub const MATCH_UNITS: f32 = 1_500.0;
/// The original's fire cards' range, `mecfire1`'s authored 400 m, in world
/// units: past it a wreck's fire is let go.
pub const FIRE_RANGE_UNITS: i64 = 40_000;

/// The longest a weapon's loop is held past its last shot, seconds.
pub const MOST_HOLD_S: f32 = 1.0;

/// **How long a weapon's loop waits for its next shot**: the pool's
/// `hold_s`, or a quarter more than the last gap between its shots and a
/// frame or so, whichever is longer, up to [`MOST_HOLD_S`].
#[must_use]
pub fn hold_for(hold_s: f32, gap: Option<f32>) -> f32 {
    gap.map_or(hold_s, |gap| hold_s.max(gap * 1.25 + 0.02))
        .min(MOST_HOLD_S)
}

/// Whose a held loop is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The player's own shot in the cockpit, which has no place.
    Own,
    /// A placed shot, by its place.
    Placed,
    /// The player's jump jets.
    Jets,
    /// The jets' end, played once.
    Tail,
    /// A stereo pool's one-shot, played once.
    Once,
    /// A burning wreck, by its handle.
    Fire(u32),
    /// A vehicle's engine, by its actor index (lane sfxc).
    Vehicle(u32),
    /// A vehicle on a scripted route, by path index, separate from actors.
    Traffic(usize),
    /// A sound task the library plays in the archive's place, by its index
    /// in the runner (lane sfxc).
    Task(u32),
}

/// **The most placed loops** (vehicles' engines and sound tasks the library
/// plays) **sounding at once**, the nearest to the listener (lane sfxc). A
/// pool's own `max_voices` caps it too.
pub const PLACED_MOST: usize = 6;

/// **How far a vehicle's engine is heard**, world units: 500 m, where the
/// sound tasks' law (`classic_emitter_volume`) falls to nothing. A stand-in:
/// no ground vehicle sounds in the original, and its helicopter's rotor
/// (`helicptr`, 1,500 m authored) is cut by that law at 500 m.
pub const VEHICLE_RANGE_UNITS: i64 = 50_000;

/// Compress the emitter curve to 400 m from inside the cockpit. Use true
/// distances for the six nearest voices, the pan and the task range. The
/// helicopter is a task and retains the original curve in every view.
fn emitter_distance(key: Key, distance: f32, shorter: bool) -> f32 {
    if shorter && matches!(key, Key::Vehicle(_) | Key::Traffic(_)) {
        distance * 1.25
    } else {
        distance
    }
}

/// One placed loop wanted this pass: whose, which pool, where, and how far
/// it is heard (its sound task's authored range, or [`VEHICLE_RANGE_UNITS`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub key: Key,
    pub pool: usize,
    pub at: Vector3,
    pub range_units: i64,
}

/// One held loop sounding.
#[derive(Debug, Clone)]
pub struct HeldLoop {
    pool: usize,
    key: Key,
    voice: usize,
    at: Option<Vector3>,
    started: f32,
    last: f32,
    /// The gap between its last two shots, seconds.
    gap: Option<f32>,
    shots: u32,
    /// When it was let go, on the host's clock.
    released: Option<f32>,
}

/// The held loops sounding, and what they did.
#[derive(Debug, Clone, Default)]
pub struct HeldLoops {
    loops: Vec<HeldLoop>,
    /// Loops started, shots that kept one going, loops let go, tails, and
    /// the most held voices sounding at once.
    pub started: u64,
    pub shots_held: u64,
    pub released: u64,
    pub tails: u64,
    pub jet_roars_held: u64,
    pub most_live: usize,
    /// Stereo one-shots played.
    pub once: u64,
    /// Bursts that went to their pool's `together` (two or more guns of one
    /// place firing on one frame), and placed loops started (lane sfxc).
    pub together: u64,
    pub placed: u64,
    /// The most placed loops sounding at once, and the most wanted in range.
    pub most_placed: usize,
    pub most_in_range: usize,
}

impl SoundHost {
    /// **A shot of a held pool** (a machine gun's): keep its loop going, or
    /// start it. `gain` is the falloff's.
    pub(super) fn held_shot(&mut self, pool: usize, request: &SoundRequest, gain: f32) {
        self.requested += 1;
        self.census.entry(request.resource).or_default().requested += 1;
        let Some(held) = self.library.as_ref().and_then(|l| l.held(pool)) else {
            return;
        };
        let key = if request.position.is_some() {
            Key::Placed
        } else {
            Key::Own
        };
        let clock = self.clock;
        let found = self.held.loops.iter().position(|l| {
            (l.pool == pool || Some(l.pool) == held.together)
                && l.key == key
                // Not yet let go is still held: the service lets a loop go
                // once its hold has passed (and its least).
                && l.released.is_none()
                && match (l.at, request.position) {
                    (Some(a), Some(b)) => {
                        let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
                        (dx * dx + dy * dy + dz * dz).sqrt() <= MATCH_UNITS
                    }
                    _ => true,
                }
        });
        let pan = if self.pan_law == PanLaw::Centre {
            mercs_sim::audio::PAN_CENTRE
        } else {
            request.placement.pan
        };
        #[allow(clippy::cast_precision_loss)]
        let level = request.placement.volume as f32 / 100.0 * gain;
        // **Two or more guns of one place firing together** (the owner's note
        // on `MG loopHQ`, 2026-12-11): a second shot of the pool on the frame
        // of its loop's last is another gun, and the burst goes to the pool's
        // `together` for as long as it is held. One gun under Enhanced's pace
        // fires every 60 ticks (and RULE 138's rounds every 20), so it never
        // asks twice in one frame above 9 frames a second.
        if let (Some(index), Some(together)) = (found, held.together)
            && self.held.loops[index].pool == pool
            && clock - self.held.loops[index].last <= 0.001
        {
            let (shots, at) = (self.held.loops[index].shots, request.position);
            self.release_held(index, "two guns together");
            if self
                .start_held(together, key, at, level, pan, request.resource)
                .is_some()
            {
                self.held.together += 1;
                if let Some(l) = self.held.loops.last_mut() {
                    l.shots = shots + 1;
                }
                self.census.entry(request.resource).or_default().opened += 1;
            }
            return;
        }
        if let Some(index) = found {
            let pool_gain = self.pool_gain(pool);
            let held_loop = &mut self.held.loops[index];
            // Two guns of one Mech fire on the same frame: no gap.
            if clock - held_loop.last > 0.001 {
                held_loop.gap = Some(clock - held_loop.last);
            }
            held_loop.last = clock;
            held_loop.shots += 1;
            held_loop.at = request.position;
            let voice = held_loop.voice;
            self.held.shots_held += 1;
            let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
            mixer.set_library_gain(voice, level * pool_gain);
            #[allow(clippy::cast_precision_loss)]
            mixer.set_pan(voice, pan as f32 / 127.0);
            return;
        }
        if self
            .start_held(pool, key, request.position, level, pan, request.resource)
            .is_some()
        {
            self.census.entry(request.resource).or_default().opened += 1;
            self.played += 1;
        }
    }

    /// A pool's gain, linear.
    fn pool_gain(&self, pool: usize) -> f32 {
        self.library
            .as_ref()
            .and_then(|l| l.pool_gain(pool))
            .unwrap_or(1.0)
    }

    /// **Start a held loop** of `pool` on a held voice at `level` (before
    /// the pool's gain) and `pan`: the voice it took.
    fn start_held(
        &mut self,
        pool: usize,
        key: Key,
        at: Option<Vector3>,
        level: f32,
        pan: i32,
        resource: i32,
    ) -> Option<usize> {
        let pick = self.library.as_mut()?.pick(pool, resource)?;
        let voice = self.held_voice();
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let rate = (pick.sound.rate as f32 * pick.rate).round() as i32;
        {
            let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
            #[allow(clippy::cast_precision_loss)]
            mixer.play_held(
                voice,
                Kind::Effects,
                pick.sound.samples.clone(),
                pick.right.clone(),
                rate,
                level * pick.gain,
                pan as f32 / 127.0,
                pick.loop_start,
            );
        }
        self.held.loops.retain(|l| l.voice != voice);
        self.held.loops.push(HeldLoop {
            pool,
            key,
            voice,
            at,
            started: self.clock,
            last: self.clock,
            gap: None,
            shots: 1,
            released: None,
        });
        self.held.started += 1;
        let live = self.held_live();
        self.held.most_live = self.held.most_live.max(live);
        if self.library.as_ref().is_some_and(|l| l.tracing()) {
            println!(
                "audio loop: {} starts {} at {:.3} s on voice {voice} ({key:?}), loop start {:?}, {} channels; held voices live {live}, one-shot slots busy {}",
                self.pool_name(pool),
                pick.file,
                self.clock,
                pick.loop_start,
                if pick.right.is_some() { 2 } else { 1 },
                self.live_voices()
            );
        }
        Some(voice)
    }

    fn pool_name(&self, pool: usize) -> String {
        self.library
            .as_ref()
            .map_or_else(String::new, |l| l.name_of(pool).to_owned())
    }

    /// The held voices sounding.
    fn held_live(&self) -> usize {
        let mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        (mercs_audio::FIRST_HELD_VOICE..mercs_audio::MIXER_VOICES)
            .filter(|v| mixer.is_playing(*v))
            .count()
    }

    /// **A held voice for a new loop**: an idle one, else the one let go
    /// longest ago, else the loop started longest ago.
    fn held_voice(&self) -> usize {
        let voices = mercs_audio::FIRST_HELD_VOICE..mercs_audio::MIXER_VOICES;
        {
            let mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(idle) = voices.clone().find(|v| !mixer.is_playing(*v)) {
                return idle;
            }
        }
        let released = self
            .held
            .loops
            .iter()
            .filter_map(|l| l.released.map(|at| (at, l.voice)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, voice)) = released {
            return voice;
        }
        self.held
            .loops
            .iter()
            .min_by(|a, b| a.started.total_cmp(&b.started))
            .map_or(mercs_audio::FIRST_HELD_VOICE, |l| l.voice)
    }

    /// **Let a held loop go**: its fade, and the jets' tail.
    fn release_held(&mut self, index: usize, why: &str) {
        let clock = self.clock;
        let Some(pool) = self.held.loops.get(index).map(|l| l.pool) else {
            return;
        };
        let Some(held) = self.library.as_ref().and_then(|l| l.held(pool)) else {
            return;
        };
        let (voice, key, shots, started, last, at) = {
            let l = &mut self.held.loops[index];
            l.released = Some(clock);
            (l.voice, l.key, l.shots, l.started, l.last, l.at)
        };
        let wraps = {
            let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
            mixer.release(voice, held.release_s);
            mixer.wraps(voice)
        };
        self.held.released += 1;
        if self.library.as_ref().is_some_and(|l| l.tracing()) {
            println!(
                "audio loop: {} released at {:.3} s ({key:?}, {why}){}, round from its loop start {wraps} times, lived {:.3} s, fading {:.3} s",
                self.pool_name(pool),
                clock,
                match (key, at) {
                    (Key::Own | Key::Placed, _) => {
                        format!(", {:.3} s after its last shot, {shots} shots", clock - last)
                    }
                    (Key::Vehicle(_) | Key::Traffic(_) | Key::Task(_), Some(at)) => {
                        format!(", last at ({:.0}, {:.0}, {:.0})", at.x, at.y, at.z)
                    }
                    _ => String::new(),
                },
                clock - started,
                held.release_s
            );
        }
        if key == Key::Jets
            && let Some(pick) = self.library.as_mut().and_then(|l| l.pick_tail(pool))
        {
            let voice = self.held_voice();
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            let rate = (pick.sound.rate as f32 * pick.rate).round() as i32;
            self.mixer
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .play_held(
                    voice,
                    Kind::Effects,
                    pick.sound.samples.clone(),
                    pick.right.clone(),
                    rate,
                    pick.gain,
                    0.5,
                    None,
                );
            self.held.loops.retain(|l| l.voice != voice);
            self.held.loops.push(HeldLoop {
                pool,
                key: Key::Tail,
                voice,
                at: None,
                started: clock,
                last: clock,
                gap: None,
                shots: 0,
                released: Some(clock),
            });
            self.held.tails += 1;
            if self.library.as_ref().is_some_and(|l| l.tracing()) {
                println!(
                    "audio loop: {} tail {} at {clock:.3} s on voice {voice}; held voices live {}",
                    self.pool_name(pool),
                    pick.file,
                    self.held_live()
                );
            }
        }
    }

    /// **A stereo pool's one-shot** (ADR 0208): its next sample, both
    /// channels, unplaced, once, on a held voice, at the request's own level
    /// (`gain` the falloff's) times the pool's.
    pub(super) fn stereo_shot(&mut self, pool: usize, request: &SoundRequest, gain: f32) {
        self.requested += 1;
        if self.muted.contains(&request.resource)
            || (!self.solo.is_empty() && !self.solo.contains(&request.resource))
        {
            self.silenced += 1;
            return;
        }
        self.census.entry(request.resource).or_default().requested += 1;
        let Some(pick) = self
            .library
            .as_mut()
            .and_then(|l| l.pick(pool, request.resource))
        else {
            return;
        };
        let voice = self.held_voice();
        let clock = self.clock;
        #[allow(clippy::cast_precision_loss)]
        let level = request.placement.volume as f32 / 100.0 * gain;
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let rate = (pick.sound.rate as f32 * pick.rate).round() as i32;
        self.mixer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .play_held(
                voice,
                Kind::Effects,
                pick.sound.samples.clone(),
                pick.right.clone(),
                rate,
                level * pick.gain,
                0.5,
                None,
            );
        self.held.loops.retain(|l| l.voice != voice);
        self.held.loops.push(HeldLoop {
            pool,
            key: Key::Once,
            voice,
            at: None,
            started: clock,
            last: clock,
            gap: None,
            shots: 1,
            released: Some(clock),
        });
        self.held.once += 1;
        self.census.entry(request.resource).or_default().opened += 1;
        self.played += 1;
        if self.library.as_ref().is_some_and(|l| l.tracing()) {
            println!(
                "audio library: {} once {} for {} at {clock:.3} s on voice {voice}, {} channels, unplaced, level {:.3} (volume {}, pool gain {:.3})",
                self.pool_name(pool),
                pick.file,
                request.resource,
                if pick.right.is_some() { 2 } else { 1 },
                level * pick.gain,
                request.placement.volume,
                pick.gain
            );
        }
    }

    /// **The jump jets' roar is the held loop's** while the library holds
    /// the jets: the simulation's request is counted and not played.
    pub(super) fn jets_held(&mut self, request: &SoundRequest) -> bool {
        if request.resource != mercs_sim::audio::JUMP_JET_SOUND
            || request.cue != mercs_sim::audio::SoundCue::Unnamed
            || self
                .library
                .as_ref()
                .and_then(|l| l.held_event(JUMP_JETS))
                .is_none()
        {
            return false;
        }
        self.held.jet_roars_held += 1;
        true
    }

    /// **The state the held events follow**, after each step's requests:
    /// whether the player's jets fire, and the wrecks burning (a handle and
    /// a place each), heard from `listener` facing `heading_degrees`.
    pub fn hold_state(
        &mut self,
        jets: bool,
        fires: &[(u32, Vector3)],
        listener: Vector3,
        heading_degrees: f32,
    ) {
        let Some(library) = self.library.as_ref() else {
            return;
        };
        let (jets_pool, fire_pool) = (
            library.held_event(JUMP_JETS),
            library.held_event(WRECK_FIRE),
        );
        if let Some(pool) = jets_pool {
            let live = self
                .held
                .loops
                .iter()
                .position(|l| l.key == Key::Jets && l.released.is_none());
            match (jets, live) {
                (true, None) => {
                    let _ = self.start_held(
                        pool,
                        Key::Jets,
                        None,
                        1.0,
                        mercs_sim::audio::PAN_CENTRE,
                        mercs_sim::audio::JUMP_JET_SOUND,
                    );
                }
                (false, Some(index)) => self.release_held(index, "the jets stopped"),
                _ => {}
            }
        }
        if let Some(pool) = fire_pool {
            let fade_in = self
                .library
                .as_ref()
                .and_then(|l| l.held(pool))
                .map_or(0.0, |h| h.fade_in_s);
            let max = self.library.as_ref().map_or(1, |l| l.max_voices(pool));
            let pool_gain = self.pool_gain(pool);
            for &(handle, at) in fires {
                let (dx, dy, dz) = (at.x - listener.x, at.y - listener.y, at.z - listener.z);
                let distance = (dx * dx + dy * dy + dz * dz).sqrt();
                #[allow(clippy::cast_precision_loss)]
                let level = mercs_audio::emitter::classic_audible(FIRE_RANGE_UNITS, distance)
                    .then(|| {
                        mercs_audio::emitter::classic_emitter_volume(
                            distance,
                            mercs_audio::emitter::FULL_EFFECTS_LEVEL,
                        )
                    })
                    .flatten()
                    .map(|volume| volume as f32 / 100.0);
                let pan = self.pan_for(listener, heading_degrees, at);
                let live = self
                    .held
                    .loops
                    .iter()
                    .position(|l| l.key == Key::Fire(handle) && l.released.is_none());
                match (level, live) {
                    (Some(level), Some(index)) => {
                        let rise = if fade_in > 0.0 {
                            ((self.clock - self.held.loops[index].started) / fade_in).min(1.0)
                        } else {
                            1.0
                        };
                        let voice = self.held.loops[index].voice;
                        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
                        mixer.set_library_gain(voice, level * rise * pool_gain);
                        #[allow(clippy::cast_precision_loss)]
                        mixer.set_pan(voice, pan as f32 / 127.0);
                    }
                    (Some(level), None) => {
                        let sounding = self
                            .held
                            .loops
                            .iter()
                            .filter(|l| matches!(l.key, Key::Fire(_)) && l.released.is_none())
                            .count();
                        if sounding < max {
                            let start = if fade_in > 0.0 { 0.0 } else { level };
                            let _ =
                                self.start_held(pool, Key::Fire(handle), Some(at), start, pan, 0);
                        }
                    }
                    (None, Some(index)) => self.release_held(index, "out of the fire's range"),
                    (None, None) => {}
                }
            }
            let gone: Vec<usize> = self
                .held
                .loops
                .iter()
                .enumerate()
                .filter(|(_, l)| {
                    l.released.is_none()
                        && matches!(l.key, Key::Fire(handle) if !fires.iter().any(|f| f.0 == handle))
                })
                .map(|(index, _)| index)
                .collect();
            for index in gone {
                self.release_held(index, "the wreck stopped burning");
            }
        }
    }

    /// The library's engine for a vehicle chassis, and its loop in a sound
    /// task's place, where it has one and the loops are on.
    #[must_use]
    pub fn vehicle_pool(&self, chassis: &str) -> Option<usize> {
        self.library.as_ref()?.vehicle_pool(chassis)
    }

    #[must_use]
    pub fn task_pool(&self, sound: &str) -> Option<usize> {
        self.library.as_ref()?.task_pool(sound)
    }

    /// **The placed loops this pass** (lane sfxc): the vehicles' engines and
    /// the sound tasks the library plays, heard from `listener` facing
    /// `heading_degrees`. Each is levelled as a sound task is (the emitter's
    /// law at full effects, quartered, cut past its range), rising over its
    /// pool's `fade_in_s` as it starts. **The nearest sound**: of those in
    /// range, the [`PLACED_MOST`] nearest, each pool no more than its
    /// `max_voices`; a loop no longer among them, out of range, or no longer
    /// wanted (its vehicle dead, its object destroyed) is let go.
    pub fn hold_placed(&mut self, placed: &[Placed], listener: Vector3, heading_degrees: f32) {
        let Some(library) = self.library.as_ref() else {
            return;
        };
        let shorter = self.cockpit_view && library.shorter_engines;
        let mut heard: Vec<(f32, f32, Placed)> = placed
            .iter()
            .filter_map(|p| {
                let (dx, dy, dz) = (
                    p.at.x - listener.x,
                    p.at.y - listener.y,
                    p.at.z - listener.z,
                );
                let distance = (dx * dx + dy * dy + dz * dz).sqrt();
                #[allow(clippy::cast_precision_loss)]
                let level = mercs_audio::emitter::classic_audible(p.range_units, distance)
                    .then(|| {
                        mercs_audio::emitter::classic_emitter_volume(
                            emitter_distance(p.key, distance, shorter),
                            mercs_audio::emitter::FULL_EFFECTS_LEVEL,
                        )
                    })
                    .flatten()
                    .map(|volume| volume as f32 / 100.0)?;
                Some((distance, level, *p))
            })
            .collect();
        heard.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.held.most_in_range = self.held.most_in_range.max(heard.len());
        let mut chosen: Vec<(f32, Placed)> = Vec::new();
        for (_, level, p) in heard {
            let of_pool = chosen.iter().filter(|(_, c)| c.pool == p.pool).count();
            if chosen.len() < PLACED_MOST && of_pool < library.max_voices(p.pool) {
                chosen.push((level, p));
            }
        }
        let gone: Vec<usize> = self
            .held
            .loops
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.released.is_none()
                    && matches!(l.key, Key::Vehicle(_) | Key::Traffic(_) | Key::Task(_))
                    && !chosen
                        .iter()
                        .any(|(_, c)| c.key == l.key && c.pool == l.pool)
            })
            .map(|(index, _)| index)
            .collect();
        for index in gone {
            let key = self.held.loops[index].key;
            let why = if placed.iter().any(|p| p.key == key) {
                "out of range or not among the nearest"
            } else {
                "no longer sounding (dead, destroyed or gone)"
            };
            self.release_held(index, why);
        }
        for (level, p) in chosen {
            let pan = self.pan_for(listener, heading_degrees, p.at);
            let fade_in = self
                .library
                .as_ref()
                .and_then(|l| l.held(p.pool))
                .map_or(0.0, |h| h.fade_in_s);
            let pool_gain = self.pool_gain(p.pool);
            let live = self
                .held
                .loops
                .iter()
                .position(|l| l.key == p.key && l.pool == p.pool && l.released.is_none());
            if let Some(index) = live {
                let rise = if fade_in > 0.0 {
                    ((self.clock - self.held.loops[index].started) / fade_in).min(1.0)
                } else {
                    1.0
                };
                self.held.loops[index].at = Some(p.at);
                let voice = self.held.loops[index].voice;
                let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
                mixer.set_library_gain(voice, level * rise * pool_gain);
                #[allow(clippy::cast_precision_loss)]
                mixer.set_pan(voice, pan as f32 / 127.0);
            } else {
                let start = if fade_in > 0.0 { 0.0 } else { level };
                if self
                    .start_held(p.pool, p.key, Some(p.at), start, pan, 0)
                    .is_some()
                {
                    self.held.placed += 1;
                    if self.library.as_ref().is_some_and(|l| l.tracing()) {
                        let (dx, dz) = (p.at.x - listener.x, p.at.z - listener.z);
                        println!(
                            "audio loop: {} placed for {:?} at ({:.0}, {:.0}, {:.0}), {:.0} m from the listener, level {level:.3}, {} placed in range",
                            self.pool_name(p.pool),
                            p.key,
                            p.at.x,
                            p.at.y,
                            p.at.z,
                            (dx * dx + dz * dz).sqrt() / 100.0,
                            placed.len()
                        );
                    }
                }
            }
        }
        let sounding = self
            .held
            .loops
            .iter()
            .filter(|l| {
                matches!(l.key, Key::Vehicle(_) | Key::Traffic(_) | Key::Task(_))
                    && l.released.is_none()
            })
            .count();
        self.held.most_placed = self.held.most_placed.max(sounding);
    }

    /// **The held loops' service**, every frame: a weapon's loop let go once
    /// its last shot is `hold_s` old (and it has played its `least_s`), and
    /// the loops whose voices have fallen idle forgotten.
    pub(super) fn service_held(&mut self) {
        let clock = self.clock;
        let due: Vec<usize> = self
            .held
            .loops
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.released.is_none()
                    && matches!(l.key, Key::Own | Key::Placed)
                    && self
                        .library
                        .as_ref()
                        .and_then(|lib| lib.held(l.pool))
                        .is_some_and(|h| {
                            clock - l.last > hold_for(h.hold_s, l.gap)
                                && clock - l.started >= h.least_s
                        })
            })
            .map(|(index, _)| index)
            .collect();
        for index in due {
            self.release_held(index, "no shot for its hold");
        }
        let mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        self.held.loops.retain(|l| mixer.is_playing(l.voice));
    }

    /// **Every held loop stopped at once**: a new flight's library.
    pub(super) fn stop_held(&mut self) {
        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        mixer.stop(mercs_audio::WARNING_VOICE);
        for voice in mercs_audio::FIRST_HELD_VOICE..mercs_audio::MIXER_VOICES {
            mixer.stop(voice);
        }
        self.held.loops.clear();
    }

    /// The held loops' line for a flight's closing lines, where a loop
    /// played.
    #[must_use]
    pub fn held_census(&self) -> Option<String> {
        (self.held.started > 0 || self.held.jet_roars_held > 0 || self.held.once > 0).then(|| {
            let placed = if self.held.placed > 0 || self.held.together > 0 {
                format!(
                    "; {} bursts of guns together, {} placed loops started, most placed sounding {} of {PLACED_MOST} ({} in range at most)",
                    self.held.together,
                    self.held.placed,
                    self.held.most_placed,
                    self.held.most_in_range
                )
            } else {
                String::new()
            };
            format!(
                "audio loops: {} started, {} shots kept one going, {} let go, {} tails, {} jet roars held, {} stereo one-shots, most held voices live {} of {}{placed}",
                self.held.started,
                self.held.shots_held,
                self.held.released,
                self.held.tails,
                self.held.jet_roars_held,
                self.held.once,
                self.held.most_live,
                mercs_audio::HELD_VOICES
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::audio::{Placement, SoundCue};

    /// **Lane sfxc's two choices**: two Inner Sphere machine guns of one
    /// place firing on one frame take the second loop (`MG loopHQ`), one gun
    /// alone keeps its own, the Clan gun keeps its own however many fire;
    /// and of the vehicles in range the nearest six sound, each pool within
    /// its voices, one out of range or dead let go and the next nearest
    /// taken.
    #[test]
    fn guns_together_take_their_pair_and_the_nearest_vehicles_sound() {
        let folder = crate::bundled::SOUNDS.root().join("remade");
        let library = crate::sound_library::Library::load(
            &folder,
            crate::sound_library::MANIFEST,
            0.0,
            7,
            false,
        )
        .expect("the remade library loads");
        let mut host = SoundHost::null(&[]);
        host.falloff = None;
        host.set_library(Some(library));
        let name = |host: &SoundHost, pool: usize| host.pool_name(pool);
        let at = |x: f32| Vector3 { x, y: 0.0, z: 0.0 };
        let shot = |host: &mut SoundHost, weapon: &str, x: f32| {
            let catalog = mercs_sim::weapon_catalog::index_of(weapon).expect("a record");
            let request = SoundRequest {
                resource: 621,
                options: 0,
                position: Some(at(x)),
                placement: Placement {
                    delay_ticks: 0,
                    volume: 100,
                    pan: 64,
                },
                cue: SoundCue::Weapon { catalog },
            };
            host.request_heard_from(&request, Kind::Effects, at(0.0), 0.0);
        };
        let sounding = |host: &SoundHost| -> Vec<String> {
            host.held
                .loops
                .iter()
                .filter(|l| l.released.is_none())
                .map(|l| name(host, l.pool))
                .collect()
        };
        let quiet = |host: &mut SoundHost| {
            for _ in 0..12 {
                host.service(0.25);
            }
        };
        // Two guns of one Mech, one frame: the pair's loop, once.
        shot(&mut host, "MGun", 1_000.0);
        shot(&mut host, "MGun", 1_150.0);
        assert_eq!(sounding(&host), ["mgun_together"]);
        assert_eq!(host.held.together, 1);
        // Their next shots keep it, the pair already.
        host.service(0.1);
        shot(&mut host, "MGun", 1_000.0);
        shot(&mut host, "MGun", 1_150.0);
        assert_eq!(sounding(&host), ["mgun_together"]);
        assert_eq!(host.held.together, 1);
        quiet(&mut host);
        assert!(sounding(&host).is_empty(), "the burst let go");
        // One gun: its own loop.
        shot(&mut host, "MGun", 1_000.0);
        assert_eq!(sounding(&host), ["mgun"]);
        quiet(&mut host);
        // Two Clan guns: theirs, however many.
        shot(&mut host, "cMGun", 1_000.0);
        shot(&mut host, "cMGun", 1_150.0);
        assert_eq!(sounding(&host), ["cmgun"]);
        assert_eq!(host.held.together, 1);
        quiet(&mut host);

        // A ground engine 410 m away drops out only inside the cockpit.
        // Helicopters use the task path, so the range stays the same.
        assert_eq!(
            super::emitter_distance(Key::Task(1), 41_000.0, true),
            41_000.0
        );
        assert_eq!(
            super::emitter_distance(Key::Vehicle(1), 41_000.0, false),
            41_000.0
        );
        assert_eq!(
            super::emitter_distance(Key::Traffic(1), 41_000.0, true),
            super::emitter_distance(Key::Vehicle(1), 41_000.0, true)
        );
        // Eight vehicles in range and one past it, metres from the listener.
        let tank = host.vehicle_pool("TANKA").expect("a tank's engine");
        let hover = host.vehicle_pool("vehiclei").expect("a hover truck's");
        let row = |key: u32, pool: usize, metres: f32| Placed {
            key: Key::Vehicle(key),
            pool,
            at: at(metres * 100.0),
            range_units: VEHICLE_RANGE_UNITS,
        };
        let mut placed = vec![
            row(0, hover, 30.0),
            row(1, tank, 60.0),
            row(2, hover, 90.0),
            row(3, tank, 120.0),
            row(4, hover, 150.0),
            row(5, tank, 180.0),
            row(6, hover, 210.0),
            row(7, tank, 240.0),
            row(8, tank, 600.0),
        ];
        let vehicles = |host: &SoundHost| -> Vec<u32> {
            let mut keys: Vec<u32> = host
                .held
                .loops
                .iter()
                .filter_map(|l| match l.key {
                    Key::Vehicle(k) if l.released.is_none() => Some(k),
                    _ => None,
                })
                .collect();
            keys.sort_unstable();
            keys
        };
        host.hold_placed(&placed, at(0.0), 0.0);
        assert_eq!(vehicles(&host), [0, 1, 2, 3, 4, 5]);
        assert_eq!(host.held.most_in_range, 8);
        // Moving with it: a loop keeps its vehicle's place.
        placed[1].at = at(6_500.0);
        host.hold_placed(&placed, at(0.0), 0.0);
        let one = host.held.loops.iter().find(|l| l.key == Key::Vehicle(1));
        assert_eq!(one.and_then(|l| l.at).map(|a| a.x), Some(6_500.0));
        // The nearest dies: let go, and the next nearest sounds.
        placed.remove(0);
        host.hold_placed(&placed, at(0.0), 0.0);
        assert_eq!(vehicles(&host), [1, 2, 3, 4, 5, 6]);
        assert_eq!(host.held.most_placed, PLACED_MOST);
        // A pool's own cap: five tanks wanted, four sound.
        let tanks: Vec<Placed> = [20.0, 30.0, 40.0, 50.0, 60.0]
            .into_iter()
            .zip(10..)
            .map(|(metres, key)| row(key, tank, metres))
            .collect();
        host.hold_placed(&tanks, at(0.0), 0.0);
        assert_eq!(vehicles(&host), [10, 11, 12, 13]);
        let far = [row(11, tank, 410.0)];
        host.set_cockpit_view(true);
        host.hold_placed(&far, at(0.0), 0.0);
        assert!(vehicles(&host).is_empty());
        host.set_cockpit_view(false);
        host.hold_placed(&far, at(0.0), 0.0);
        assert_eq!(vehicles(&host), [11]);
        // Nothing wanted: every one let go.
        host.hold_placed(&[], at(0.0), 0.0);
        assert!(vehicles(&host).is_empty());
    }
}

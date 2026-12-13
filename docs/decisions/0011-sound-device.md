# ADR 0011: The sound device, the project's second runtime dependency

- Status: Accepted
- Date: 2026-09-05
- Extends [ADR 0010](0010-windowing-layer.md), which put the project's first
  runtime dependency in a crate of its own and said why.
- Depends on [ADR 0006](0006-in-repository-rendering.md), whose reasoning
  authorised `mercs-audio` to hold the streaming protocol without a device.

## Context

Everything under the device was built and tested before this decision: the
`SNDS` containers and the `SFLX` block decoder in `mercs-formats`, the
per-sound policy in `mercs-sim::audio`, and the voice model and the
fill-and-submit protocol in `mercs-audio`, behind a `Device` trait whose four
methods are the four middleware calls the recovered path makes. Nothing in the
repository had ever made a sound, because no crate implemented `Device` and the
runtime never asked for one.

A sound device is a runtime dependency of the same kind as the window: a
platform API, a driver, a thread the library owns. ADR 0010's argument applies
unchanged — `mercs-app` is deliberately headless so that determinism is
provable with no device in the dependency graph, and the architecture test
pins every crate's external dependencies exactly so that adding one is a
decision rather than a drift.

## Decision

**The device lives in `mercs-client`, behind `mercs_audio::Device`, and
`mercs-audio` stays free of it.**

- `mercs-client` gains **`cpal` 0.15**: WASAPI on the owner's Windows 11, one
  API on the others, no native SDK to install. It is the only crate permitted
  an audio device dependency, as it is the only one permitted a window.
- `mercs-audio` gains `mercs-formats` as an internal dependency, so the `SFLX`
  block decoder can be the stream's `BlockDecoder` without a third crate to
  hold the adapter; it still depends on nothing external.
- **The mixer is host work and is labelled as such.** Miles summed the
  original's voices; that is on the far side of the boundary the audio
  interface document draws, and nothing about how this project sums,
  resamples or clips is a recovery. It lives in `mercs-audio` as a pure type
  because it is testable without a device, and the only contract it keeps is
  the protocol's: a drained buffer is a completion, and a zero-length
  submission ends a voice after its last real buffer has played in full.
- **The distance falloff is host work too, and a stand-in** (added
  2026-09-05). The recovered volume law is flat within a mission and the
  owner's flights of the original say it is not; until the reading finds
  where the difference is made, the client's `audio::Falloff` scales a
  placed sound by its distance from the player and drops it past a cutoff,
  in the client and nowhere lower, switchable by `MERCS_AUDIO_FALLOFF`. The
  sim's `classic_*` laws stay as read.
- **The pan law is the owner's, not the original's** (decided 2026-09-05).
  The recovered law at `0x100071E9` — the sine of the listener's heading
  less the sound's bearing, times ten thousand, clamped — puts every sound
  a third of a degree off the axis hard left or right, a right-arm laser's
  own impact among them. The owner remembers the original doing exactly
  that, calls it a bug, and flown side by side prefers the soft law: the
  same bearing and sign with the sine at its natural scale across the
  clamp's half-width, hard over only at ninety degrees. **This is the
  project's first deliberate departure from a recovered law on the owner's
  judgement**, and it lives in the client (`audio::PanLaw`), not in the
  sim, whose `classic_pan` stays as read; `MERCS_AUDIO_PAN=classic`
  restores the recovered law.
- **The jets' roar is held as one voice** (added 2026-09-05). The original
  asks for `MECJJRXX` on every rendered frame and lets sixteen copies stack
  thirty milliseconds apart, which a noisy roar survives; at this
  simulation's tick the same copies add coherently and clip. The frame
  cadence is not the simulation's to know, so `request_jump_jets` asks
  once at ignition and again just before each copy ends. A stand-in in the
  sim, labelled at the site, and the one place the sim's request path
  departs from the original's cadence.
- **So is the yield rule under it** (added 2026-09-05, the same day). The
  recovered allocator refuses a request when its sixteen voices are busy
  and none outranks it, and under a mission's load of every actor's
  footsteps and fire that refuses a third of everything, impacts beside the
  player among them; what the original does about it is not read. With the
  falloff on, the host knows each voice's level and the mixer what each has
  left to play, and a refused request at least as loud as some resident
  takes the resident with the least to lose — its level times the fraction
  of itself it has left, not the seconds, which a flight showed making
  every short sound the victim of every long one — the oldest among
  equals. Off with the falloff, so the recovered behaviour is one switch
  away.
- **The simulation never sees a device.** The runtime collects
  `SoundRequest`s per step, the way it carries shots, and the client drains
  them through `mercs_sim::audio`'s policy into the host. The soak's
  fingerprint does not see a request, by design.
- **The client runs with a null device when none opens**, and says so on its
  first audio line rather than failing. CI and a terminal session have no
  sound card a test may rely on; the self-test uses the null device and still
  runs the policy, the decoders and the mixer.

## Consequences

- The architecture test gains one external on `mercs-client` and one internal
  on `mercs-audio`; no other row changes.
- The device is opened at its own default rate and channel count, not at the
  original's 11,025 Hz stereo: a shared-mode Windows device runs at 48,000 Hz
  and refuses the request, so the mixer resamples each voice from its own
  rate instead. The original's mixer resampled too — the ambient emitter's
  pitch-table voices play at ten rates into one device — so the difference is
  where, not whether.
- What the middleware did with the one-shot's position — pan, attenuate, or
  nothing — is not read, so every sound plays at full level and the request
  keeps the position for when it is.
- The sound bank is a copy of the `SNDS` group leaked for the process's life,
  so a decoder can borrow from it while living beside the archive's owner. A
  few megabytes, once.

## What must be tested

1. The architecture test passes with the two rows changed and no other.
2. `mercs_sim_depends_on_nothing` still passes.
3. The soak's fingerprint is unchanged.
4. The mixer's unit tests: two voices sum and clip as written, and a voice
   ends on its zero-length submission with its last buffer intact.
5. The archive-backed stream test: one weapon's `SFLX` resource through the
   voice stream and the mixer, every block's bytes crossing the boundary.
6. `--selftest` reports the null device on its audio line, and the requests
   the mission made.

### How it came out

All six hold. The architecture test passes with `cpal` on the client and
`mercs-formats` on `mercs-audio`; `mercs_sim_depends_on_nothing` passes; the
soak reports `0x9e337388dabe5152` over 327,630 steps, as before. The mixer's
tests and the archive-backed stream pass — resource 634's 252 blocks cross
the boundary as `[8192, 8192, 8192, 7680, 0]`. `--selftest` prints
`selftest: audio null device; 715 sound resources; 1 requests, 1 voices
opened, 0 refused, 0 missing, 1 live`. And `--audio-probe`, added for the
device without a flight, opened `ASUS VG289 (NVIDIA High Definition Audio),
48000 Hz, 2 channels, f32` and played the clan LRM's launch and the crash to
their ends.

**One finding on the way.** The crash `0xEE` names resource 238, which is a
`RIFF` wave, not an `SFLX` stream — a class the documents had as the ambient
emitter's alone. The one-shot path therefore reaches a wave image by a route
the recovered streaming loop does not describe; it is unread, and the client
plays a `RIFF` one-shot as plain samples at the file's own rate
(`mercs_audio::PcmBlocks`), labelled as host work.

## Related

- [ADR 0010: The windowing layer](0010-windowing-layer.md)
- The audio middleware interface
- [SNDS audio resources](../formats/snds.md)

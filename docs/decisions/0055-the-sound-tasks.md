# ADR 0055: the sound tasks

- Status: **Built**, 2026-10-15, unflown. **The number is a placeholder**
  (S8 took the next free, 0055); the coordinator numbers it at
  integration. No `RULE` version: nothing here reaches the simulation, a
  save or a recording.
- The decision is the owner's: asked (stage 1, Q21) whether to add a
  sound-task runner for the fire cards' crackle as a later task, "Yes."
  (design review notes, 2026-10-14).
  The rule it applies is recovered, in both Titanium builds.
- Wave 5 stage 2b, task S8. Beside [ADR 0011](0011-sound-device.md) (the
  sound device and its host work) and [ADR 0054](0054-effect-cards-and-scenery-images.md)
  (the fire cards whose sound this is).

## Context

A mission's resources start looping sounds through `TSK\0` chunks of type
4: the fire cards' `mecfire1` on `lut4` and `mcc1`, rain circling the
listener on `wol1`, `wol2` and `wol4`, the jungle on `wol3` and `wol5`, the
taxiing jets and the DropShips' engines on their paths, a helicopter's
rotor on every `AIRCRFTA`. This client ran none of them. The full reading,
the census and what carries each emitter are in
[the sound tasks](../behavior/sound-tasks.md); in short:

- the handler parses `"<node>;<range m>,<SNDS name>,<switch>"`, finds the
  node, and once a frame places a looping voice there, heard from the
  camera, on its own eight voice slots (8 to 15; the one-shots have 0 to 7);
- its level is `100 − m²/2,500` of the distance in metres, nothing at
  500 m, **quartered**; the range lets the voice go beyond it; the pan is
  the one-shots' law; the rate a fresh pitch-table draw every frame;
- a scripted block's four emitters turn on circles (type 2 tasks) about an
  anchor that the `SCRG` chunk moves to the camera's 164 m tile;
- the pause ends the voices, and they start again from their beginning.

## Decision

**Play them as recovered, in both presets.** It is the original's
behaviour this client lacked, so it is a recovery, not a departure, and
both presets take it.

- **The lever for none:** `MERCS_SOUND_TASKS=off` plays none, as before
  S8. No Options row: there is nothing to choose between but the original
  and silence.
- **Heard from the camera**, as the original's update reads the camera
  record: the cockpit eye, the outside camera from where it stands, and in
  a headset **the head** (the two eyes' mean about the cockpit eye, and
  their facing).
- **Held** with the mission menu, the pause key and a lost focus, as the
  mission music is (ADR 0053's rule): the voices keep their place and go on
  when the hold ends. One-shots keep their own hold (the menu and `P`).
- **The level is the effects' own**: the sound tasks share the original's
  effects level (`[0x1008B89C]`) with the one-shots, quartered. This client
  has no effects slider, so both play at the slider's full; **no Options
  row is added**, because the original has no level of its own for them and
  this client offers none for the effects they share.
- **The pan is the host's**, the owner's soft law (ADR 0011), as every
  placed sound's here; `MERCS_AUDIO_PAN=classic` gives the original's.
  **The host's falloff stand-in is not applied**: it stands in for a
  distance law the one-shots' path does not carry, and the sound tasks'
  path carries one, recovered.

Three departures, each forced or invisible, in
[the divergences](../divergences-from-the-original.md):

1. **The pitch draws come from the runner's own generator**, seeded by the
   scene's name. The original draws them from the simulation's shared
   table-random (`0x1005169C`), so each pass of each emitter moves the AI's
   random stream on; doing that here would make sound change the
   simulation, which no replay, `mission_fight` or the soak may see.
2. **The circles are exact.** The original steps each emitter along its
   tangent once a frame, which lands outside the circle and widens it by an
   amount that depends on the frame rate (a 10 s circle about five times
   its radius in ten minutes at 70 frames a second). Taken exactly, the
   radius stays the authored one.
3. **A pause holds** the loops, where the original ends them and starts
   them again from their beginning at the next pass. For a loop of rain or
   fire the two are hard to tell apart; the hold is the client's existing
   rule.

## Consequences

- 23 scenes carry sound tasks and 18 play them; the Solaris arenas'
  `crowd03` names nothing
  the shipped game can find and `iva1`'s windmills are an `SFLX` the
  file-image entry cannot open, so those stay silent, as in the original.
- **The one-shot pool is eight in the original, not sixteen** (`0x1000FBDA`
  opens it at 8): a correction to the audio middleware interface that this
  task records and does not act on. This client still gives the one-shots
  sixteen voices; whether to take the original's eight is the owner's call.
- The runner is `mercs-client`'s `sound_tasks`, over
  `mercs_app::sound_tasks::bind`, `mercs_audio::emitter` and
  `mercs_formats::sound_task`; the mixer carries eight more voices that
  loop and hold on their own (`mercs_audio::MIXER_VOICES`). Each mission
  logs `sound tasks: <scene>: ...`, and a flight's close the passes each
  task played.
- `sound_task_census` (mercs-app, archive-backed) keeps the census live.

## The windmills, and a destroyed object's tasks (W8, wave 5 stage 3)

Status: **Built**, 2026-10-15, unflown. A section of this ADR, not a new
number; no `RULE` version (sound reaches no save and no recording).

- **The windmills play, in both presets: a correction.** The owner's Q26
  of stage 2b: "Yes, and play them in classic as well. That's likely an
  oversight on the part of the developers that we'll fix." `iva1are1`'s
  three `windmill` tasks (keys 4, 13 and 22, the turbines' own "Wind Power"
  objects; range 50 km, switch 10) name 351, an `SFLX`, which the original's
  file-image entry cannot open. The host now decodes an `SFLX` whole for a
  sound task's voice (`SoundBank::file_sample`), and the runner plays it at
  the task's own level (the law, quartered), range and per-pass pitch, as
  every other. `MERCS_SOUND_TASK_SFLX=silent` keeps the original's silence;
  a divergences entry records it.
- **A destroyed object ends its tasks, in both presets: a recovery S8's
  runner lacked.** Read in both builds: the removal (`0x1005F301`; 8-bit
  `0x10046630`) ends every task on the dying object's list
  (`0x1005F1F2` → `0x100681A0`, each sent the destroy selector and
  unlinked; 8-bit `0x10046550` → `0x1004D070`), and a type 4 task's destroy
  arm lets its voice go. So a world sound task whose node is a static
  object (found through its collider and the runtime's static) is let go
  and never runs again once that object is destroyed: the windmill's sound
  stops with the turbine. **Not only the windmills**: 18 of the 62 shipped
  tasks stand on a static's standing placement (read off each resource's
  `GT\0\0` records): the three windmills, and the `jettaxi` and `longship`
  engines of 15 craft (jets, two helicopters, DropShips) on `lut4are3`
  (three), `bet4are2`, `iva2are3`, `iva4are3`, `wol1are3`/`4`/`5`,
  `mcc1are6`, `mcc4are4`, `mcc7are4`, `sig1are2`/`3` and `spa2are3`, each
  craft with 25 to 1,800 hit points. Before W8 a destroyed craft's engine
  went on sounding at its wreck; now it falls silent, as in the original.
  The fire cards, the scripted blocks' emitters and the `AIRCRFT*` actors'
  rotors stand on no static and are unchanged.
- **The turbines' blades** turn by a different task type (0); see
  [the spin tasks](../behavior/spin-tasks.md).

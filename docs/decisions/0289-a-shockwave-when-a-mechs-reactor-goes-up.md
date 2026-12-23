# ADR 0289: A shockwave when a Mech's reactor goes up (Enhanced)

- Status: **built, unflown** (2026-12-19). On by default in a game played, behind one Options row on the
  Graphics page's Display tab, *Explosion shockwave*, beside *Bloom* and *Heat glow and shimmer*. No `RULE`, no
  protocol, no save field, nothing in a recording: the simulation is only read.

## Context

The owner: "Could we create a mech explosion shockwave effect? (Screenspace displacement effect that expands out
from the explosion origin before fading out)." The renderer already moves the image in screen space for the heat
(ADR 0233's shimmer, `heat_shimmer.wgsl`), through a copy of the frame and a scissored pass at the end of the scene.
The shockwave is the same kind of pass with a different shape.

## Decision

1. **The event is the simulation's own.** A death calls `EffectPool::ignite`, which lays the wreck at the body and
   spawns the death effect (`DEATH_INDEX`, 13) there; a full pool refuses the effect but never the wreck.
   `crate::shockwave::Shockwaves::observe`, called from the client's step after the debris, takes every wreck new since
   the last step where a destroyed Mech stands (`mech_wreck_at`: a pilot's or an AI's Mech, its class a Mech's, within
   10 m of its place or its body's origin), and keeps a ring there with its tick. `ignite` also serves a vehicle's and a
   DropShip's death, and `smoulder` an emplacement's: none of those throws a ring, nor does a building's blast of the
   kind that blows up as a Mech does (category `B0`, the death effect with no wreck). Mechs only, as asked. The first
   look at a flight only learns the wrecks already lying. A replay steps the same simulation, and a net game's copy
   ignites the same death (`presented.rs`), so both see every ring a flight does. One number sizes a ring
   (`MECH_SIZE`, 1), so buildings and DropShips can follow with their own.

   *Why the wreck and not the effect*: the first build keyed the ring on the death effect, and a timing run with six
   deaths staged at once threw two (`PoolFull` for the rest: this map binds two slots to the death effect), as did a
   still of three; the wreck is laid every time.
2. **The ring** is a circle in the world, centred on the blast, projected to the screen: its radius grows at a fixed
   speed, a band either side of its edge is pushed outwards (the pixel under the band is read from nearer the middle,
   by a smooth bump that is zero at the band's edges), and its push falls to nothing over its life, `1 - t`, eased in
   over its first 0.06 s. The push is a share of the band's width on the screen, so a far blast pushes less, and is
   held at 3% of the view's height. A pixel moves only where the scene lies at or behind the ring's front (the
   nearest the band comes to the eye), so nearer geometry hides it; never on the cockpit's pixels, and never takes a
   cockpit pixel from where it moved to (the shimmer's rule, `COCKPIT_DEPTH`). The nearest four rings are drawn at
   once; the client keeps eight.
3. **Where it runs**: `Device::finish_scene`, after the heat shimmer and before the SMAA, the bloom and the render
   scale's scale-up, so it moves the scene at the scene's size and never the HUD, its panes or the menus. One copy of
   the rings' rectangle into the other frame texture and one draw of three corners scissored to it, its own GPU
   timer row (`shockwave`).
4. **When**: the desktop's Enhanced flight only, as the bloom (`compose_hardware`): not a headset's eyes (a screen
   warp in a headset is uncomfortable; the device also refuses a view of two side by side), not Classic's look, not
   the eight-bit look, and **not under *Less flashing***, read at once. A frame that does not let it, or asks for no
   ring on the screen, makes nothing and records nothing; before the first ring the pipeline is not even made.
5. **The levers** (`crate::shockwave`), settled as a flight is built over the Options row:

   | Lever | Default | Meaning |
   | --- | --- | --- |
   | `MERCS_SHOCKWAVE` | the row (on) | `off`/`0` off, `on` 1, a number scales the push |
   | `MERCS_SHOCKWAVE_SPEED` | 60 | metres a second the ring grows |
   | `MERCS_SHOCKWAVE_WIDTH` | 4 | metres either side of its edge the band reaches |
   | `MERCS_SHOCKWAVE_STRENGTH` | 1 | the push at its strongest, a share of the band's half width on the screen |
   | `MERCS_SHOCKWAVE_LIFE` | 1 | seconds until the push is nothing |

   A run under no settings (a self-test, a review) draws none unless `MERCS_SHOCKWAVE` asks.
   `MERCS_SELFTEST_SHOCKWAVE=<forward m>,<age s>[,<bearing>][;...]` stages deaths for a self-test's stills (through
   `ignite` and `observe`), each ring held that many seconds on; `MERCS_SELFTEST_SHOCKWAVE_START` stages them before
   the run instead, for a profile.

These defaults are a first look for the owner to tune, not a derivation.

## Amended 2026-12-23: a Mech killed in the air

The owner, after a flight: "if a mech is killed while airborne (using jumpjets) it's shockwave effect remains on it's
first still frame, looking like a mini-black hole floating towards the ground until it reaches the ground and then
plays it's full animation through ... the full shockwave should trigger in the air at the point that a mech dies if it
was airborne at the time." `observe` knew a wreck again by its handle and its place, and the simulation carries a
falling wreck's burn down with it (`EffectPool::burn_at`), so every step of the fall was a new death: a ring just born
each step, the older ones pushed out past the eight kept (another Mech's among them), and only the last, at the
landing, left to play. A wreck is now known by its handle however far it moves (`shockwave::Known`), and by its place
only when it has none, so a death throws one ring, where and when it happens, and a landing none. A death on the ground
is unchanged. Presentation only, as before: no `RULE`, no protocol, nothing in a recording.

## Amended 2026-12-23: a Mech standing before the blast

The ring tore the outline of a Mech between the eye and the blast: its hips and guns came out jagged and doubled (found in
the action shots of that day; the owner: "I do agree with the faults"). Each pixel read from where its push ended. Beside a
nearer Mech that place could be the Mech, so the sky took its colour; and the Mech's own pixels, moved where the shell passed
through it, took the sky's. A pixel's push is now
held to 0.7 of the way to the first outline along it, where a thing not wholly behind the blast begins or ends: it comes to
nothing at the outline and grows evenly from it, so nothing crosses, nothing is drawn twice, and the scene beside a Mech
only stretches. A ridge against the sky, wholly behind the blast, moves as before. (Stopping at the last of six fixed steps
short of the outline was tried first and drew the Mech's edge in repeated slices.) Before the blast and in it
only what lies like ground ripples: a Mech, a wall and a tree stand still, or a Mech's own paint stretched as the ring
passed through it. Only pixels a ring moves pay for the looks.

## Evidence

Measured on the RTX 3090 (2026-12-19), the self-test on `tra1scn1`.

- **GPU time** (`MERCS_SELFTEST_PROFILE=1`, the cockpit at 1920x1080 from a fixed camera over the player's start,
  10 s, rings held with `MERCS_SHOCKWAVE_LIFE=10000 MERCS_SHOCKWAVE_SPEED=2`, each case twice in reversed order):
  no ring, no `shockwave` row at all (no pipeline, no copy, no pass, two fewer timestamps a frame); one ring 80 m
  off, 20 m across, 0.029 and 0.028 ms (p95 0.035); the cap (six deaths staged, the nearest four drawn), 0.057 and
  0.056 ms (p95 0.062). With any ring: one copy of the rings' rectangle, one render pass, one draw of three
  corners a frame.
- **Classic unchanged**: Classic's self-test frames with the lever on and a death staged equal the frames of a build
  from before this record to the byte (cockpit, chase, pitched cockpit, the shell spike); two runs of the earlier
  build agree to the byte, and an Enhanced frame against Classic differs in 921,310 pixels (the control).
- **Enhanced with no ring** equals the earlier build to the byte; **less flashing** with a ring staged equals the
  option off to the byte; a ring 0.3 s on moves 32,612 pixels of the cockpit's frame against the option off.
- **The rings' first build** read the screen's scale from the matrix's entries, which carry the view's heading:
  at 248 degrees its rings were a third of their size. The scale is now the length of the matrix's rows, which the
  turn leaves alone, held by a test that turns the view.
- No recording's fingerprint can move: nothing here is in the simulation, and the ruleset and protocol are
  untouched.

## Not done

- Buildings, DropShips and other large blasts throw no ring yet (one number sizes it when they do).
- No sound or camera shake is added; the existing explosion, fire and smoke are untouched.
- Not flown; not timed on the GTX 960 or the M2.

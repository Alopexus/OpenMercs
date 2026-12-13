# ADR 0059: The space missions' sky, a starfield over the void

- Status: **Built, to fly**, 2026-10-19 (wave 5, stage 7, S10). The number
  is a placeholder; the coordinator numbers it at integration. The
  decisions are the owner's: his aside under Q11 of stage 6, his "both"
  for Classic, his "Yes." to spa3's fog, and Q12 ("open for you to
  experiment with") for the ice's sheen. Two corrections and one new
  drawing, all in both presets; the sheen's tuning is Enhanced's.

## Context

The owner, flying `spa1scn1` on stage 6's build: "the ground plane well
beneath the station is currently white on spa1scn1, but in the context of
this mission, we're out in space, so that ground plane beneath the station
should be black and star filled (and the rest of the sky should be full of
stars, with it being the void of space as well)". Asked whether Classic
takes it too: "both. It's a bug in the original so we'll fix it there too."

Stage 7's research read (`stage7-spa2-rotor-lrm-space.md`, section 4)
found three things, each read from both archives:

- **The white floor is a Titanium data fault on spa1 alone.** The engine
  draws the `SPAICE1` floor quad, 2 km under the deck, when `PLNT +0x48` is
  0. The 16-bit `spa1plt1` authors 0; the 8-bit `spa1plt1` authors 1, as
  `spa2plt1` and `spa3plt1` do in both archives. The 16-bit record is an
  outlier of the three (a planet's day length, radar floor and gate).
- **The original's space sky has no visible stars.** It is the black fill
  plus, in the 16-bit build only, `TL1STARD`'s seven painted panels on spa1
  and six on spa2 (nebulae, planets, the asteroid field, the sun). Its
  `SPA*STAR` placements are one-corner faces of colour 0: this project draws
  none of them, and the original at best black pixels.
- **spa3 authors white fog** (#FFFFFF) under its black sky.

## Decision

1. **spa1's floor is suppressed in both presets** (a correction), as the
   8-bit record has it: `mercs_app::ground::FLOOR_REPAIRS`, guarded by the
   record's fingerprint (the resource `spa1plt1` and an FNV-1a 64 of its
   whole `PLNT` chunk, `0x689c4d739af7daf3`; any other bytes keep their
   own gate). `MERCS_SPA1_FLOOR=authored` draws it as authored (the
   control). A map whose floor is not drawn takes no floor dressing (the
   client's `dressing::prepare`), so spa1, like spa2 and spa3, takes none.
   Drawing only: the support's fallback plane at `Y = 0` is not the quad
   and does not move, so no `RULE` version.
2. **A starfield at infinity on the space missions, in both presets** (new
   drawing, by the owner's word): `hardware/sky_stars.wgsl`, one triangle
   at the viewport's far depth, added where the world left the frame clear,
   writing no depth. It is drawn after the opaque world and before the
   original's dome, so Titanium's panels are kept over it, and it fills the
   void below the horizon as above it.
   - **Which missions**: read from their records, not their names
     (`sky_remade::space::is_space`): a `PLNT` gravity multiplier under half
     a g under a black (or unauthored) sky. In both archives' 68 maps only
     the three stations author it (19,660, 0.30 g; every other map 45,875
     and up). A random contract on a station's map takes it with the map.
   - **Stable**: a cube about the eye cut into 384 by 384 cells a face, a
     star or none in each, its place, light and colour from an integer hash
     of the cell (memory note `shader-hash-integer.md`).
   - **No shimmer**: a star is a small Gaussian at least a pixel's angular
     footprint wide (from the direction's derivatives), its light divided by
     its spread, so the light it adds is the same whatever pixels it falls
     across; the GPU test turns the view a fifth of a pixel at a time and
     holds the frame's summed light.
   - **Believable**: the number brighter than a light falls as its power
     -1.5, from a faintest just visible on black to a few near white (about
     180 stars in a 450 by 280 pixel patch of a 1080p frame; a median star
     peaks near 50 of 255 and the brightest saturate; tuned from a sheet of
     density 1 to 2 against light 2 to 4 over the first cut); colours
     from blue-white through white to orange, most near white; a broad band
     across the sky holds more of the faint ones.
   - Classic draws them as Enhanced does: Classic's look has no palette of
     its own in this build (the 8-bit remap is `MERCS_EIGHT_BIT`'s), so the
     stars are recorded before the device asks about Classic's look or the
     nearest fetch (`hardware::sky::record_sky`). The software rasteriser
     (the self-test's CPU frames) draws none, as it draws no remade sky.
   - `MERCS_SPACE_STARS=off` draws the black fill alone (the control); a
     number scales the density, `MERCS_SPACE_STARS_BRIGHTNESS` the light.
3. **spa3's white fog is removed in both presets** (the owner's "Yes."):
   a space mission's fog takes the void's colour, black, at its authored
   distances (`sky_remade::space::clear_fog` on the reach). That is how
   spa1 and spa2 already fog: their records author a density and no colour,
   which the reach takes as black, so under Classic their far station fades
   into the void, and spa3's now does too rather than paling to white.
   Under Enhanced none of the three is fogged (the fog tuning clears a zero
   authored density), so only Classic's spa3 changes. Black at the far
   distance reads right beside the other two stations; no fog at all
   (`MERCS_SPACE_FOG=none`) would draw spa3's far ice crisp to the far
   plane where spa1's and spa2's fade, and is kept as a lever.
   `MERCS_SPACE_FOG=authored` is the original's white (the control).
4. **Ice's sheen against the stars** (Enhanced; Q12): on a space mission
   the ice reflects the starfield's light, a dim cool blue-grey `#141c2a`,
   rather than the black fill (`ice_sheen::SPACE_SKY`), at strength 1.5
   (`ice_sheen::SPACE_DEFAULT`; 1 elsewhere). From a sheet of four colours
   (black, `141c2a`, `26334a`, `3a4a66`) at strengths 1, 1.5 and 2 on spa1
   and spa2: the colour moves the ice by a level or less, the strength by
   several (the far ice 8, 12 and 16 levels darker than with no sheen). At
   1.5 the glaze toward the horizon reads as polished ice against the void;
   at 1 it is faint, at 2 the far ice turns a dirty grey.
   `MERCS_ICE_SHEEN_SKY=<RRGGBB>|horizon` sets the colour it reflects on any
   mission, for review; `MERCS_ICE_SHEEN` still sets the strength.

## Consequences

- The space missions' Enhanced and Classic frames change: stars where the
  frame was black, spa1's white floor and its dressing gone, Classic's spa3
  fogged black instead of white, the stations' ice a little more glazed.
  With every lever at the old value (`MERCS_SPACE_STARS=off`,
  `MERCS_SPA1_FLOOR=authored`, `MERCS_SPACE_FOG=authored`,
  `MERCS_ICE_SHEEN_SKY=horizon`, `MERCS_ICE_SHEEN=1`) all three draw as the
  base to the pixel, in both presets; every other scene draws as before to
  the pixel.
- `mercs_render::device::SkyFrame` gains `space: Option<SpaceStars>`; a
  full literal of it needs the field.
- One draw a view on a space mission, a full-viewport triangle at far depth
  (nine cell hashes and up to nine Gaussian terms a clear fragment); no
  texture, no new binding in the other sky passes.
- Nothing reaches the simulation, a save or a recording; no `RULE` version.
- **Amended by [ADR 0074](0074-the-space-missions-celestial-images-remade.md)**
  (S11, a placeholder number): under Enhanced, Titanium's `TL1STARD` panels
  laid over these stars on spa1 and spa2 are drawn remade (the planets lit
  by the dome's sun, the nebulae as soft gas); Classic keeps the archive's.

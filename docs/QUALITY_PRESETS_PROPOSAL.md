# Proposal: graphics quality settings

Written 2026-10-30 for the owner to choose from, from the measurements of
the performance sessions of 2026-10-29/30 (item 17 of `REMAINING_TASKS.md`;
the details in design notes). Nothing here is built
yet except what the *Today* column says.

## The shape

- **One setting per install**, not per career: the R2 and the 3090 want
  different levels for the same save. It lives beside the display and sound
  settings, not in the career's ruleset (Classic / Enhanced / Custom), which
  stays about the game's rules and look.
- **Four levels**: Low, Medium, **High (the default)** and Max. Each sets the
  rows below; touching a row shows the level as *Custom*, as the ruleset's
  preset does.
- **Two settings stand outside the levels**: the render scale (a slider, with
  each level's suggestion) and the texture size (a VRAM choice, with the
  menu's estimate of the total VRAM the choices take).
- **The self-tests and the archive suites run at Max** with the render scale
  at 100%, so the frame-exact checks keep their meaning.

## The rows

Costs are GPU time on the GTX 960 (the R2) at 1920x1080 unless marked;
"each" means each saving was measured alone against everything on.

| Row | Low | Medium | High (default) | Max | What it saves | Today |
| --- | --- | --- | --- | --- | --- | --- |
| **Cockpit displays' refresh** (radar, MFDs, the dash's models; not the HUD, not the lamps) | 20 Hz | 30 Hz | 60 Hz | every frame | CPU: about 0.5 ms a frame at 60 Hz on the 3090 at 144 fps (0.84 ms of displays a frame now); on the R2 nothing while it runs under 60 fps, up to ~0.7 ms CPU and ~0.17 GPU at 30 Hz | to build; paced by the simulation's clock |
| **Remade textures** | original textures | remade | remade | remade | 4.4 ms (faces 2.7, ground 1.6) | lever `MERCS_TEXTURES` |
| **Ground variety and slope materials** | off | on | on | on | ~1.2 ms on the city's ground; more on open maps (to measure on out1scn1); the two levers measured the same 1.2, so one may gate the other: to check before counting both | levers `MERCS_TERRAIN_VARIETY`, `MERCS_SLOPE_MATERIALS` |
| **Shadows** | off | near (fewer cascades, shorter reach) | full | full | off: 3.15 ms; near: to re-measure (before the in-place fix it saved two thirds of off) | levers `MERCS_SHADOWS`, `_DISTANCE`, `_CASCADES` |
| **Blast shadows** (the cube a blast casts for its own light) | off | fewer taps | full | full | ~0.75 ms while a blast is on screen | to build (the lever's off case was measured) |
| **Cockpit's own lights' reach** | shortest | shorter | as now | as now | part of the practicals' 1.64 ms; a light past its reach adds nothing, so a shorter reach dims each light's edge | to build and measure |
| **Window glass response** (the facades' lit windows) | off | on | on | on | 0.15 ms | lever `MERCS_WINDOWS` |
| **Point lights** (explosions, shots) | on | on | on | on | 1.14 ms on the faces; kept, they carry the fight | — |
| **Ground noise** | baked | baked | baked | baked | 0.67 ms on out1scn1 | done, `2bbb442a` |

### Outside the levels

| Setting | Choices | What it saves | Today |
| --- | --- | --- | --- |
| **Render scale** (the world drawn smaller and scaled up; the HUD and menus at full size) | 50-100%; Low suggests 67%, Medium 80%, High and Max 100% | the R2 is fill-bound: 31 ms of GPU at 1080p against 16 at 720p (measured before the shadow fix; to measure again) | to build |
| **Texture size** (VRAM) | 2048 (default) or 1024 | **memory, not speed**: the city's maps 1792 to 448 MiB; the R2's GPU time did not move | lever `MERCS_TEXTURES_SIZE`; 1024 to come from the 2048 bake's second level, no new bake |
| **VRAM estimate** in the menu | — | — | to build: the textures already report their MiB; the ground noise is 64 MiB, the shadow maps and the interior's atlases are known sizes |

## What I suggest building first

1. **The display cap**, with its lever, at 60 Hz by default (High): the 3090's
   largest CPU item left in its quiet frame.
2. **The render scale**: the R2's largest lever by far.
3. **The setting and its menu** over the levers that exist (textures,
   variety and slopes, shadows, windows), then the rows still to build
   (blast shadows, the cockpit lights' reach), each measured on the R2 as
   it lands.

## For the owner to choose

- The levels' contents, row by row, or "as proposed".
- Whether Medium keeps full shadows (the R2's largest single feature after
  the render scale) and drops the variety instead.
- The render scale's suggestions per level.

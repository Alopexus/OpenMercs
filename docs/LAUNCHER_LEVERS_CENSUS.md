# What your flights set that the exe does not: the launcher's levers, counted

Written 2026-11-11 for the owner, as the first piece of item 1 in the plan of the next ten. Item 1 wants `mercs-client.exe` by itself to fly what `Fly-Fleet.ps1` flies. This is the list of what stands between the two, and it ends with four questions. No default has changed.

## The short answer

Your flights hand the client 96 levers under Enhanced and 33 more under Classic. Almost all of them repeat what the exe already does.

- **Five change the picture when left out.** The world dressing, the resolution, the remade textures, and two that make a flight wait for the dressing and the textures before its first frame.
- **One more matters and the test could not show it.** The remade world's sheets and models, which the launcher turns on for sig2 and 19 other maps and the exe never does.
- **One stops the exe starting.** `MERCS_PRJ`, the path to your install. That is the first-run setup.
- **The 33 Classic levers are the Classic preset's own columns.** A career begun as Classic gets them from its ruleset, and a test in the client already holds the launcher's block to the preset.

So the defaults to decide are few: the dressing, how the window opens, and the remade world. The textures you settled on 2026-11-11.

## How it was counted

**The list** is the environment of two of your own flights, as the launcher wrote it into each run's folder:

- Enhanced: `<flight-runs>\fleet-e-bet1scn1-20261110-204621\original\launch.json`
- Classic: `<flight-runs>\fleet-c-bet1scn1-20261110-003234\original\launch.json`

**What the exe does without each lever** was measured, not read. On the R2 the cockpit self-test flew once with every lever set, then once more for each lever with that one left out, 76 runs a scene. A run whose 16 stills match the first run's to the byte shows the exe's own default is the launcher's value. Three scenes: `bet1scn1` (the city), `gra3scn1` (a desert) and `sig2scn1` (the canyon). Each scene's first run was repeated and matched itself, so a difference is the lever's and not chance. The build is `83281057`, item 2's head.

**What that cannot see.** A self-test reads no `graphics.json`, so it shows the lever's default and not a fresh install's page; where those differ the table says so. The R2 has no headset, records no flights and holds no remade world packages, so those rows are read from the code. Three scenes are not 108: a lever that only acts on ice or in an arena was not exercised, and its row says "the same picture" only for the three.

## The defaults that differ

| What | The exe alone | Your flights | Where it is decided |
| --- | --- | --- | --- |
| The world dressing (trees, rocks, shrubs, grass, the city's props) | off: the Graphics page's row is off on a fresh install | on | a default to move |
| The window | 960 by 600, windowed | 1920 by 1080 | a first-run choice |
| The remade world textures | the lever alone draws the originals; the page's row draws the remade ones where the shipped maps are beside the exe | remade | settled, 2026-11-11 (ADR 0189) |
| The remade world's sheets and models | never: `MERCS_WORLD_ASSETS` is original unless asked | remade on sig2 and 19 more maps (lut3, lut4, lut6, tra1 to tra4, gra1, gra2, gra4, iva1, iva3, iva5, sur1, mou1, rec1, spa1 to spa3) | a default to move, and the talk you kept |
| Waiting for the dressing and the textures before the first frame | no: a flight starts and they arrive | yes, so a review's first frame is whole | stays as it is |
| Recording every flight | off: the page's row | on, into the run's folder | stays as it is |
| Your install's path | none, and the exe exits | `MERCS_PRJ` | the first-run setup |

Everything else is either the same value the exe has, a path a package already answers, or an instrument.

## What a package already answers

`tools/package-client.ps1` copies a built client and the folders it reads into one folder, and `bundled.rs` finds each beside the exe with no lever. On the share today those are:

| Folder beside the exe | What | Size |
| --- | --- | ---: |
| `remake` | the remade Mechs, the city's roof tiers and props | 124 MiB |
| `texture-cache-bc7` | the shipped texture maps | 888 MiB |
| `world-packages` | the remade world's sheets and models | about 530 MiB |
| `shell-environments`, `shell-music`, `soundtrack`, `sounds` | the shell's rooms and the music | in the tree |

The census confirmed the first of these on the R2: with `MERCS_REMAKE`, `MERCS_DRESSING_URBAN` and `MERCS_DRESSING_ROOFS` each left out the stills were the same, because the folders are beside that exe.

## Classic

The launcher's Classic block sets 33 levers the Enhanced flight leaves unset, and gives four more another value. They are the presentation's and the rules' Classic columns. In a real career the ruleset holds them: a career begun as Classic is Classic with no lever. `preset_restart.rs` has a test that reads the launcher's own script and fails if its Classic block and the Classic preset disagree on any column, so the two cannot drift. Nothing here has to move.

## Questions

1. **The world dressing on by default under Enhanced?** *Recommendation:* yes, where the packages are beside the exe, at the density you fly. It is the look you approved in every flight since October, and the Quality levels can then carry its density as a row if the 960 needs it.
> Yes.
2. **How should a fresh install open its window?** Today it is 960 by 600 in a window. *Recommendation:* the desktop's own resolution, borderless, with the Resolution row there to change it. That is what a player expects of a game in 2026, and the render scale now covers a slow card.
> Agree with recommendation.
3. **The remade world on by default under Enhanced, on the maps that have packages?** This is the rest of the talk you kept at stage 13. *Recommendation:* yes where `world-packages` is beside the exe, as the textures now work, and the original world otherwise. I would want your word on it map by map if any of the 20 is not ready to be the default.
> Yes.
4. **Does a fresh install keep recording off and start flights without waiting?** *Recommendation:* yes to both. They are review settings.
> Yes.

## The table

Every lever of the Enhanced flight. *Left out* is what the three scenes showed. *Kind*: `look` a drawing constant, `row` a Graphics page row, `rules` a ruleset column, `path`, `loading`, `headset`, `diagnostic`, `selftest`.

| Lever | The launcher's value | Left out | Kind | Note |
| --- | --- | --- | --- | --- |
| `MERCS_COCKPIT_MODE` | `active` | the same picture | row | the page's "next flight starts in"; Active is the default |
| `MERCS_DRAPE_LOCAL` | `on` | the same picture | look |  |
| `MERCS_DRESSING` | `on` | **bet1 differs, gra3 differs, sig2 differs** | row | **a fresh install has the world dressing off**; the launcher turns it on |
| `MERCS_DRESSING_BUDGET` | `2000000` | the same picture | look | the frame's triangle budget |
| `MERCS_DRESSING_GRASS_BURNT_FOREST` | `1` | the same picture | look |  |
| `MERCS_DRESSING_GRASS_DESERT` | `1` | the same picture | look |  |
| `MERCS_DRESSING_GRASS_GRASSLAND` | `4` | the same picture | look | `8` since round twenty-two, the launcher's and the exe's default alike (the owner's dense meadow, with the grassland's 1,600,000 grass copies a map, ADR 0201) |
| `MERCS_DRESSING_ROOFS` | `(a path)` | the same picture | path | the shipped roof props are found without it |
| `MERCS_DRESSING_SCALE` | `1.5` | the same picture | look | the owner's 1.5 |
| `MERCS_DRESSING_SNAGS` | `kept` | the same picture | look |  |
| `MERCS_DRESSING_TRANSITIONS` | `morph` | the same picture | look |  |
| `MERCS_DRESSING_URBAN` | `(a path)` | the same picture | path | the shipped street props are found without it |
| `MERCS_DRESSING_WAIT` | `1` | **bet1 differs** | loading | the props ready before the first frame, for stills; a game played lets them arrive |
| `MERCS_EIGHT_BIT` | `off` | the same picture | rules | the presentation's column; off under Enhanced |
| `MERCS_EMISSION` | `on` | the same picture | look |  |
| `MERCS_EMISSION_FOG` | `fogged` | the same picture | look |  |
| `MERCS_ENHANCED_HUD` | `1` | the same picture | rules | the presentation's column |
| `MERCS_FOG_CURVE` | `smooth` | the same picture | look |  |
| `MERCS_FOG_FAR` | `fog` | the same picture | look |  |
| `MERCS_FOG_TUNING` | `2.5` | the same picture | look |  |
| `MERCS_GPU_TIMERS` | `off` | not flown | diagnostic | off unless asked |
| `MERCS_ICE_SHEEN` | `1` | the same picture | look | 1 is the code's default; none of the three scenes has ice |
| `MERCS_LIGHTS` | `on` | the same picture | look |  |
| `MERCS_LIGHT_EXPOSURE` | `0` | the same picture | look |  |
| `MERCS_LIGHT_GATE` | `mesh` | the same picture | look |  |
| `MERCS_LIGHT_SPACE` | `srgb` | the same picture | look |  |
| `MERCS_LOG` | `(a path)` | not flown | path | where a run's events go; a game played writes none unless asked |
| `MERCS_MATERIAL_BLEND` | `off` | the same picture | look | off, as the exe has it |
| `MERCS_MATERIAL_BLEND_EDGE` | `0.5` | the same picture | look | read only with the blend on |
| `MERCS_MATERIAL_BLEND_LANDFORM` | `hills` | the same picture | look | read only with the blend on |
| `MERCS_MATERIAL_BLEND_REPEAT` | `23` | the same picture | look | read only with the blend on |
| `MERCS_MATERIAL_BLEND_TURN` | `on` | the same picture | look | read only with the blend on |
| `MERCS_MATERIAL_BLEND_VARIATION` | `0.2` | the same picture | look | read only with the blend on |
| `MERCS_OPENING_FADE` | `on` | the same picture | look |  |
| `MERCS_OPENING_FADE_PACE` | `even` | the same picture | look |  |
| `MERCS_PRJ` | `(a path)` | not flown | path | **the exe exits without it**: the first-run setup's job |
| `MERCS_RECORD_FLIGHTS` | `(a path)` | not flown | path | the page's row is off for a fresh install; the launcher records every flight for reviews |
| `MERCS_RELIEF` | `(empty)` | not flown | rules | empty: the ruleset's column decides, on at 20 under Enhanced |
| `MERCS_RELIEF_GROUND` | `on` | the same picture | look |  |
| `MERCS_RELIEF_RECIPE` | `7` | the same picture | look |  |
| `MERCS_RELIEF_STEEP` | `map` | the same picture | look |  |
| `MERCS_RELIEF_TEXTURING` | `5` | the same picture | look |  |
| `MERCS_REMAKE` | `(a path)` | the same picture | path | the remade Mechs' folder beside the exe is found without it |
| `MERCS_RENDER_OUT` | `(a path)` | not flown | path | where stills go |
| `MERCS_RESOLUTION` | `1920x1080` | **bet1 differs, gra3 differs, sig2 differs** | row | **a fresh install opens 960 by 600 in a window**; the launcher asks for 1920 by 1080 |
| `MERCS_SCENE_LIGHTS` | `authored` | the same picture | look |  |
| `MERCS_SELFTEST_DAMAGE` | `1` | not flown | selftest | read only by a self-test |
| `MERCS_SELFTEST_EXPLOSION` | `0,0,-100000` | not flown | selftest | read only by a self-test |
| `MERCS_SELFTEST_LOCK` | `scanned` | not flown | selftest | read only by a self-test |
| `MERCS_SHADING_DEBUG` | `off` | the same picture | diagnostic | off |
| `MERCS_SHEET_NORMALS` | `smooth` | the same picture | look |  |
| `MERCS_SHEET_STEEP` | `map` | the same picture | look |  |
| `MERCS_SHEET_VARIETY` | `on` | the same picture | look |  |
| `MERCS_SLOPE_MATERIALS` | `on` | the same picture | row | the page's ground variety row since ADR 0189; on |
| `MERCS_SLOPE_REPEAT` | `16` | the same picture | look |  |
| `MERCS_SLOPE_SEAM` | `smooth` | the same picture | look |  |
| `MERCS_SLOPE_SEAM_WIDTH` | `25` | the same picture | look |  |
| `MERCS_TERRAIN_EDGE` | `0.5` | the same picture | look |  |
| `MERCS_TERRAIN_HEIGHT_MATERIALS` | `1` | the same picture | look |  |
| `MERCS_TERRAIN_MACRO` | `1` | the same picture | look |  |
| `MERCS_TERRAIN_PATCHES` | `1` | the same picture | look |  |
| `MERCS_TERRAIN_SHAPE_MATERIALS` | `1` | the same picture | look |  |
| `MERCS_TERRAIN_VARIANTS` | `32` | the same picture | look |  |
| `MERCS_TERRAIN_VARIANT_TONE` | `family` | the same picture | look |  |
| `MERCS_TERRAIN_VARIETY` | `on` | the same picture | row | the page's ground variety row since ADR 0189; on |
| `MERCS_TERRAIN_VARIETY_DEBUG` | `off` | the same picture | diagnostic | off |
| `MERCS_TEXTURES` | `remade` | **bet1 differs, gra3 differs, sig2 differs** | row | **the lever alone draws the originals**; the page's row (ADR 0189) draws the remade ones where the shipped maps are beside the exe |
| `MERCS_TEXTURES_ACTORS` | `off` | the same picture | look | off, as the exe has it |
| `MERCS_TEXTURES_BUDGET` | `3072` | the same picture | look | 3,072 MiB is the code's default |
| `MERCS_TEXTURES_SIZE` | `2048` | the same picture | row | the page's size row since ADR 0191; 2048 |
| `MERCS_TEXTURES_WAIT` | `1` | **bet1 differs, gra3 differs, sig2 differs** | loading | the textures ready before the world goes up, for stills; a game played starts on the originals and binds them as they arrive |
| `MERCS_TEXTURE_COMPRESSION_SHIPPED` | `(a path)` | the same picture | path | the shipped maps; a package keeps them in texture-cache-bc7 beside the exe |
| `MERCS_TEXTURE_FILTER` | `linear` | the same picture | row | linear is the page's default |
| `MERCS_TEXTURE_MIPS` | `on` | the same picture | row | on is the page's default |
| `MERCS_VIEW_PITCH` | `centred` | the same picture | rules | the presentation's column |
| `MERCS_VR` | `off` | the same picture | headset | off unless asked; the launcher's -Case H turns it on |
| `MERCS_VR_BOB` | `cockpit` | not flown | headset | read only with a headset on |
| `MERCS_VR_EYE` | `1024x1024` | not flown | headset | read only with a headset on |
| `MERCS_VR_FADE` | `on` | not flown | headset | read only with a headset on |
| `MERCS_VR_GLANCE` | `replace` | not flown | headset | read only with a headset on |
| `MERCS_VR_HEAD` | `still` | not flown | headset | read only with a headset on |
| `MERCS_VR_HUD` | `on` | not flown | headset | read only with a headset on |
| `MERCS_VR_HUD_ANCHOR` | `head` | not flown | headset | read only with a headset on |
| `MERCS_VR_HUD_ONCE` | `on` | not flown | headset | read only with a headset on |
| `MERCS_VR_JOLT` | `cockpit` | not flown | headset | read only with a headset on |
| `MERCS_VR_LEAN` | `clamp` | not flown | headset | read only with a headset on |
| `MERCS_VR_RECENTRE_ON_RESUME` | `on` | not flown | headset | read only with a headset on |
| `MERCS_VR_SHOT` | `90` | not flown | headset | read only with a headset on |
| `MERCS_VR_VIGNETTE` | `off` | not flown | headset | read only with a headset on |
| `MERCS_WINDOWS` | `on` | the same picture | row | the page's window glass row since ADR 0189; on |
| `MERCS_WINDOW_TINTS` | `mixed` | the same picture | look |  |
| `MERCS_WORLD_ASSETS` | `original` | the same picture | look | **original unless asked**: the remade world's sheets and models, which the launcher turns on for sig2 and 19 other maps |
| `MERCS_WORLD_ASSETS_DIR` | `(a path)` | not flown | path | the remade world's packages, on the share |
| `MERCS_WORLD_ASSETS_SHEETS` | `relief` | the same picture | look | read only with the remade world on |
| `MERCS_WORLD_FAN` | `faces` | the same picture | rules | the presentation's column |
| `MERCS_WORLD_RENDERER` | `gpu` | the same picture | row | GPU is the page's default |
| `MERCS_WORLD_SHEET_LOD` | `on` | the same picture | look |  |

## Built from the answers (2026-11-12)

The three defaults the answers asked for are built
([ADR 0193](decisions/0193-what-a-game-played-draws-by-default.md)): the
world dressing on, a fresh install opening borderless at the desktop's
size, and the remade world drawn on the twenty scenes the flights draw it
on. Each moves for a game played and not for a run that reads no settings,
so the table above still describes what a self-test does with a lever left
out. Recording and the waits stay as they are. `MERCS_PRJ` is still to do.

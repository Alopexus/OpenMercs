# ADR 0191: The remade textures' size, and what the choices take of the video memory

- Status: **Built**, 2026-11-11, item 2 of the next ten,
  step 6. Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. A run with no settings file and no level named draws what it
  drew before. Unflown.
- Related: [the quality proposal](../QUALITY_PRESETS_PROPOSAL.md), *Outside
  the levels*; [ADR 0047](0047-remade-textures.md) (the remade
  textures and their shipped maps); [ADR 0189](0189-quality-levels.md) (how
  a row reaches its lever).

## Context

The proposal put two settings outside the levels: the render scale, built
as ADR 0186, and the texture size, "a VRAM choice, with the menu's estimate
of the total VRAM the choices take". Its row:

| Setting | Choices | What it saves |
| --- | --- | --- |
| Texture size | 2048 (default) or 1024 | memory, not speed. 1024 to come from the 2048 bake's second level, no new bake |

Three things stood in the way.

**A flight at 1024 baked every map.** `MERCS_TEXTURES_SIZE=1024` made a
flight look for each map's blocks under a key that names 1024, and the
shipped cache is baked at 2048 only. Finding none, the flight made each
texture from its recipe at 1024 and encoded it, minutes of work at a
mission's first load. The budget's lower tier, which a mission over
3,072 MiB falls to, went the same way.

**The launcher set the size.** `Launch-WorldReview.ps1` hands every flight
`MERCS_TEXTURES_SIZE`, and a lever wins over a setting, so a row could not
have moved it in the owner's flights.

**Nothing counted the memory.** Each part printed its own MiB in a run's
log and no place added them.

## Decision

**The setting.** `Graphics::texture_size`, `1024` or `2048`, 2048 by
default, and a file from before the row takes it. Outside the quality
levels, as the render scale is: a level leaves it alone.
`MERCS_TEXTURES_SIZE` over it, read through `graphics_settings::word` as
the levels' rows are. From the next flight. The row is "Remade textures'
size" under Detail, beside World textures.

**1024 is read from the 2048 maps.** Where a flight finds no blocks for a
map at its size, it looks for the map at twice the size and takes its
blocks from the second level on (`compression::find_made_lower`,
`Held::lower`). Each level of a BC7 map is encoded by itself, so the second
level and those below it are a whole map of half the side, and nothing is
made, encoded or written. The shipped cache and the player's own are both
read this way, so the traced maps a player's first start builds serve 1024
as well. The flight's BC7 line says how many maps came from a second
level.

**The first start still builds the 2048 traced maps** for a player whose
size is 1024 (`traced::build_size`): the list beside the shipped maps
names them at 2048, and those are what a 1024 flight reads from. Before,
the build looked for the list's maps at the flight's size, found none at
1024 and built nothing.

**The first start reads the window glass row.** The traced maps' build
read `MERCS_WINDOWS` from the environment alone, where a flight reads the
row under it since ADR 0189. With the row off the build would have made
maps a flight never looks for. It reads `graphics_settings::word` now.

**The launcher** leaves `MERCS_TEXTURES_SIZE` unset under `-Quality`,
unless `-TextureSize` names one, so a flight flown at a level takes the
page's size. Without `-Quality` it sets the lever as it always has.

**The estimate.** A line under the Detail rows: "Video memory these
choices take: about N MiB", and its three parts
(`Graphics::video_memory`). It counts what the page's rows change:

| Part | How it is counted | At High, 1920x1080 |
| --- | --- | ---: |
| The remade world textures | 42 materials (the most a mission's world draws, `mcc4scn1`'s) of three maps each, as BC7 blocks with their levels; none where the originals are drawn | 672 MiB at 2048, 168 at 1024 |
| The sun's shadow map | a layer a cascade and one for the blast's cube, 2048 a side, 32-bit depth; none with the shadows off | 64 MiB full, 48 near |
| The frame | two 8-bit colour textures and a 32-bit depth at the window's size, and the smaller set a render scale under 100 percent adds | 24 MiB |

It leaves out the Mechs, the cockpit, the world dressing and the archive's
own images, and the page says so. Those do not move with any row here, so
the figure is what a player gains or loses by a choice, not the whole the
card holds. A mission with fewer remade textures takes less: `bet1scn1`
draws 26.

## Measured

**On this PC**, `bet1scn1`'s self-test with the remade textures from the
shipped 2048 bake (`<lane-scratch>\quality\s2\stills\tex-2048` and
`tex-1024`):

| | 2048 | 1024 |
| --- | ---: | ---: |
| The world's 26 materials on the device | 443 MiB | 111 MiB |
| Maps read from a second level | 0 of 83 | 83 of 83 |
| Made, encoded or written | none | none |
| Ready before the world went up, in | 2.3 s | 2.4 s |

**On the GTX 960** (the R2 over SSH, 1920x1080, the census's `city` and
`fight`, two repeats, the second reversed;
`<lane-scratch>\frame960\results\20261111-013602-step6c\`), GPU busy,
ms:

| Case | 2048 | 1024 |
| --- | ---: | ---: |
| City, cockpit | 11.85 | 11.83 |
| Heavy fight | 30.58 | 30.60 |

Memory and not speed, as the proposal said. The R2's own cache already
held maps baked at 1024 from October, so its 1024 runs read those and not
a second level: the timing is of 1024 maps on the card, and the second
level's reading was proved on this PC.

**What it looks like.** 1:1 crops, 2048 beside 1024:
`<lane-scratch>\quality\compare\texture-size-ground.png` (the grass
under the cockpit, the worst case) and `texture-size-city.png` (the
buildings ahead). At 1024 the nearest ground is softer, at twice the
texel's size, and the repeat and the colour are the same. The buildings a
street away I could not tell apart.

## Checked

- **A run with no file and no level is unmoved**: `bet1scn1`'s 16
  self-test stills identical in RGB to the flight build `4d1788ae`'s.
- **Tests**: `the_estimate_follows_the_rows`,
  `the_maps_side_is_the_words_or_the_default`,
  `the_build_makes_the_maps_a_lower_size_reads_from`, the half-size
  blocks in `a_recipes_map_is_found_by_its_recipe_alone_and_is_its_texels_blocks`,
  and the row in the file's round trip. Client 1,496 passed, none failed,
  267 ignored. Clippy over the workspace and fmt clean.
- **The page**: the shell's self-test draws the row
  (`<lane-scratch>\quality\s2\shell-a\shell-options-graphics-rows.png`).
  That picture ends above the estimate's line, which no still shows yet.

## Consequences

- The budget's lower tier (a mission over 3,072 MiB at 2048) no longer
  bakes: it reads the second levels too.
- A 1024 map read this way is the 2048 map's own second level, a box
  average of it. It is not the texture the generator would make at 1024,
  which a player without the shipped maps still gets, made from the
  recipe.
- A map held at 4096 would now serve 2048 the same way. None is baked.
- The estimate's 42 is a count from October's census, written into the
  budget's test. If a later map draws more remade textures the figure is
  low, and `MOST_WORLD_TEXTURES` is the one place to change.

## A third size, 512, and what Low suggests (2026-11-11)

At the GTX 960's desk the owner wrote under Low: "I'd suggest perhaps
trying low with our remade textures at 512 by default maybe? That would
still look a lot better than the original textures."

**The row has three sizes**: 512, 1024 and 2048. A flight that finds no
blocks for a map at its size now looks one size up and then two
(`textures::LOWER_LEVELS`), so 512 reads the shipped 2048 maps' third
level as 1024 reads their second (`compression::find_made_lower` takes how
many levels down). Nothing is made or written. The traced maps' first-run
build follows: it makes the 2048 maps for a 512 player too.

**A level suggests a size**, as it suggests a render scale
(`Quality::texture_size`): Low 512, the others 2048. The size still stands
outside the levels, so moving it by hand leaves the level lit.

**Low keeps the remade textures**, and the window glass with them
([ADR 0189](0189-quality-levels.md), *After the owner's flight*).

Measured on the 960 at 1920x1080, Low's other rows as they are, two
repeats within 0.07 ms
(`<lane-scratch>\frame960\results\20261111-232859-low512a\` and
`20261111-235118-lownewa\`), GPU busy in ms:

| Low with | City, cockpit | Heavy fight | Video memory, at the most |
| --- | ---: | ---: | ---: |
| the original textures (as flown) | 5.20 | 13.27 | none |
| the remade textures at 512 | 6.01 | 14.59 | 42 MiB |
| at 1024 | 6.05 | 14.67 | 168 MiB |
| at 2048 | 6.05 | 14.70 | 672 MiB |

The remade textures cost Low 0.8 ms in the city and 1.3 in the heavy
fight, on the ground and the faces, and the size costs no time, as at
High. On bet1 at 512 this PC's flight read 78 maps from the lower levels of
larger ones, 26 MiB on the device in place of 103, with none made.

The sheets: `<lane-scratch>\menus\compare\low-textures-cockpit.png`
and `low-textures-chase.png`, Low with the original textures over Low with
the remade ones at 512.

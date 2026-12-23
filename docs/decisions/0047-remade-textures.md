# ADR 0047: Remade textures: recipes committed, images cached, keyed by pixels

- Status: **Proposed**, 2026-10-03, drafted with task T3 of
  the Enhanced world and VR plan
  (stream T). Wave 3's T5 remakes the sky (decision 13, `MERCS_SKY`,
  off). The generator and the ground family's recipes are built;
  wave 2's T3m added the metal-panel, vehicle-prop and paved recipes
  (decision 8), and T3f the structure map (decision 9) and the facade and
  signage recipes. **Wave 2's T4 draws them in flight** (decision 10),
  through F4's material slots, under `MERCS_TEXTURES=remade`, off by
  default; **built, not flown**. **Wave 3's T4a** gives the archive actors
  the remade albedo on the stage (decision 11), and **T3e adds what
  glows** (decision 12, the owner's answer 4 to wave 2); both **built, not
  flown**. The
  direction is the owner's (*The owner's answers*, 2026-10-02, answers 8 and
  9). The option's default and lever below are proposals for his review.
- Extends [ADR 0043](0043-remade-mechs.md) (remade packages carry no archive
  numbers; the map convention) and [ADR 0019](0019-the-ruleset-switch.md)
  (the presentation group). The resident world renderer is ADR 0045 (stream F).

## Context

**The owner asked for every texture in the game remade**, at much higher
resolution, with PBR maps, seamless where the original tiles, and used under
an Enhanced texture option. He chose **freer, more realistic materials** over
faithful reinterpretations. Each new texture takes its original's role and
broad colour, and keeps the original's layout only where the layout carries
meaning: signage and markings, and a facade's window and door rhythm. **2048²
is the default and 1024² the lower tier**, which a standalone headset will need.
The scope is everything but the remade Mechs, including the archive Mechs'
own textures.

Four facts decide the shape.

**1. The images are too large to commit.** About 1,500 unique textures, three
maps each, at 2048² is tens of gigabytes. A recipe is about a kilobyte.

**2. A remade texture cannot name its original by number.** ADR 0043 keeps
archive identifiers out of remade work, and one image can carry several
`CEL` identifiers. T1 defined a key from the image's decoded pixels instead
(`mercs_texgen::key`, `docs/design/texture-census.md`): SHA-256 of a domain
string, the dimensions and the RGBA with the colour table applied. The
loader computes it when it binds an image, and the census and the families
table (T2) are keyed by it.

**3. The original is in the player's archive, not in this repository.** A
recipe takes measurements from its original (a few colours, a spread) and,
where the original is keyed, its alpha mask at generation time, from the
player's own archive. It never carries pixels.

**4. Ground textures are seen at landscape scale.** One repeat of a ground
image spans 30 to 150 m in the missions. The floor repeats every 54.6 m in
60 scenes, 117 m in 8 and 164 m in the 40 with no `SKYGND.PAR` record
(`docs/formats/environment-parameters.md`). Terrain sheets measured per
face put most ground images between 8 and 270 m a repeat, median about 50 m
(the table is in `docs/design/texture-generator.md`). A 2048 texel map is
therefore 2 to 7 cm a texel, and a photograph-like close-up of grass blades
at that scale would show blades metres long.

## Decision

### 1. Recipes are committed; images are generated into a cache

**`mercs-texgen` holds one recipe per original**: `recipes/<family>/<NAME>.json`,
compiled into the crate. The 41 ground recipes are committed. **A recipe is
a material description**: a base pattern and a stack of layers from a small
vocabulary (fractal, ridged and Voronoi noise, scattered pebbles and blades,
wind ripples; blended, stacked or carved), each layer with a colour ramp, a
height and a roughness. The format is versioned (`format: 1`) and refuses
unknown fields. `docs/design/texture-generator.md` describes it.

**The images are generated, never committed.** The proposal for T4: the
client generates a texture's maps on first use (or at install, or from the
options screen in one pass) into a per-user cache, at the size the machine's
tier chooses. The cache is keyed by
`<pixel key>/<size>/<recipe digest>`. `Recipe::digest` hashes the generator's
version, the format and the parsed recipe, so a changed recipe or generator
regenerates and a reformatted file does not. Generating the 41 ground
textures takes about a minute at 2048 and 15 seconds at 1024 on the owner's
machine (16 threads).

### 2. Deterministic: the same recipe and size give the same bytes anywhere

A cache must not depend on the machine that filled it, and two players'
textures must not differ. So the generator uses **integer hashes for every
random choice and only IEEE basic arithmetic** (`+ - * /`, `sqrt`, `floor`)
for every float, which rounds the same everywhere. It calls no
transcendental function, because `sin` and `powf` round differently by
library and by GPU (memory note *shader-hash-integer*). Tests enforce each
part:

- a source scan refuses any transcendental call;
- the bytes are equal on 1, 3 and 7 threads;
- one recipe's bytes at 32² are pinned to a SHA-256, equal in debug and
  release builds. A generator change that moves them must raise
  `GENERATOR_VERSION`.

A full 2048 run repeated byte for byte: 123 of 123 maps.

**Not yet shown:** the same bytes on a second machine. The pinned test is
the check. It should be run on another machine (the Android build PC, or the standalone
headset's toolchain) before the cache format is relied on.

### 3. The maps follow the remade Mechs' convention

Albedo is sRGB, with alpha the original's mask, or 255 where the original is
opaque. The normal map is tangent space, **+Y** (OpenGL, as Blender bakes
and glTF expects), with V running down the image; flat is `(128, 128, 255)`.
ORM is glTF's packing: red occlusion, green roughness, blue metal. All are 8-bit
RGBA, as `tools/remake/bake.py` and `material.py` write a Mech's and
`hardware/remade.rs` binds them, so F4 and T4 bind both the same way.

### 4. A remade texture keeps its original's broad colour and tonal range

The generator scales the albedo, channel by channel, until its mean is the
families table's measured broad colour. With `spread` set, it first scales
every texel's difference from the mean until the luma standard deviation,
measured at the original's 128-texel scale, is the original's. Every ground
recipe sets both, and their ramps are built from the original's 10th, 50th
and 90th luminance percentiles (`mercs-tool texture-remake` writes them to
`originals.csv`). **The structure is new**: no ground texture's layout
carries meaning (T2 found none), so nothing is traced from the original.

### 5. Seamless where the original tiles, and the alpha kept where it is keyed

Every pattern is periodic over the tile. Each lattice is a whole number of
cells across and its indices wrap, so a recipe tiles at any size. Every
reached ground image is tiled by its faces (T1's census). A keyed original's
mask is carried to the new size through a signed distance to its edge, cut
with a one-texel ramp, so the edge follows the contour and not the texel
staircase. A graded one is interpolated. Both wrap where the original tiles.
None of the ground family is keyed; tests cover both paths for the families
that are.

### 6. An Enhanced texture option, off until each family is reviewed

**Proposed:** a new entry in ADR 0019's presentation group, *Textures:
original or remade*. Classic draws the original's. Enhanced also draws the
original's until the owner has reviewed a family (T6). Then that family's
recipes go live under the option. The lever for a flight is
`MERCS_TEXTURES=original|remade`. The software renderer always draws the
original's, as it does for the remade Mechs. An image without a recipe, or a
recipe whose original is not found by key, draws the original's and says so
once in the log.

### 7. Derived work stays private

A remade texture is derived from an original image: its colours and spread,
and its mask where keyed. As ADR 0001 and ADR 0043 require, the recipes stay
in this private repository and go through the legal review with everything
else before any publication. The generated images are never committed or
distributed. Each player makes them from their own archive.

**Shipping the compressed maps: option (b)** (the owner's Q20,
2026-10-15: "agreed. (b) seems like the right way to go"; P7, a placeholder
note for the coordinator to fold). The release's shipped BC7 cache (decision
10, *Shipped with the game*) holds only the maps whose recipe traced none
of the original's pixels: 218 of the 374 at 2048. The 156 that trace them (a
keyed mask, a facade's or a sign's layout: 52 recipes in 40 scenes) are never
shipped. The bake lists them, and each player's client builds them once from
his own archive. This decision stands for those 156. The shipped 218 carry
the original's measured colours, as every recipe does, and go through the
legal review with the recipes before any release.

### 8. A made thing keeps the layout that says what it is (T3m, proposed)

The metal-panel, vehicle-prop and paved recipes (T3m,
project notes) are realistic
materials at real-world scale (the owner's answer to question 1 below), and
keep three kinds of layout besides the road markings T2 marked:

- **a weapon face's bores** (the `SWEPMP*` launchers, the `SWEPGH*` gun
  ports, the vents): the number and places of the tubes are the object, so
  they are kept as measured from the original;
- **an armour plate's motif** (the six `PLATE*1`-`6` designs): kept as the
  plate's pressed ribs and grooves, so the 48 plates stay six designs in
  eight paints rather than one;
- **a cladding's bands** (`UTRWLD*`, `ITRWLD*`): the bands' places and colours
  are read from the original's rows (or columns).

Everything else on those surfaces is new: welded seams, rivets, paint chipped
to bare steel, grime, rust, camouflage. Bare steel carries the ORM's metal
channel (blue), which the generator now writes. The layout is measured from
the original into the recipe as shapes in tile units, never as pixels.

### 9. Where the layout carries meaning, it is traced from the original

The facades' window and door rhythm and the insignia's pictures are kept;
their materials are new (the owner, answers 8 and 6: freer, realistic
materials, at real-world size). A recipe's optional `structure` names
**regions** (wall, glass, frame, a ledge, the paint of an emblem) by key
colours and, where colour cannot tell, by rectangles in the original's
texels. The generator traces the map **from the player's own original when
it makes the maps**, as it carries a keyed original's mask: each texel to
its nearest key, carried to the new size on the texel grid (facades) or
along its outlines (pictures), with a bevelled height and, where the recipe
asks, the original's own shading. The recipe holds measurements (colours
and rectangles), never pixels, so decision 3 stands.

`docs/design/texture-generator.md` describes it. Every new field is
optional and left out of the serialisation when absent, so no ground
recipe's bytes or digest moved and `GENERATOR_VERSION` stays 1; a second
recipe pins the structured bytes. With it came the `courses` pattern;
`streaks` and the metal channel are T3m's (decision 8), which both waves
built and the merge kept once: the two `streaks` were the same noise to
the bit, so every recipe of both families kept its bytes. A structure
region may set the metal too.

**Recorded with it:** on 98% of the vertical facade faces texel V rises
with height, so a facade image's first row is at the ground; the review
sheets draw facades that way up. `ROOF1`–`ROOF6` are not roofs but the
city towers' crown bands, drawn near-wholly clear on the device; they have
no recipe until how the original draws them is read from the binary.

### 10. In flight (T4): a cache, a flight that does not wait, a budget

**Built 2026-10-03, not flown.** `crates/mercs-client/src/resident_world/textures.rs`,
`mercs_texgen::cache`, `mercs-tool texture-cache`; F4's slots
(`hardware/world_materials.rs`) take a material after the world is up.

- **The lever**: `MERCS_TEXTURES=original|remade`, the original's when
  unset, so nothing of it runs by default and every frame is today's
  (measured: 52 frames over three maps, both presets and both world
  renderers, identical to the base build). It is a machine lever read when
  a mission's world goes up, as F4's mips and light levers are; decision 6's
  Presentation entry is not built (question 9). `MERCS_TEXTURES_SIZE` is
  2048 by default, 1024 the lower tier.
- **Only the GPU world renderer draws them, under the linear filter** (ADR
  0045 section 8). With the CPU stage the client logs that the remade
  textures need `MERCS_WORLD_RENDERER=gpu` and the linear filter, and draws
  the originals; under the nearest fetch (Classic's) it logs that too. So
  Classic draws the originals whatever the lever says.
- **What is dressed**: every image the GPU world draws (the world's faces,
  the backdrop's and the floor) whose key has a recipe, the most-drawn
  first. An image only an actor binds is drawn by the stage, which takes no
  material, and keeps its original: on `sig2scn1` 132 bound images have a
  recipe and 19 of them are drawn by the GPU world (decision 11 since gives
  the archive actors' images their albedo on the stage). `ROOF1`–`ROOF6` and the
  families without recipes keep theirs. **F4's emission map stays empty**:
  what glows rides in the ORM's alpha (decision 12).
- **The cache**: `%LOCALAPPDATA%\OpenMercs\texture-cache` on Windows
  (`$XDG_CACHE_HOME/openmercs/texture-cache` or `~/.cache/...` elsewhere,
  `MERCS_TEXTURE_CACHE` another), one file a texture at
  `<pixel key>/<size>/<recipe digest>.maps`: a checked header and the three
  maps, written beside its place and renamed. A changed recipe, generator
  or size misses and is made again; nothing stale is read. It can be
  deleted at any time.
- **A flight does not wait.** The mission starts on the originals; a thread
  reads each texture from the cache or makes it (on half the machine's
  threads, so the frame keeps the rest), makes its levels and puts them on
  the device, and the frame's first pass binds one a frame, at the cost of
  a bind group. Chosen over a first-launch pass because a mission's set is
  small (a median of 3 textures, at most 42) and made in seconds where the
  whole game's would be minutes, and over a stalled start because a cold
  2048 set takes up to half a minute. When the frame itself uploaded a
  material it cost that frame 20 to 100 ms, which is why the upload moved
  to the thread. `MERCS_TEXTURES_WAIT=1` makes them all before the world
  goes up instead (the self-tests and the standard run, whose frames must
  hold them), and `mercs-tool texture-cache <prj> <scenes|all>` fills the
  cache ahead of a flight with its progress.
- **The budget**: `MERCS_TEXTURES_BUDGET`, 3072 MiB of maps a mission by
  default. Over it at its size, a mission takes the lower tier; over it at
  that, its least-drawn images keep their originals. The log says which.

**Measured** (the owner's machine, 16 threads, others using 15-19% of the
CPU): per mission, the textures the GPU world draws, the time to make them
into an empty cache, the cache's bytes, and the maps' GPU memory with their
levels, uncompressed as built and block-compressed at a byte a texel:

| | textures | made, 2048 | made, 1024 | cache, 2048 / 1024 | GPU, 2048 | GPU, 1024 | block-compressed, 2048 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sig2scn1 | 19 | 22.9 s | 5.7 s | 912 / 228 MiB | 1,216 MiB | 304 MiB | 304 MiB |
| lut4scn1 | 12 | 13.1 s | 3.2 s | 576 / 144 MiB | 768 MiB | 192 MiB | 192 MiB |
| bet1scn1 | 26 | 32.2 s | 7.9 s | 1,248 / 312 MiB | 1,664 MiB | 416 MiB | 416 MiB |
| mcc4scn1, mcc7scn1 (the largest) | 42 | | | 2,016 / 504 MiB | 2,688 MiB | 672 MiB | 672 MiB |

From the cache, a texture reads in 0.02-0.04 s and its levels take about
0.2 s; `sig2scn1`'s 19 are ready in 3 to 4.5 s with `MERCS_TEXTURES_WAIT`.
Over all 108 scenes, 68 dress at least one image (median 3); 126 distinct
textures cover the game, 5.9 GiB of cache at 2048 and 1.5 GiB at 1024. The
standard run's figures are in `docs/perf/world-renderer.md`, *T4*.

**Block compression is built, and on by default** (2026-10-11, the
owner's answer to question 7; he judged the look from the review images
the same day and asked for it on). It is not the card's memory
that asks for it: Windows charges a client's GPU memory to the machine's
commit, and the owner's machine runs close to its commit limit
(`docs/perf/load-settle.md`). Every material map goes on the device as
BC7 (`hardware/compression.rs`); `MERCS_TEXTURE_COMPRESSION=off` uploads
them as they were:

- **The encoder** is `block_compression` 0.10 (MIT), its CPU encoder alone
  (default features off, `bc7`; it brings `bytemuck`, already in the lock).
  Its "very fast" BC7, the alpha variant where a map's alpha varies, takes
  about 0.7 s a 2048 map with its levels on 16 threads.
- **Where it applies.** Only on a device with `TEXTURE_COMPRESSION_BC` (the
  device asks for it where the GPU has it), on maps whose sides are
  multiples of four, and in the two formats with a BC7 twin. Everything
  else uploads as before.
- **The levels** are the uncompressed chain's, each encoded on its own; a
  level under a block is padded by its edge.
- **Once a machine.** The blocks are kept beside the texture cache, in
  `texture-cache-bc7` (outside its prune), keyed by the levels' bytes and
  the encoder's settings.

On `sig2scn1` at 2048, 1,343 MiB of maps become 336. The machine's commit in
flight falls from 4.73 to 3.42 GB above idle, and the load's peak from 5.02
to 4.12. The first load encodes 57 maps in 41 s; later loads read all 63
from the cache. With the lever off every self-test frame is identical; with
it on, the GPU world's frames change by 0.14 to 0.63 levels on average
(PSNR 42.5 to 53.2 dB). The largest differences are single texels of
gravel, not a visible change at 1:1.

A mission's first flight on a machine pays its maps' encoding (about
40 s on `sig2scn1`), and every later flight reads them. To fill the
cache ahead, `mercs-client --probe world` with the flight's levers and
`MERCS_TEXTURES_WAIT=1` makes one scene's (its first upload is the
flight's own).

**Kept per map, by its bytes, and shared by every map that holds them**
(P5, 2026-10-13). A file's key is the encoder's version, the format, the
shape and every byte of the map's levels; no material or scene enters it.
The owner's first `bet1scn1` flight under BC7 encoded 75 of its 81 maps:
the six it read are RUBBLE's and SSMETSUC's three maps each, the only two
materials it shares with `sig2scn1`, whose maps were encoded on
2026-10-11 (the cache's files by date, matched to the keys
`MERCS_TEXTURE_COMPRESSION_TRACE=1` names). The texture cache holds the
uncompressed maps, so a texture read from it is still encoded the first
time it goes on the device as BC7. Into an empty directory
(`MERCS_TEXTURE_COMPRESSION_CACHE=<dir>`) the 81 took 58.4 s, 0.6-1.0 s a
2048 map, while the client used 13.7 of the machine's 16 threads on
average (11.3 at the least, a one-second sample, other work beside it): the
encoder's strips already fill the machine, so more threads would give it
little, and the load's mostly single-threaded 8 s before it on
`bet1scn1` (the textures' levels 3.5 s of it, at 1.5 threads) are all that
running it beside them could hide. The bytes are
the encoder's whatever runs it; nothing here changes a texel. Both levers
are instruments.

**Shipped with the game** (P6, 2026-10-14; a placeholder section for the
coordinator to fold). The owner's Q27: "could we precalculate that and
include it with what we package up and distribute for the final release"
decides that no player's first flight pays the encode.

- **The blocks are the machine's to share.** The encoder encodes each 4x4
  block alone with IEEE `+ - * /`, `sqrt`, `min`, `max` and `abs` (its
  `bc7` and `common` sources call nothing else and dispatch on no CPU
  feature), and Rust does not contract to fused multiply-adds, so a block's
  bytes are the same on any x86-64 or ARM machine. Tests: committed
  recipes' maps encoded on 1, 4 and every thread, twice, byte for byte, with
  a one-texel control; and a pinned digest of a fixed map's blocks, which
  is the second machine's check (not yet run on one).
- **Keyed by the first level** (key layout 2, `MBC7` version 2): a SHA-256
  over the key's, the encoder's and the levels' rule's versions, the shape,
  whether the map is colour and keyed, and its first level's bytes. The
  reduced levels are the client's `mip_chain` of those, which reads `powf`
  and so could differ in a last bit with another machine's C runtime;
  keying by the first level keeps the shipped blocks found there, and a
  found map no longer builds its levels at all (P5's finding 10). The
  levels' rule is pinned by its own digest, and a change to it must raise
  `CHAIN_VERSION`. A first-layout file never reads.
- **Read first from the shipped cache**, `texture-cache-bc7` beside the
  executable (or `MERCS_TEXTURE_COMPRESSION_SHIPPED`, `off` for none), then
  the player's, then encoded and kept in the player's; never written to the
  shipped folder. The flight's log says once how many came from each.
- **Baked** by `mercs-client --probe bc7-bake <scene>` with
  `MERCS_BC7_BAKE_OUT=<folder>`: the GPU world's jobs as a flight under the
  same levers plans them (the budget's size, the slope and blend pairs, the
  window lever), for the archive's world and for the remade world assets',
  each map from the texture cache, listed as the device takes it, and baked
  with the client's own key and encoder; a manifest per scene. In the
  client and not `mercs-tool`, because the jobs, the materials and the
  levels are the client's code. The review launcher takes
  `-ShippedTextures <dir>` and `-ProbeName bc7-bake -BakeOut <dir>`.
- **Its size** (the owner's flight levers, 2048): 374 maps from 125
  recipes over the 68 scenes that draw a remade texture, 2,091,586,024
  bytes (1.95 GiB), each encoded once; the largest scenes, `mcc4scn1` and
  `mcc7scn1`, hold 129 maps (688 MiB) each. No scene takes the lower tier
  under the default budget. The 1024 tier is a second pass of about a
  quarter of that (P6's report has the figure). With it, `bet1scn1`'s first
  flight encodes none of its 81 maps, and its frames are the base's to the
  pixel.
- **What decides a map's bytes**, and what the shipped cache covers: the
  committed recipe and generator (yes); the texture size, 2048 by default
  and 1024 under the budget or `-TextureSize 1024` (2048 baked, 1024 a
  second pass); the player's original image where a keyed or structured
  recipe traces it (yes for the 16-bit archive the bake read; another
  archive's pixels miss and encode); the window lever (on, the default);
  the slope materials (on in the launcher) and the material blend (off);
  colour and keyed (in the key). Not the light space: the sRGB and linear
  BC7 formats take the same blocks, and the format is not in the key.
  Classic draws the archive's images and compresses nothing.
- **Decision 7: option (b)** (the owner's Q20, 2026-10-15). Only the
  maps that trace none of the original's pixels ship. The 156 that do (the
  manifest's `traced_from_the_original`) are listed and built by each
  player's client from his archive (*Smaller, and the traced maps at the
  player's*, below). The bake's output stays on the share, never in git.

**Smaller, and the traced maps at the player's** (P7, 2026-10-15; a
placeholder section for the coordinator to fold). The owner's Q20 and Q21:
option (b), the 2048 set alone, "Can we reduce the amount of space that the
textures require on disk without compromising too much on quality ... Some
mild compression is fine."

- **The bake splits.** `--probe bc7-bake` bakes only the maps that trace
  none of the original's pixels. A traced map is keyed (`compression::key_of`)
  and listed in the scene's manifest with what the player's build needs
  (its recipe, slot, colour, keyed, and the pixel key of the original it
  traces), never encoded or written. After every scene the folder is
  **sealed** (`resident_world::textures::traced::seal`): every scene's
  traced maps go into `traced.json` (one scene a map, chosen so that as
  few worlds as can be are assembled to build them), and the blocks of any
  map some scene marks traced are taken out, so no traced map's key is ever
  in the shippable set (tested). The keys are P6's: bet1scn1's 81 are the
  same 24 shipped and 57 traced.
- **Packed, lossless.** Each shipped map is `<key>.bc7z`: the plain file's
  header under its own magic (`MBC7Z`, layout 1), then the blocks as one raw
  deflate stream (`miniz_oxide` at its highest level; already in the lock
  through `png`, now a direct dependency of the client). A flight unpacks it
  to exactly the header's length, or reads nothing and goes on to the
  player's cache and the encoder. The blocks on the device are the
  encoder's, so every frame is the same. A plain `.bc7` in the shipped
  folder still reads (P6's bakes), and the player's cache stays plain.
  Each flight's BC7 line says how many maps it unpacked and the bytes.
- **The traced maps, once, from the player's own game files.** There is no
  installer, so it runs where a player starts: **the shell**. At its start,
  when the remade textures are chosen and the shipped folder lists traced
  maps the player's cache lacks, a thread on half the machine's threads
  builds them, its bar drawn along the foot of the screen ("Preparing
  remade textures from your game files: 37 of 156"). It assembles each
  listed scene's world from the archive, takes the image under the listed
  pixel key as the original, makes the recipe's maps through the texture
  cache and encodes them under the flight's own key into the player's
  cache. It skips what the cache holds, writes each map whole and renames
  it (so a quit leaves only maps that read), stops after the map in hand
  when a mission launches, and takes up again when the mission returns.
  `mercs-client --prepare-textures` does the same with a bar on the
  console, and the review launcher's `-PrepareTextures` runs it before its
  run. A player whose image differs from the bake's makes his maps under
  his own key, which is what his flights look for, and a note beside his
  cache counts them as built. **A flight never waits on it**: a traced map
  missing at a flight is encoded as before P6, one line names it, and the
  flight's BC7 line counts them.
- **Measured before building** (scratch tooling, nothing in the lock; the
  218 untraced maps of P6's 2048 bake, 1,219,159,768 bytes plain; errors on
  the first level against today's BC7 decode and against the uncompressed
  source, where today's BC7 is 34.8 dB against the source overall):

  | candidate | shipped | of plain | against today's BC7 | needs |
  | --- | ---: | ---: | --- | --- |
  | deflate (zlib 9) | 647.5 MB | 0.531 | identical | nothing new (built, `miniz_oxide`) |
  | lz4 HC | 666.2 MB | 0.546 | identical | `lz4_flex` |
  | zstd 19 (22 with a long window: the same) | 576.5 MB | 0.473 | identical | `ruzstd` or `zstd` |
  | brotli 11 | 547.6 MB | 0.449 | identical | `brotli-decompressor` |
  | xz 9e (LZMA2) | 537.9 MB | 0.441 | identical | `lzma-rs` or `xz2` |
  | block-reuse RDO, 1 level, + deflate | 568.6 MB | 0.466 | 55.5 dB overall, 49.3 the worst map | nothing new, not built |
  | the same, 2 levels, + deflate | 526.4 MB | 0.432 | 50.9 dB, 43.2 the worst map | not built |
  | BC1 where it keeps 40 dB to today's (95 maps) + deflate | 529.5 MB | 0.434 | 45.7 dB, 40.0 the worst map | a format change |
  | 1024 where the 2048 level adds under 45 dB (37 maps) + deflate | 603.9 MB | 0.495 | 57.1 dB, 44.5 the worst map | a shape change |

  Every map is opaque (BC1 applies to all 218, but costs 30 dB against
  today's on the noisy ground normals). The maps that do not pack are the
  ground normals at texel-scale noise, which today's BC7 already holds at
  21 to 26 dB against their source. The RDO measured is this project's
  scratch block reuse, a floor under what a real rate-distortion encoder
  gives. The contact sheets of the five maps each lossy candidate harms
  most are on the share (P7's report).
- **What ships at 2048:** the 218 maps packed, 647,346,541 bytes (617 MiB,
  0.531 of their 1,219,159,768 plain; P6's folder of all 374 took
  2,091,586,024). The 156 traced maps (872,426,256 bytes plain) are built
  on the player's machine. The bake's sealed folder lists them over 8 scenes,
  so the build assembles 8 worlds. From an empty player's cache,
  `--prepare-textures` built all 156 under the bake's keys, none re-keyed.
  Cut off after 31, it built the other 125 on the next run, and the files
  matched an uncut build's byte for byte. A third run built none.

**Keyed by recipe** (P8, 2026-10-18; a placeholder section for the
coordinator to fold). The owner's Q18 of stage 3: "Yes, later. agreed."

- **Why.** A shipped map was found by the bytes of its first level, so every
  flight first made each remade texture from its recipe to look its blocks
  up (13 textures in 18.6 s on `sig2scn1`'s first flight, on the textures'
  thread), and the texture cache kept each one uncompressed (48 MiB a
  texture at 2048). The owner's had grown to 13.8 GB of textures.
- **Key layout 3** (`MBC7` version 3, `hardware/compression.rs`). A map a
  recipe made carries what made it (`compression::Made`): the SHA-256 of
  the recipe's digest (its generator's version and every field it parsed,
  the window lever's change included), the pixel key of the original it
  remakes and the size (`recipe_maps`), and which of its maps it is (albedo,
  normal, ORM, or a second shallow material's surface). Its key hashes that
  with the encoder's and the levels' versions, the shape, colour and keyed,
  and no texel. **Lossless by construction**: the generator makes the same
  bytes from those on every machine (decision 2), and takes no original
  but the one whose pixel key the recipe names (`WrongOriginal`), so the key
  names exactly the blocks the texels would have keyed. Tested
  (`a_recipes_map_is_found_by_its_recipe_alone_and_is_its_texels_blocks`):
  SIG1GROU's three maps baked under their recipe's key are found with no
  texel read, byte for byte the blocks of the same texels keyed by their
  bytes; another slot, kind, keying, size or seed misses; a second-layout
  file under the very name, and a cut one, never read. A map no recipe made
  is keyed by its texels as before, under the new layout's domain.
- **A flight looks before it makes** (`resident_world::textures::make`).
  With a device that takes BC7 and the lever on, each world material's maps
  (its slope pair's rock and its M8 variant's albedo and surface too) are
  looked up by recipe in the shipped folder and then the player's cache.
  Where all are held, nothing is generated, read or written in the texture
  cache, and the maps go up from the blocks alone
  (`compression::upload_held`). Where any is missing, the texture is made as
  before and a line names the recipe; its maps keep their recipe, so their
  blocks are kept under it for the next flight. An actor's albedo on the
  stage (a diagnostic, off) and the uncompressed path still take texels.
  The flight's lines count it: `K found as BC7 blocks by their recipe; G
  textures generated in all, W bytes written to the texture cache`, and the
  BC7 line's `F found by their recipe before any texture was made; E kept in
  the player's cache (B bytes)`.
- **The bake and the traced build take the same key**: `--probe bc7-bake`
  bakes and lists by recipe (its texels still made, from the bake's texture
  cache); `traced.json`'s keys are recipe keys, and the shell's first-run
  build keeps the player's blocks under them.
- The texture cache is unchanged in layout and still written where a
  texture is made; a flight that finds its blocks no longer reads it.
- **The re-bake** (`p8/bake-2048-20261018` on the share, 108 scenes, every
  probe passed, 0 failed): **275 maps shipped, 907,946,482 bytes (866 MiB)**
  against P7's 218 and 647,346,541 (617 MiB). Of them 56 are M8's variants
  in their family's tone (28 albedo, 28 surface; 260,573,059 bytes), which no
  flight need make now; the other 219 are P7's maps under their recipe
  keys, 647,373,423 bytes: one more than P7's, because ITRWLD06's and
  UTRWLD06's normals are byte-identical, one file by texels and two by
  recipe (26,882 bytes). The traced list is P7's to the byte: 156 maps,
  872,426,256 bytes plain, over 8 scenes.
- **First flights** (self-tests, the launcher's environment, empty player's
  caches and the new set): `--prepare-textures` built 156 of 156 (a second
  run: 0 built, 156 held), leaving 52 textures (2,617,249,856 bytes) in the
  texture cache and 156 block files (872,426,256 bytes). Then `bet1scn1`
  (83 maps), `sig2scn1` (67) and `mcc1scn1` (64) each found every map by its
  recipe before making anything: 0 textures generated, 0 bytes written to
  either cache; the caches' sizes after the three flights are the build's.
  With no shipped set a flight makes and keeps as before (`sig2scn1`: 20
  textures generated, 59 maps encoded and kept), and the next finds all 67
  by recipe in the player's cache and makes none.
- **Lossless, shown**: with M8's darker variant (the tone's control) every
  frame matches the base build's, 0 RGB pixels over 13 frames on each of
  `bet1scn1`, `sig2scn1` and `mcc1scn1`, both with the new shipped set read
  by recipe and with none; the fallback flights match the shipped ones to
  the pixel. The must-differ control (the nearest filter) differs by
  15,589,351 pixels.
- **The player's old cache** (the owner's, counted by header, read only, P8's
  report): the new layout reads none of the 396 BC7 files of layout 2
  (2.21 GB), and a flight at 2048 with the blocks held reads none of the
  texture cache's 2048 files (12.53 GB: 0.60 GB of older recipes, 0.55 GB of
  M8's darker variants, 1.61 GB with the window lever off, and 9.76 GB of
  the current recipes, the 2.97 GB of traced ones read once more by the
  shell's first-run build). Nothing is deleted; a prune is proposed to the
  owner.

**The old caches pruned** (P9, wave 5 stage 6; the owner's Q12 of stage 5,
"Happy to follow your recommendation on this": the client prunes level 1 at
the shell's start, a launcher switch levels 2 and 3; a placeholder section
for the coordinator to fold). `resident_world::textures::prune`.

- **The census, from headers alone.** Each file of the texture cache is
  classed by its header's recipe digest against every digest the committed
  recipes have under any lever (the recipe; its window lever's twin; a
  ground's variant in its family's tone and in each other tone); each file
  of the player's block cache by its layout byte. Nothing is generated and
  no map's bytes are read. **Level 1**, what nothing reads any more: a
  texture no recipe has under any lever (an older recipe or generator), a
  block file of an earlier layout, a re-keyed note (P7) whose block file is
  not of the current layout. **Level 2**, what only a non-default lever
  reads: a variant in a tone not its family's (M8's darker variants of the
  green maps, and since P9 `SPAICE1`'s paler one), a facade with the window
  lever off. **Level 3**, what only block compression off reads: the current
  recipes' and family variants' textures, held back until the first-run
  build has finished (every traced map the shipped folder lists is in the
  player's block cache).
- **Never touched**: anything under the texture cache that is not
  `<key>/<size>/<digest>.maps` (the modern sky's layers under `sky/`,
  partial writes, strays); the 1024 textures (no 1024 set ships); a
  current-layout block file (which lever keyed it cannot be told); a file
  whose header does not read; the shipped folder (a cache lever naming it is
  refused).
- **Where.** Level 1 runs at the shell's start (`campaign::run`), once a
  run, on a thread of its own, and logs one line; `MERCS_TEXTURE_CACHE_PRUNE=off`
  skips it. `mercs-client --prune-texture-caches <1|2|3>` lists every file
  with its class and what levels 1 to N would remove, and removes nothing;
  `--remove` removes them. The review launcher's `-PruneTextureCaches <N>`
  runs the listing in place of a flight, and with `-PruneRemove` the removal
  after it.
- **Shown on a copy of the owner's caches** (P8's census layout, 942 files:
  each file's header copied read-only from his folder into a sparse file of
  its length in scratch, so the byte counts are his and the disk holds the
  headers; every cache path pinned there; his folder never written): level
  1 is 408 files, 2,818,601,232 bytes (the 396 layout-2 block files and 12
  textures of older recipes), level 2 43 files, 2,164,264,304 bytes, level 3
  194 files, 9,764,355,232 bytes, held back while 156 traced maps were
  unbuilt; kept, the 194 files of `sky/` (2,151,681,056 bytes) and 103 1024
  textures (1,296,048,176 bytes). P8's figures to the byte, less the 24
  textures at 1024 P8 counted in levels 1 and 2. The shell's start removed
  level 1's 408 and nothing else; the launcher's level 2 removed 451.

**The re-bake with ice's tone** (P9; a placeholder section for the
coordinator to fold). `p9/bake-2048-20261018` on the share, 108 scenes, every
bake run exit 0 and none failed, under the owner's flight environment (the
launcher's Enhanced defaults, relief 20 recipe 6, both world roots:
`scratch-w5b/batch-01` and L8's `l8/uv-2026-10-16b`). **275 maps ship,
907,788,252 bytes (865.7 MiB)**, against P8's 275 and 907,946,482. They
differ in exactly two maps: `SPAICE1`'s variant's albedo and surface, now
keyed by its darker recipe (P8's paler pair, 2,839,500 bytes, out; the
darker pair, 2,681,270 bytes, in), on the three stations' manifests. Every
other map, and the traced list (156 maps, 872,426,256 bytes plain over 8
scenes), is P8's to the key. Adding L8's root changed no manifest: L8's
lut4 valley draws only maps the batch-01 bake already held. From empty
player's caches with this folder, `--prepare-textures` built 156 of 156 (a
second run: 0 built, 156 held), leaving 52 textures (2,617,249,856 bytes)
and 156 block files (872,426,256 bytes); then `bet1scn1`, `sig2scn1`,
`mcc1scn1`, `iva1scn1`, `lut4scn1` and `spa1scn1` each found every map by its
recipe before making anything (83, 67, 64, 58, 46 and 44 maps): 0 textures
generated, 0 bytes written to the texture cache, 0 encoded, and both caches'
sizes unchanged after the six. The prune's level 3 over those caches is then
no longer held back (52 textures, the build's).

**The maps "the bake lacks" were traced maps.** M9's first flights on the
base build made `UTRWLD22`, `UTRWLD23`, `UTRWLD27` (`sig2scn1`) and `DOOR1`,
`DOOR3`, `DOOR5`, `FLOOR6`, `WINDOW1`, `WINDOW4` (`lut4scn1`). P8's bake
holds all nine: each is in the scenes' manifests as
`traced_from_the_original` and in `traced.json` (27 maps, listed for
`mcc4scn1` and `sig2scn1`), never shipped by decision 7, built by the
player's first-run build. M9's runs started from empty player's caches
without `-PrepareTextures`, so the flight made them, as a flight does before
that build has run. Neither the bake's roots nor a recipe change was the
cause, and no bake change was needed for them.

Not yet: BC5 for the normal maps (better normals, but the shader would
rebuild z), the remade Mechs' and the props' maps, a cache filled ahead
by `mercs-tool texture-cache` (the levels are made in the client), and a
Graphics row. A standalone headset's
mobile GPU samples ASTC or ETC2, not BC, so BC does not serve that tier;
there the 1024 tier holds the largest mission in 672 MiB uncompressed.

### 11. The archive actors take the remade albedo on the stage (T4a)

**Built 2026-10-04 (wave 3, task T4a), not flown.** The owner's answer 5 to
wave 2: *the archive Mechs and vehicles take an albedo on the CPU stage*,
the smaller of the two ways put to him (moving the actors onto the GPU path
was the bigger, not chosen). On `sig2scn1` most of the images with a recipe
are on actors, so until now most of the remade textures were not seen.

- **What.** Under `MERCS_TEXTURES=remade`, every image an archive actor
  binds whose pixel key has a recipe is drawn by the stage from its remade
  albedo, with its levels, keyed by the pixel key through decision 10's
  cache and arrivals: a flight starts on the originals and swaps them in,
  one a frame, the most-drawn first (`MERCS_TEXTURES_WAIT=1` makes them all
  first). The stage's flat light per face is unchanged: it multiplies the
  albedo as it multiplied the original's texel. The normal and ORM maps
  have nothing to act on there and are not used. A keyed image keeps its
  alpha (the recipe's mask, carried from the original); an image the stage
  keys whose recipe is opaque would draw where the original is clear, so
  its actors keep the original (none in the corpus: the 83 actor keys with
  a recipe are 76 opaque in both and 7 graded in both).
- **Which actors.** Every chassis the mission loads, by its raw actor class:
  the Mechs (class 1, which `PEGASUS` and `VEHICLEI` author too), the
  vehicles, the aircraft, the emplacements, each one's wreck (its second
  detail level) and the parts it throws, through each team's camouflage and
  with the company's crest; the player's own Mech where it is seen from
  outside. **Not the remade Mechs** (ADR 0043), live or wrecked, which keep
  their own maps. `crates/mercs-client/src/resident_world/actor_images.rs`.
- **Under both world renderers**, since the actors are the stage's under
  both. The swap is per image and **the stage's alone**
  (`hardware/stage_albedo.rs`): the stage's draws look the image up there
  first, while the GPU world, the instanced draws and the terrain bind the
  original or its material, never this. So a world face the stage draws with
  an actor's image takes the albedo with it: under the CPU world renderer
  every such face (on `sig2scn1`, the world's faces with four shared images,
  among them `PLATEC1` and `SLPLAINC`), under the GPU world the few it
  declines; and so would a face of an archive 3D cockpit that binds one
  (T1's census finds 67 images the cockpit models reach, most of them
  actors' too). The log counts the world's. Under the nearest fetch
  (Classic's) nothing changes: the stage's look takes no levels.
- **Sampled by its levels.** The stage's `linear` shader fetches level 0,
  and a 2048 albedo over a Mech a few hundred pixels tall would shimmer. So
  with the option on, the device is brought up with its `enhanced` shader
  and the gradient fetch (`image_look::Look::stage_levels`), and each remade
  albedo is bound beside its own trilinear, anisotropic sampler, as the
  world's materials are. An original keeps its single level and the
  device's sampler, under which the gradient fetch reads exactly what the
  level-0 fetch read: measured, 13 self-test frames on `sig2scn1` under both
  world renderers and with mips on, the option on with nothing swapped
  (`MERCS_TEXTURES_BUDGET=0`) is pixel-identical to the base build, and a
  GPU test holds it.
- **The budget counts the actors.** An actor's albedo alone is a third of a
  world texture's three maps (21.3 MiB at 2048, 5.3 at 1024, with its
  levels), and nothing more where the GPU world draws the same image, whose
  albedo view it shares. The world's textures and the actors' are fitted
  together, the most-drawn first, by decision 10's rule: over the budget at
  2048 the whole mission takes 1024, then the least-drawn keep their
  originals. Per mission (`mercs-tool texture-cache all --actors`, the
  actors the scene spawns; the player's archive Mech adds one or two):

  | | the world's | the actors' own | shared | 2048 | 1024 |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | sig2scn1 | 19 | 25 | 4 | 1,749 MiB | 437 MiB |
  | lut4scn1 | 12 | 28 | 2 | 1,365 MiB | 341 MiB |
  | bet1scn1 | 26 | 33 | 1 | 2,368 MiB | 592 MiB |
  | mcc7scn1, the largest | 42 | 33 | 10 | 3,392 MiB, over: takes 1024 | 848 MiB |
  | mcc4scn1 | 42 | 29 | 9 | 3,307 MiB, over: takes 1024 | 827 MiB |

  Before the actors the largest mission was 2,688 MiB and every mission fit
  at 2048; now `mcc4scn1` and `mcc7scn1` pass the 3,072 MiB budget and take
  the lower tier, the world's textures with the actors' (question 11). 68
  scenes dress an actor (the 40 random templates bind no images of their
  own), a median of 28 actor textures each and at most 47. Over the game
  the cache grows from 126 to 191 textures: about 9.0 GiB at 2048 and 2.2
  GiB at 1024.
- **Actor images without a recipe.** Of the 109 actor keys the census
  counts over the game, 83 have one: 73 metal-panel, 7 signage, 1 facade, 1
  paved, 1 vehicle-prop. The other 26 are 21 of the sky family (20 cloud
  sheets `*CLOU`, the windscreens' sky channel, which the client flattens
  onto the mission's sky into an image of its own with no key, and
  `SPA1OBJ5`, an asteroid field also on 43 actor faces) and 5 sprite-effect frames (`A9HELI01`–`A9HELI05`,
  which only `MW2_MAP2` binds, to `0x128`; corrected by V11, 2026-10-19:
  they are **not** the rotor, which is the nine-frame blur `A9HELE01`–`09`
  that 68 of the 71 map libraries bind to `0x147`, the class 2 disc's
  channel, and which no recipe reaches either; see ADR 0058, a
  placeholder). Neither family has a generator: the sky is T5's
  remake, and the sprites and effects have none planned. So no recipe was
  written. The client logs a mission's own count; the crest and the
  flattened sky are made by the client and have no key.
- **The lever**: `MERCS_TEXTURES_ACTORS=off` keeps the actors' originals
  while the world is dressed (an A/B; on by default under the remade
  textures). `MERCS_REMAKE_REVIEW_SET=actors` with
  `--selftest-remake-mission` writes each archive chassis from three
  cameras with the stage's originals and with the remade albedo, from the
  same device.
- **The cost**, measured on a loaded machine (eight other lanes building
  and rendering: others' CPU 60-96 %, the GPU 93 % busy beside the client,
  57 of 63 GB committed), the standard run interleaved in one sitting,
  Enhanced at 3840x2160, the GPU world, mips off, the remade textures
  (`imports/remake/world/t4a/perf-1/`): the GPU frame span 2.67 and 2.64 ms
  with the actors' albedo, 2.75 and 2.78 without it
  (`MERCS_TEXTURES_ACTORS=off`), 2.62 and 2.61 on the base build. No cost
  stands above that sitting's noise, about 0.15 ms; the quiet figures are
  the wave's. Memory: on `sig2scn1` 554 MiB more of maps at 2048 (26
  albedos); the self-test's peak private memory under
  `MERCS_TEXTURES_WAIT` is 6.6 GB with them against 5.9 GB without (the
  four the world shares are uploaded twice there, since the world's go up
  after). Each albedo's staging copy is let go as it goes up: staged all
  at once they held 0.6 GB more at the peak, enough on a machine near its
  commit limit to fail the device's allocations. Several of the sitting's
  runs, the base build's among them, failed for want of commit (an
  allocation refused, a device lost, a GPU slow to tear down), so its
  figures are the runs that finished. Time: from the cache an albedo's levels take 0.1-0.25 s, and
  `sig2scn1`'s 45 textures (19 the world's, 26 the actors') are ready in
  9-16 s under `MERCS_TEXTURES_WAIT`, against 3-4.5 s for the world's
  alone; in flight they arrive one a frame after the world's.
### 12. What glows (T3e): a recipe's lights, held in the ORM's alpha

**Built 2026-10-04, not flown.** The owner's answer 4 to wave 2: emission
maps, yes, in the recipes. Read from the binaries first, both builds
(Python and capstone; nothing decompiled is kept).

**What the original does.**

- **The 16-bit build marks nothing in an image as a light.** The per-face
  filter (`0x1001AFB0`) sends the textured classes 5, 6 and 7 to one arm
  (`0x1001B3C6`) and lights them with the shade level `0x1002F543` computes
  (`0x1001B544`–`0x1001B55C`): the scene's fixed lights, the dynamic pool
  and the fog's distance subtraction. The only textured faces drawn at full
  light are a **shot's** (node flag `0x400`, `0x1001B4A0`–`0x1001B540`:
  level 15, every vertex colour 255); the untextured class 4 (the canopies)
  is written at intensity `0xFF` ([POLY surface word](../formats/poly-surface-word.md)).
  Nothing reads an image's mode, texels or name to light it. Every vertex
  still carries the fog byte from its depth (`0x1005657E`), so a shot is
  fogged by the device like any face.
- **The 8-bit build marks lights by palette entry.** Its light ramps
  (`LUMA`, 16 rows of 256) leave entries 16 to 47, 80 to 127 (the sky's
  ramps) and 224 to 255 unchanged at every level, in `STANDARD`, and in
  `FOG` the same but for 0 and 112, so a texel painted with one is drawn at
  its own colour whatever the light and through the fog. 16 to 47 are the
  same in 103 of the archive's 122 palettes (every scene's day, dusk and
  night but one set; the others are the vision modes' and the flashes'): a
  fire ramp from white-yellow to dark red (16), a blue-white ramp (12) and
  four reds. Of the 8-bit archive's 1,167 palette-indexed images, the
  effects draw from them (243 of the 266 the families table files as
  effects, mostly); **the world's images do not, except the light panel**: `VLIGHT`, the 8-bit `SLIGHT`, takes its panel from entries
  253 and 254 (1,803 of 4,096 texels), the launchers' lamps and the
  facades' bands draw from the shaded ramps.
- **The scene's own light** (dynamic lighting,
  *The fixed lights are authored*): `SKYGND.PAR`'s `amb`, `wa` and `wb`
  set the three fixed lights the shade level reads; eight scenes author a
  night (`bet2`, `bet4`, `tra3`, `mcc2`, `sol3`, `gra2`, `gra5`, `out3`).
  This project's light is still the recovered law's stand-in, one sun and
  an ambient of 0.25 in every mission, so a night scene is lit as a day
  one here; that is outside this decision, and a question below.

**Decision.** Where the original paints a light, the remake lets it hold
against the scene's light, the 8-bit build's law for its marked entries;
where the original marks nothing (the 16-bit build, and every image but the
panel in the 8-bit), the recipe says what glows, from the original's look.

- **A recipe's `emission`**: a list of lights, each with its structure
  `regions`, a `mask` in the layers' vocabulary (a lamp's disc, a
  diffuser's rectangle), a `lit` share of the regions' pieces (each piece
  a window or panel joined in the original, numbered in reading order, so
  the same ones are lit at every size; chosen by the recipe's seed), a
  `strength` and an optional `colour` laid over the albedo where it shines.
  `docs/design/texture-generator.md` describes it.
- **The level is written to the ORM's spare alpha**, as `255 - level`: 255
  is a surface the scene lights as before. A recipe without lights writes
  255, so **no recipe without one moved a byte or its digest** and
  `GENERATOR_VERSION` stays 1; the sixteen recipes with lights have new
  digests, so their cache entries are made again and nothing stale is
  drawn. A fourth pinned recipe holds the emissive bytes.
- **Chosen over a fourth map by memory.** A fourth RGBA map with its levels
  is 21.3 MiB a texture at 2048 (5.3 at 1024). On every texture it is a
  third more: the largest missions (`mcc4scn1`, `mcc7scn1`, 42 textures)
  go from 2,688 to 3,584 MiB, past the 3 GiB budget, and would drop to the
  1024 tier. Only on the textures with lights it is 85 MiB on those two
  missions (4 each) and a file a texture more in the cache. The alpha costs
  nothing on the device or on disk and needs no new binding, and its one
  limit, that a light's colour is the albedo's, is the original's own: a
  fixed entry is drawn in its own colour. A recipe that wants a light
  darker or brighter than its paint repaints it (`colour`).
- **Drawn by the GPU world** (`world.wgsl`, `with_material`): a fragment's
  light is at least the level, per channel, `max(light, level)`, before the
  highlight is added. A floor, not an addition: a face the scene already
  lights fully looks as it did, and a lit band on a wall in shadow stays at
  its colour. The material says whether its alpha holds light
  (`Material::orm_emission`), so a material without one, F4's empty slot
  and the test lever's domes, draw as before.
- **The fog covers it by default**, as the 16-bit device fogs every face;
  `MERCS_EMISSION_FOG=clear` lets it show through, as the 8-bit ramps do.
  The owner's eye decides (question 14). `MERCS_EMISSION=off` draws the
  lights as paint. Both are machine levers read when a mission's world goes
  up, under `MERCS_TEXTURES=remade` only.
- **What glows**, from the contact sheets of every made-thing recipe's
  original: the blue-lit stripes, sill and storey bands of `UTRWLD02`,
  `10`, `22` and `23`, the computer screens of `UTRWLD41`, `DOOR4`'s
  keypad, the fire behind `M1CODOOR`'s openings and `M1COWALL`'s glowing
  trim, the lavender twins of the five walls (thirteen facades); the red
  indicator lamps of `SWEPMP4C` and `SWEPMP5C` (metal panels); `SLIGHT`'s
  diffuser (the vehicle prop). Each light is its traced region or its own
  shape, at full strength, in its albedo's colour. Not lit: the dark glass
  of every window (no original lights one; `UTRWLD03`'s green panes are
  near-black), the plates' cyan and green camouflage, the insignia, the
  ground (no image is glowing lava).
- **With `MERCS_TEXTURES=original`, or the CPU stage, or the nearest fetch,
  nothing changes**: only the remade textures carry the alpha.

**Where it shows.** Of the 108 scenes, 24 draw a texture with a light on the
GPU world (`mercs-tool texture-cache all`): the city towers' bands, sill and
keypads on `mcc4scn1` and `mcc7scn1` (4 textures, 303 faces), `sig2scn1`
and `sig4scn1` (the storey bands, 292 faces), the screens on `spa1scn1` and
`spa2scn1`, the fire on `mcc1scn1`, the keypad on the five `bet` scenes and
three `lut` ones, the sill on the `iva` and `dom1` scenes and the stripe on
`gra1`, `out1` and `rev1`. Of the eight night scenes, `bet2scn1` and
`bet4scn1` draw one (the keypad).

**Memory, per mission at 2048** (the maps with their levels, uncompressed;
a map is 21.3 MiB): the lights add nothing, so every mission holds what
decision 10 measured. What the rejected fourth map would have held:

| | textures (with lights) | three maps, as built | a fourth map on every texture | a fourth map on the lit ones |
| --- | ---: | ---: | ---: | ---: |
| `sig2scn1` | 19 (2) | 1,216 MiB | 1,621 MiB | 1,259 MiB |
| `bet2scn1` (night) | 29 (1) | 1,856 MiB | 2,475 MiB | 1,877 MiB |
| `spa1scn1` | 13 (1) | 832 MiB | 1,109 MiB | 853 MiB |
| `mcc1scn1` | 18 (2) | 1,152 MiB | 1,536 MiB | 1,195 MiB |
| `mcc4scn1`, `mcc7scn1` (the largest) | 42 (4) | 2,688 MiB | **3,584 MiB**, over the budget | 2,773 MiB |

The cache's files keep their size (the three maps); a recipe with lights
has a new digest, so its file is made again once and the old one is never
asked for (`Cache::prune` removes it; nothing calls it yet, so a player's
cache keeps the old file, 48 MiB a texture at 2048, until it is deleted).
Seen on `sig2scn1` with an
empty cache: the base build made all 19; this build then read 17 and made
the two with lights (`UTRWLD23`, `UTRWLD22`, 2.9 s each); the next run read
all 19.

**Measured, beside the memory.** With `MERCS_TEXTURES` unset every self-test
frame is the base build's to the pixel (both world renderers, mips on and
off, the Classic fetch); with the remade textures and `MERCS_EMISSION=off`
too, and with the lights on wherever the self-test's cameras see none of
them. Stood off a light (`MERCS_INSPECT`, at the point `mercs-tool
texture-cache` reports as `lit_spot`), the fire of `M1CODOOR` and
`M1COWALL`, the screens on `spa1scn1`, the keypad on the night of
`bet2scn1` and the sill on `mcc4scn1` brighten where the face is not fully
lit; `tra3scn1`, a night with nothing lit drawn, is unchanged. The review
sheet and its counts are on the share (`imports/remake/world/t3e/`). The
cost is nothing in memory or generation time and a few instructions a
fragment; the standard run under heavy load could not tell the two builds
apart (`docs/perf/world-renderer.md`, *T3e*).

### 13. The sky remade at infinity (T5): `MERCS_SKY=remade`, off

**Built 2026-10-04, not flown; a lever only, off by default.** Task T5 of
the plan. How the original draws its backdrop, in both builds, is in
the backdrop: the 16-bit build fills
the frame with the mission's sky colour and draws one dome of shells (a
ring of mountains under a banded haze, a scrolling cloud sheet, a sun and
moon panels) re-centred on the camera; the 8-bit build has none of it.
`mercs_texgen::sky`, `crates/mercs-texgen/sky/*.json`,
`crates/mercs-client/src/sky_remade.rs`, `hardware/sky.rs` and `sky.wgsl`.

- **The layers are remade from the mission's own dome**, by shape, never by
  name: the upright faces on its base are the ring, unrolled into a strip
  1,024 columns round through each face's own normalised texels; the level
  face above the eye spanning a million units is the cloud sheet; every
  other face with an image is a panel, the one whose image the families
  table names a sun being the sun. A sheet below the eye (`skydomf`'s mist
  at 233 units) is drawn as the original's. **A face whose channel binds no
  image this mission is left out**, and the mission's fill shows there: the
  world's assembly draws such a face flat in an invented class colour
  (`mercs_app::world::albedo_for`, a labelled stand-in), so `gra`'s sky
  reads lilac today where its record authors an orange fill, its unbound
  cloud sheet covering it (question 19).
- **A recipe per sky set**, committed beside the texture recipes (`sky/`,
  31 sets, keyed by the pixel key of the set's first image in channel
  order), made by the deterministic generator and kept in the texture
  cache under `sky/<digest>.rgba` (the generator's version, the recipe's
  image terms and the original's bytes): the ring at eight times the
  original (8,192 × 1,024) with its silhouette kept to within a fraction
  of an original texel and its sixteen haze levels made one gradient; one
  repeat of the cloud sheet at 1,024 square, its pattern and mean cover the
  original's with a fractal detail; the panels at four times. The recipe's
  `look` terms are the shader's and change nothing cached. `sig2scn1`'s
  four layers make in about 1.3 s and read back from the cache after.
- **Drawn at infinity.** One triangle over each view at its far depth,
  where the world left the depth clear, writing none; each fragment's
  colour read from its direction alone, so two eyes see one sky to the
  pixel (measured below) and nothing in it moves as the eye moves. Layered
  as the original's shells: the fill (the mission's, kept above the ring;
  deepened toward the zenith by `look.zenith`), stars where the fill is
  dark (`look.stars`, an integer hash on a cube), the panels and the sun's
  glow, the cloud sheet (the original's height over the eye, its
  coordinates fitted through its corners and the original's scroll added,
  faded where the original's sheet ends, sampled with its levels), the
  ring (the original's radius and height about the eye's height, so its
  horizon is where the original's is), then a band of the fog's colour.
- **The shells keep the original's depths against the world.** The
  original draws its dome's faces at their own depths after the opaque
  world, so a world face beyond the ring (a mountain sheet hundreds of
  thousands of units out) is drawn over by it. The remade sky's panels,
  cloud sheet and ring are drawn first at the nearest shell's depth along
  each ray, blended over the world where it lies beyond them, and the
  whole sky then fills what the world left clear.
- **HDR, mapped down**: the sun panel's brightest texels are lit
  `look.sun` times past white and the glow added in linear light; a channel
  over one gives its excess to the others (the core goes white rather than
  clipping its hue), and every colour at or under one is unchanged, so a
  mission's fill is drawn as authored. The same under both light spaces:
  the sky is a picture of light and takes no exposure.
- **The fog meets the horizon.** Where the world is fogged (the mission's
  `fog` record, read as ever, `reach`), the sky takes a band of the fog's
  colour from the horizon up `look.haze_degrees` (5°), so the far ground,
  fogged to that colour, meets a sky of the same colour. **The world's fog
  is unchanged**: its colour and distance are the record's reading, which
  G4's far relief reads too; the sky is what moves to meet it. A mission
  whose record authors no fog gets no band.
- **Only under the linear filter.** Under the nearest fetch (Classic's)
  the device declines and the original's backdrop is drawn, so Classic is
  the original's whatever the lever says (measured: 13 frames, both world
  renderers, identical to the base build with the lever on).

**Measured** (`imports/remake/world/t5/`):

- **Lever off: identical.** 13 self-test frames of `sig2scn1` under both
  presets, both world renderers and the Enhanced shader variant (mips and
  linear light on) are the base build's in every pixel (65 frames, 0
  pixels); the nearest-filter control differs in 3.6 million.
- **Two eyes, one sky**: `vr_frames`' archive test draws `sig2scn1`'s
  cockpit for the stand-in's two eyes 64 mm apart; over the 214,662 pixels
  that are sky in both, they differ in one (CPU world) and two (GPU
  world), where the ring's haze is blended over a canyon sheet beyond it
  and the sheet keeps its own parallax; the original's dome, 184,518
  units out at its ring, differs in about 10,000. Before the shells' pass
  they differed in none.
  `hardware::sky`'s GPU tests: two eyes see one sky, a face drawn first
  keeps every pixel, the ring's midline stands on the row the original
  face's projects to (within a row), a wall 500,000 units out is drawn over
  by the ring and kept above it, and the nearest fetch declines.
- **The cost** at 4K and per eye: [perf/world-renderer.md](../perf/world-renderer.md),
  *T5*.
- **The review sheets**, original against remade with the cockpit view
  (level and pitched up 20°) and the chase view, for every one of the 31
  sky sets' scenes: `imports/remake/world/t5/review-2/sheets/`. Gamma,
  linear and linear light with its exposure, each with the remade sky:
  `imports/remake/world/t5/light-space-1/`.

## Consequences

- T4 needs F4's material slots, a cache directory, a generation pass with a
  progress report, and the BC7 compression and per-mission budget the plan
  names. **The slots are built** (F4, [ADR 0045](0045-the-resident-world-renderer.md)
  section 7): per image by its pixel key, an albedo, normal, ORM and an
  emission left unbound, drawn by the GPU world renderer alone, registered
  through `hardware::world_materials::set_registry`; `MERCS_MATERIAL_TEST`
  binds one recipe's maps for a look. T4 built the rest but the block
  compression (decision 10).
- The archive Mechs' and vehicles' own textures, in the owner's scope, are
  drawn by the stage and take no material. The owner chose the stage taking
  an albedo (decision 11) over moving the actors onto the GPU path; their
  normal, ORM and emission stay unused until the actors are drawn there.
- A recipe change is a code change: it moves the digest and regenerates that
  texture, and nothing else.
- The generator's look is tuned by editing recipes. Earlier looks the owner
  approves are kept beside the new ones (memory note
  *keep-earlier-iterations-of-a-look*).
- The vocabulary grows with each family. T3m added laid-out shapes,
  stretched noise, the metal channel and a mask's second mask, pinned in a
  second recipe; T3f the structure map (decision 9), which serves the
  facades and signage and any metal panel or marking whose layout carries
  meaning, pinned in a third. The ground's bytes and digests did not move.
  Each new pattern needs a periodicity test and a place in a pinned recipe.
- What glows rides in the ORM's alpha (decision 12): the light panel
  `SLIGHT`, the red lamps of `SWEPMP4C` and `SWEPMP5C`, and the facades'
  light bands, screens, keypad and fire hold against the scene's light. A
  light's colour is its albedo's; a light in a colour of its own on a
  surface that is also lit would need F4's emission map after all. The
  remade Mechs' maps (ADR 0043) carry no light; their ORM's alpha is 255,
  so binding them through the same slot would light nothing.
- A structured recipe cannot be made without its original. The unit tests
  make one from a stand-in, and the archive test makes every one from its
  original.

## Questions for the owner

1. **Scale.** The ground recipes are built for a tile of tens of metres.
   That is the measured span, so grass reads as turf and clumps, not as the
   original's close-up of blades. Is that the look you want? Or should the
   ground keep the original's apparent scale, at the cost of giant blades
   and stones?
2. **The option's default.** Off under Enhanced until each family has your
   review, as proposed? Or on from the start of T4?
3. **Generation time.** About a minute for the ground family at 2048 on your
   machine, so perhaps 30 minutes for all 1,500 textures. Is that acceptable
   at first launch with a progress bar, or should it run per mission on
   demand? (The 73 facade and signage textures take 2 to 3 seconds each.)
4. **Made things' layout** (T3m, decision 8). Are a weapon face's bores, an
   armour plate's motif and a cladding's bands right to keep? The owner's
   rule names signage, markings and a facade's openings; these three were
   kept as carrying the object's identity, and each is a few lines in its
   recipe if you would rather they go.
5. **Emission.** *Answered* (wave 2, answer 4): yes, in the recipes;
   built in decision 12. Its own questions are 13 to 15.
6. **Real-world scale on roofs.** At real size a standing-seam roof's seams
   are 0.5 m apart and shingles 18 cm, where the originals drew ribs about
   3.5 m apart and shingles about a metre high. Real size everywhere, or
   the original's rhythm on roofs?
7. **Block compression** (T4, decision 10). *Answered* (2026-10-11): yes,
   block compression; built, and on by default since he judged the
   look the same day (decision 10). As asked: Every mission fits your card
   uncompressed (2.6 GiB at most at 2048). Add `block_compression` 0.10 now
   (BC7, a quarter of the memory and bandwidth, a third of the cache), or
   leave it until a frame-time or memory measurement asks for it?
8. **The budget.** 3072 MiB of maps a mission by default, past which a
   mission takes 1024, then keeps its least-drawn originals. Is that the
   number, and should a Graphics row choose 2048 or 1024?
9. **Where the option lives, and the GPU world.** A Presentation entry
   (decision 6, a ruleset change) or a Graphics row beside the world
   renderer? And should turning it on switch the GPU world renderer on
   (ADR 0045's question 3), since the CPU stage draws the originals?
10. **A flight's first seconds.** A cold mission at 2048 shows its remade
    textures over up to half a minute, the most-drawn first; a cached one
    in a few seconds. Acceptable, or should the shell fill a mission's
    cache while its briefing is read?
11. **The actors' tier** (T4a, decision 11). Counted with the actors,
    `mcc4scn1` and `mcc7scn1` pass 3,072 MiB at 2048 and take 1024 for the
    world as well as the actors. Keep one tier a mission; or let the actors
    take 1024 first (a Mech's plate is a metre or two, so at 2048 a texel is
    under a millimetre) and the world keep 2048; or raise the budget?
12. **A world face the stage draws with an actor's image** (T4a). The swap
    is per image, so under the CPU world renderer (and on the few faces the
    GPU world declines) the world's faces that share an actor's image take
    its remade albedo, flat-lit, beside neighbours drawn from the original:
    on `sig2scn1` four images, `PLATEC1`, `SLPLAINC`, `SSMETSUC` and
    `SSMESH`. Accept it; keep those images' originals on the actors under
    the CPU stage; or give the actors copies of the shared images at load,
    so the world's stay the original's?
13. **Night needs the scene's own light** (T3e). The original lights each
    scene by `SKYGND.PAR`'s `amb`, `wa` and `wb`, and eight scenes author a
    night; this project lights every mission with one sun and an ambient of
    0.25, so its nights are lit as days and a held light shows only on faces
    in shadow. Recover the authored lights (both builds' shade levels) as
    their own task, for both presets, before the lights are judged at night?
14. **The fog over a light** (T3e). The 16-bit device fogs every face, a
    shot's too; the 8-bit build's ramps leave a light unfogged. Fogged
    (the default) or showing through (`MERCS_EMISSION_FOG=clear`)?
15. **Lit windows** (T3e). No original lights a window, so none is lit. The
    generator can light a share of a facade's windows (chosen per texture,
    the same at every size), in a colour of its own, at day and at night
    alike. Should the towers' dark glass have a share lit, and how much?
16. **The remade sky's look** (T5, decision 13). Fly `MERCS_SKY=remade`
    against the original on the review sheets' scenes. Is the fill kept as
    authored above the ring right (`#4040FF` on most day maps, a strong
    blue), or should the remade sky take a gentler gradient from the haze
    toward the fill? Are the stars on the night maps welcome (the original
    has none; the plan names them)? The sun's HDR core and glow, and the
    dusk glow on the `gra` maps?
17. **The fog's band at the horizon.** The sky meets the world's fog
    colour over 5°; the world's fog is the record's, unchanged. On missions
    whose record authors no fog (21 of 68), the far ground still meets the
    ring with a hard line, as in the original. Should the Enhanced reading
    of those records add a distance haze (a departure in the world's look,
    which G4's far relief would take too)?
18. **The sky's option.** A lever only for now. A Graphics row, or with the
    textures' option?
19. **Resolved by S1 / owner D12; decision 15 below.** Historical question: the dome's unbound faces in the original's path. Seventeen scenes'
    domes bind nothing on some channels (`gra`'s cloud sheet; the sun and
    moon on `lut`, `wol` and the night maps; the `sol` arenas' ring;
    `buz1scn1`'s whole dome). The world's assembly draws them flat in an
    invented class colour, so `gra`'s sky is lilac where its record
    authors orange. What the original draws for an unbound channel is not
    read. The remade sky leaves them out; should the original's path do
    the same (a fix outside this task, in `mercs-app`)?

### A3: archive actor policy after the stage A flight

Owner D10 supersedes decision 11's default and questions 11-12. Archive
actors keep their original images with remade world textures, including
keys shared with a world surface. They add no jobs to the active mission
texture budget. Fully remade Mechs keep their own authored packages.
`MERCS_TEXTURES_ACTORS=remade` (or `on`) retains the old T4a path solely as
an explicit diagnostic; missing, unknown and `off` values keep originals.
This decision remains Proposed with this ADR pending the owner's flight.
### A3: remade geometry also receives the selected world textures

The remade-asset upload path skipped world-material preparation: requesting
both packages and remade textures drew original world images. Prepare the
materials before uploading remade geometry, exactly as for archive geometry,
so the synchronous registry and asynchronous arrivals select the material
shader from the start. Budget counts use the replacement faces' image keys,
not the hidden original blocks, and never bind their albedo to archive actors
unless the explicit diagnostic actor lever is enabled. Original textures
still perform no material generation. This repairs activation, not the
owner's pending visual judgement of the generated look.
## Decision 14: Authored mission lighting (L1, 2026-10-04)

Status remains Proposed, pending owner flight. D7 authorizes replacing the
placeholder sun under both presets with recovered 16-bit amb/wa/wb lights.
Recovery and interface
distinguishes model and ground consumers and corrects decision 12's follow-up
citation. Classic adopts 16-bit RGB lighting by explicit request; the 8-bit
parser never read these fields. MERCS_SCENE_LIGHTS=legacy restores stage A's
stand-in for diagnosis. Dynamic-light kernels, exposure, fog, sky and palette
presentation remain separate. No dependency is added.
## Decision 15: Recovered missing sky channels (S1)

Owner D12 authorizes the recovered 16-bit textured-face rejection under both
presets: a failed sky image binding submits nothing. Both renderers consume
the same filtered backdrop, retaining bound layers and the existing mission
fill. Authored untextured faces are distinct and remain drawable. The remade
sky uses the same omission instead of introducing its own flat-colour rule.
No sky redesign, default promotion or Graphics row is approved by this fix.
Recovery documents both builds;
the 8-bit build has a separate palette horizon rather than this textured dome.
ADR status remains Proposed pending the owner's flight.
## Decision 16: Fog visibility and glass response (T3f)

Owner D8/D9 authorize selective night windows and a less aggressive Enhanced
fog look. Status remains Proposed; runtime evidence and owner review decide
the candidate values. Investigation
separates the two original consumers from this presentation policy.

Fog cleanup defaults on with the linear texture-filter presentation path:
750m completion instead of 500m, and fully zero authored density stays clear.
Both sRGB and linear lighting use the same range. Nearest/Classic retains the
old policy; a custom linear-filter presentation receives the Enhanced policy.
MERCS_FOG_TUNING=legacy restores the launch behavior; a positive number sets
the range multiplier. MERCS_FOG_DISTANCE=record or a number overrides tuning.
Missing fog records never acquire haze. The 16-bit engine's zero-distance byte
and its independently configured accelerated table fog are distinct, so this
is not labeled a universal recovered Classic correction.

43 recipes explicitly identify glass and select 35 percent of source-connected
panes deterministically, leaving at least one pane dark. One-pane repeats stay
dark. Normal alpha mask format 2 stores wall (255), unlit glass (128) and
selected glass (0). Existing lamp ORM alpha is untouched; no fourth map,
changed alpha coverage, or extra budget is
introduced. New recipe fields change cache identities. Daytime albedo is
unchanged. Night emission uses authored ambient+wa+wb energy below .5 and is
fogged by default. Existing lamps and signage are separate. Archive actors keep
their original textures under D10, and the sky remains opt-in under D11.

Window reflection uses a glass-only broad dielectric response to the scene's
fixed lighting, not a metallic facade or an actual environment capture.
MERCS_WINDOWS=off is the visual control. Selective emission and reflections
remain Enhanced departures; original textures and the CPU world cannot carry
the remade material response.

Instanced dressing follows the chosen light space for albedo sampling, instance
tint, scene light/exposure, highlights and fog. Its stored-byte/sRGB path remains
unchanged. This fixes an inconsistent opt-in linear path, not original behavior.

Component selection alone failed the first actual night look on a facade with
one dominant connected glass region. T3f additionally limits repeats to five
occupied tiles per aligned 4x4 authored-UV block, seeded by the recipe. The
clipped minimum is restored for REBASED occupancy. Partial blocks and sampled
screen area need not be 31.25%; the procedural tile gate may alias when heavily
minified. It adds no texture map or layout bytes. Both this occupancy and the
broad reflection strength remain owner review candidates.

## Decision 17: A modern sky prototype under Enhanced (N13, Proposed)

Status Proposed; a lever only, off by default, pending the owner's review
of the stills and clips and N08's frame budget. Owner B6 asks for the
Enhanced sky to be replaced by a modern one with multi-layer clouds and
weather, and for the distant spires to be uplifted; the plan bounds it to a
prototype (N13). The design, the census and the cost comparison are in
[the sky and distant silhouettes](../world-assets/sky-and-distant-silhouettes.md).

- **`MERCS_SKY=modern`** replaces every face of a planet's dome (eight ring
  faces or more, bound or not) with one full-view pass where the world left
  the depth clear (`sky_modern.rs`, `hardware/sky_modern.rs`,
  `sky_modern.wgsl`). A space dome or no dome keeps the original's; a mist
  sheet under the eye is kept. Only under the linear filter: Classic draws
  the original's backdrop whatever the lever says.
- **Read from the mission, with no day/night cycle**: zenith from the `sky`
  fill, horizon from the fog colour (or the fill and key light), the sun or
  moon at the key light `wa` in its colour, stars on an authored night, the
  low cloud layer at the dome's own sheet height, cover and drift (a quarter
  of the speed), two upper layers new. Weather is `auto` from the dome's
  sheet or a review lever (`MERCS_SKY_WEATHER`); storm and its lightning
  are visual and in the clouds only.
- **The distant spires are the ring** (the census: no scene carries far
  scenery; tall world placements are area sheets, the world assets'). The
  uplift draws the ring's skyline, read from its images, at its radius and
  height, its rock the ring's own painted strip with a finer grain, lit by
  the key light, with a farther range and haze at its feet
  (`MERCS_SKY_DISTANT=off` leaves it out).
- **Two cloud techniques** behind `MERCS_SKY_CLOUDS`: sheets (default) and
  a marched low slab; both one pass a view. `MERCS_SKY_DEBUG=taps` writes
  each pixel's texture samples for the comparison.
- **The fog meets the horizon** through a layer `0.5 sin 3°` of the fog
  distance high, by the world's own curve, so the sky is the fog's colour
  at the horizon and N11 can change the distance without moving the seam.
- Nothing the simulation reads changes; weather is visual. No dependency is
  added. The remade sky (decision 13) is unchanged and stays selectable.

## Decision 18: Fog to 1.25 km on a ramp, and tinted night windows (N11, Proposed)

Status Proposed; the owner's B4 and B5 answers decide the direction, his
review of the candidates decides the values. Classic is unchanged: every
lever below is read under the linear filter alone, and the nearest fetch
draws as before (0 differing pixels against the launch base, with N11's
levers on). Recovery,
*N11*: neither build ramps by a curve (the 16-bit byte and the device's
table fog are straight lines; the 8-bit ground's depth cue is linear in
depth), so the curves are presentation departures.

- **The range is 1.25 km** (B4, "all the way up to 1.25km"):
  `MERCS_FOG_TUNING` defaults to 2.5 times the device's 500 m. `1.5` is
  wave 3's 750 m; `legacy` takes back the range and the curve. Fully zero
  authored density stays clear (21 of 108 scenes), and a mission with no
  fog record gains none.
- **The ramp is a lever with three candidates** (B4, "a bit more of a
  ramp"), `MERCS_FOG_CURVE`, the share of the fog colour at `x`, the view
  depth over the range: `linear` (`x`, the original's line, with its
  corner at the range), `smooth` (`x²(3 − 2x)`, the default: clearer than
  the line in the first half, no corner at either end) and `haze`
  (`x(2 − x)`: hazier from near the eye, about wave 3's 750 m line over the
  first few hundred metres, softening into the range with no corner). Every
  curve is 0 at the eye and 1 at the range, so the world past the range is
  the fog's colour under any of them. The curve is carried with the fog
  (`raster::Fog::curve`, `FogDepth::curve`) and evaluated per fragment in
  every fogging shader (`device.wgsl`, `world.wgsl`, `terrain.wgsl`,
  `terrain_ground.wgsl`, `remade.wgsl`, `instanced.wgsl`), in the software
  rasteriser, the radar plan's byte and the modern sky's layer; under the
  line each computes the term it computed before, to the bit. An explicit
  `MERCS_FOG_DISTANCE` moves the range and keeps the curve. Both light
  spaces take the same curve and range. Emission stays fogged by the same
  law (`MERCS_EMISSION_FOG=clear` is the control).
- **The far distance reaches the fog** under the tuning: the far is
  already the greater of the `VIEW` far and the record's fog distance (the
  labelled departure of 2026-09-11); it is now also at least the tuned
  range. 16 of the 108 scenes author a far short of 1.25 km and 5 short of
  wave 3's 750 m (`mcc6scn1` 400 m, `mcc3scn1` 600 m, `mcc4scn1` and
  `mcc7scn1` 640 m, `iva5scn1` 700 m), where the world stopped before its
  fog completed (`fog_reach_census`). `MERCS_FOG_FAR=record` keeps the far
  as it was; `MERCS_DRAW_DISTANCE=view` still keeps the `VIEW` far alone.
- **The sky meets the fog by the same curve.** The modern sky (decision
  17) takes the world's curve through its layer, `share(e) = F(min(k /
  sin e, 1))`, with `k` unchanged: the band keeps its fixed angle (half
  fogged at 3° under `linear` and `smooth`, whose half point is the
  middle; at about 5° under `haze`). The angle was kept rather than a
  height because a layer of fixed height narrows as the range grows (half
  at 1.8° at 1.25 km for wave 3's 20 m), which leaves a thinner band of fog
  colour behind the fully fogged distant ground and tall sheets. Whether
  the band should be an angle or a height is the owner's question. The
  remade sky's 5° band and the original's unfogged dome are unchanged: each
  meets the fog colour at the horizon as before, and the curve does not
  move that seam, since every curve is 1 at the range.
- **Night windows take one of three colours** (B5, "some a warmer yellow,
  others a harsher white, some even a light cyan"): the existing lit subset
  (five tiles of each 4x4 authored-UV block, decision 16) colours each lit
  tile by its rank in that block, the permutation that lit it, so every
  block's five are two warm yellow, two harsh white and one light cyan
  (display values 0.90/0.66/0.28, 0.93/0.94/0.96 and 0.62/0.90/0.96).
  `MERCS_WINDOW_TINTS=warm` is decision 16's one warm colour. The choice is
  from the authored UV tile and the recipe seed only, so it is the same at
  every resolution, mip level and cache state; it rides in the material's
  existing `glow.z` (2 tinted, 1 warm), so no recipe, map or cache identity
  changes and nothing is remade. Panes that share one UV tile share its
  colour: per-pane colours would need a pane identity in a map, a recipe
  change left for the owner. The daytime reflection is unchanged (0
  differing pixels in daylight between the two tint modes).

## Decision 19: A fog band at the horizon over the original and remade skies (N17, Proposed)

Status Proposed; the owner asked for it on N11's finding ("having it as a
toggle option, but a recommended addition for the original sky (as it's
technically just a clean improvement to have anyway)"), so it is an option
and a lever, on by default. Classic is unchanged.

- **Why.** Enhanced fogs the world to 1.25 km (decision 18). The
  original's dome is unfogged, as flown, and the remade sky's band is a
  fixed 5° of the fog's colour, so fully fogged distant geometry stood as
  flat fog-coloured shapes against a clear sky (N11's largest horizon step,
  43 on the original sky and 121 on the remade, against the modern sky's
  15).
- **What.** After the backdrop, one pass over what the frame holds at or
  beyond the world's fog distance (`sky_remade::band`,
  `hardware/sky_band.rs`, `sky_band.wgsl`): a triangle over the viewport at
  the stage's depth of that distance, depth-tested and writing no depth,
  blending the world's fog colour in by the modern sky's own law,
  `share(e) = F(min(k / sin e, 1))` with `k = 0.5 sin 3°` and `F` the
  world's ramp (the two shaders' `fogged()` are the same text, a test
  checks it). The nearer world fails the depth test and is left to the
  pixel; a world face beyond the distance is the fog's colour already and
  stays it; the dome, the remade sky's shells and the clear fill take the
  band. The remade sky's own 5° band gives way to it while it is on. The
  blend is the frame's encoded values, as the world's fog under sRGB light.
- **Where.** Under the linear filter only (the nearest fetch declines it),
  in views that draw a backdrop (not a pane or the plan), not under the
  modern sky (which draws its own), and only where the world is fogged.
- **The option and the lever.** Graphics, Detail, *Fog band at the horizon*
  (`graphics.json`'s `horizon_fog`, on for a file from before it);
  `MERCS_HORIZON_FOG=off` (or `0`) declines it while set. Off draws the
  skies as before, to the pixel.
- One full-view draw a view, no texture; nothing the simulation reads.

## Decision 20: The modern sky's weather from the missions' records (N17, Proposed)

Status Proposed; the owner's answer to N13 decides the direction ("inferred
from the details that we have from the original game, but we can have a bit
of creative freedom on how that is expressed"). Under `MERCS_SKY=modern`
only.

- **A committed table, generated.** `mercs_texgen::weather` holds the rules
  and `data/sky-weather.csv` the table they make, one row a scene; the
  client's archive-backed census writes it (`MERCS_WEATHER_OUT`) or fails
  when the committed table is not what the records make. Every row names
  the rule behind each value. The rules and their source fields are
  [sky weather](../world-assets/sky-weather.md).
- **What falls is the original's own record.** Both builds read a `WTHR`
  chunk (what falls) and fall rain or
  snow round the eye: rain on three `WOL` maps, snow on three `IVA` maps,
  and on two `MCC` maps a slow fall in dark brown this project calls ash.
  This corrects decision 17's premise that no mission authors weather.
- **The rest from the records**: night, dusk and day from the authored
  lights and fill; the air (clear, haze, dust, mist, smoke, whiteout) and
  its haze from the fog's colour and distance; the low layer from the dome's
  sheet; the wind from `skyAnim`; a night's clouds as bright as the
  original draws its sheet, unlit.
- **The expression** is the modern sky's: a deck where something falls,
  the haze toward the horizon's colour, and veils of rain, snow or ash in
  the sky the world leaves clear. No lightning: no record carries it.
- `MERCS_SKY_WEATHER=auto` (the table) by default; `dome` is N13's reading
  of the sheet alone; `clear`, `fair`, `cloudy`, `overcast`, `storm`,
  `rain` and `snow` are review values.
- **Not done**: the falls about the eye that both builds draw, in either
  preset. Classic still draws none; that is a recovery for the owner to
  schedule, recorded with its addresses.

## Decision 21: The distant spires as geometry under the modern sky (N17, Proposed)

Status Proposed; the owner's answer to N13 ("Real distant geometry for the
spires would also be a welcome addition"). Under `MERCS_SKY=modern` only;
the original and remade skies keep the painted ring.

- **Built from each map's skyline** (`mercs_texgen::spires`): the ring's
  strip's silhouette, 1,024 columns, becomes a ring of mountains about the
  world's middle (the centre of its faces' box), its inner row 500 m past
  the farthest world face (and no nearer than 3 km), its crest 3.6 km
  further, 21 rows from 3.6 km inside the crest to 4.6 km outside it. Seen
  from the centre each column's crest stands at the painted skyline's
  elevation and nothing rises above that line; the slopes fall away with a
  width that grows with the crest's height (needles keep 200 m), cut by two
  octaves of ridged noise that spare the crest. Deterministic: integer
  hashes, the four operations and `sqrt`, a fixed polynomial for the turn.
- **Drawn as the world's far geometry**: after the modern sky, where the
  world left the frame clear, at the frame's far depth and writing none,
  backs culled, the triangles outermost row first, which orders the mesh
  against itself exactly between rows while the eye is inside the inner
  row (the world's own faces always stand in front). Lit by the key light
  and the sky's ambient, its rock the painted strip's own colour with a
  finer grain, paled toward the sky's horizon colour with distance (half
  over 35 km of air, sooner as the mission's haze thickens; the painted
  range's haze carried over). The painted range is not drawn while the
  spires stand.
- **Fogged through the sky's layer** by default: the world's fog colour
  and ramp, the depth capped at the layer's `k / sin e` of the fog's
  distance, so the feet are the fog's colour at the horizon (as the far
  world is) and the peaks clear as the sky behind them is.
  `MERCS_SKY_SPIRES_FOG=distance` fogs them by distance alone, as the
  world (and the original's unused far-scenery pass) would, which at
  1.25 km leaves them flat fog-coloured shapes: the owner's question.
- **Packages and budgets**: the client's `spire_packages` tool writes each
  ringed scene's mesh as glTF (metres) with a manifest; the runtime builds
  the same mesh from the same function at mission load.
- `MERCS_SKY_SPIRES=off` draws N13's painted range instead.

### W9's addendum: the spires' tops (wave 5, stage 4; to fly)

The owner's Q13 of stage 3: "some jagged texture issues towards the tops of
the spires ... (very noticable on bet5scn1)"; his screenshot showed the
ridge climbing in short flat-topped steps and the texture under it streaked
vertically. Reproduced on bet5scn1 from the cockpit, and read apart with
two levers on one build (`spires-ctl-1`):

- **The notches are the texture.** At a one-texel step between two columns
  the sample between them reaches the lower column's clear texel above its
  painted mountain, which the shader draws in the column's mean colour: a
  dark triangle under every riser, which is what reads as the staircase.
  Ramping the crests alone leaves them (`MERCS_SKY_SPIRES_DRAPE=centre`);
  any drape that holds the sample inside both columns' tops removes them.
- **The streaks are the texture.** Near the crest the rows' heights are
  capped at the painted line seen from the centre, so they lie on one sight
  line from the centre and take one strip row, each column's topmost,
  stretched down the steep face under the ridge.
- **The treads are the geometry**, and smaller: the skyline is counted in
  whole texels of the 128-row strip (about 26 m at the crest, 40 m a
  column on bet5), so a slowly rising ridge is runs of equal height a texel
  apart; 286 of bet5's 1,024 columns lie on such runs.

**Built, Enhanced only** (the spires are the modern sky's): the crests are
read as the line through each run's middle where two runs are a texel
apart (`spires::untread`; cliffs, needles and every run's middle keep their
heights, all within a texel of the count), and the painted strip is draped
by each corner's height over the top fifth of each column (`drape_top`:
the column's foot to half a texel inside the lowest of its own and its
neighbours' painted tops, smoothstepped into N17's mapping, held inside the
same tops, below a fifth of the crest's height down), so the faces below
keep N17's and S9's look. Levers: `MERCS_SKY_SPIRES_CRESTS=texels` (N17's
crests), `MERCS_SKY_SPIRES_DRAPE=centre` (N17's mapping), `guard` (N17's
mapping held inside the tops: the notches mended, the streaks kept),
`height` (the whole face draped by height: no streak anywhere, but
contour chevrons in the gullies). The mesh, its budget and its draw are
unchanged: only corner heights and texel rows move. No RULE version: the
spires draw nothing the simulation reads.

### W13's addendum: the spires' three seams (wave 5, stage 7; to fly)

The owner's flight note 4 of stage 6: "the distant spires in enhanced mode
seem to have several unusual vertical lines going up the them for the spire
that's out due north ... The bottoms of the spires are also exposed at
ground level on gra4scn1, making them see-through at the bottom ... on
gra1scn1 ... the spire collapses sharply to ground level at exactly due
west, with sharp lines up either side of it." Three faults, each reproduced
on the base build from a fixed camera (`MERCS_INSPECT`) at the bearing he
named, the ring's strip dumped (`MERCS_SKY_STRIP`) and read column by
column. The HUD's tape reads a bearing as the heading's negative (`compass`:
`-(heading)`), so its north is `+z` (azimuth 0 of the ring) and its west is
`+x` (a quarter turn round).

- **The lines due north are the ring's wrap.** `spires::build` closes the
  ring through its first corners, so the quads between the last column and
  the first take the first column's `u` (`0.5 / columns`) against the
  last's (`1 - 0.5 / columns`): across one column's width at azimuth 0 the
  strip is sampled backwards over its whole round, every column's streaks
  squeezed into a sliver up the spire. `close_seam` copies each row's first
  corner after the mesh with `u` one more (the strip's sampler repeats
  round) for the wrap's quads.
- **The collapse due west is a hole in one column.** Column 245 of
  `SKYDOME`'s 1,024 (gra1's and gra4's ring, at `+x` and about four degrees
  toward north) holds one texel at alpha 248 against the mountain level of
  249 (the strip's top less six), thirteen texels up a needle 86 tall;
  `sky::silhouette` counts a column's mountain from its base to its first
  texel under the level, so that column's crest stood at 13 and the spire
  fell to the ground there between two tall columns, its sides the sharp
  lines. Four more columns hold holes of one or two texels (5, 389, 645
  and 735, each three or four texels short of its top). `sky::silhouette_through` reads past holes of up
  to two texels; the spires' heights and their drapes' tops take it. The
  painted range and the remade ring keep `silhouette`.
- **The open bottoms are the innermost row's height.** `build`'s innermost
  row stands three widths in from each crest, where `fall` leaves a
  fortieth of its height (about 70 m under the tallest), and nothing hangs
  under it: from an eye on the ground the sky shows under every spire's
  foot, a pale band between it and the world's farthest ground. `hang_skirt`
  hangs a wall from each corner of that row to the ring's inner radius
  under the floor's plane, facing the centre, in the row's colour and strip
  row, drawn last; the spires stand behind everything the world draws, so
  it shows only where the world leaves the frame clear under them.

`MERCS_SKY_SPIRES_SEAMS=authored` (or a list of `wrap`, `holes`, `skirt`)
leaves them as before, the control. Every ringed map's spires take the
wrap and the skirt; the holes change five columns of `SKYDOME`'s ring and
whatever columns other rings hold. Classic is untouched (no spires). No
RULE version.

### W14's addendum: the spires' feet (wave 5, stage 8; to fly)

The owner's Q16 of stage 7: "The spires are all fixed. Thanks. There is one
spire out to 55 degrees on gra5scn1 that looks like it's floating above the
ground and may need to be settled, but all others are good now." No gra5
flight of his is recorded in stage 7 (his three gra4 flights are, the third
ending on the plain north of gra4's remade ground), so the spire was looked
for on both maps along the HUD's bearing 55 (`-sin`, `cos` in world axes,
W13's reading of the tape) from each start and from the places the missions
send a pilot. **Found on gra4** from the plain where that flight ended: a
pale band of the sky's horizon colour between the far ground and the foot
of the twin peaks at 55 degrees, the spire standing on nothing; from gra5's
start and its Nav Alpha no band shows, the relief there reaching the feet.

- **The cause is the spires' own mesh.** `build` skips a quad whose four
  corners all stand under a metre, as flat on the ground. Under a spire the
  slope falls to nothing well inside the innermost row, so its innermost
  quads are skipped, leaving a strip between the lowest quad drawn and the
  innermost row W13's skirt hangs from. From an eye a few metres up that
  strip lies a hair under the horizon; the floor plane covers it, but the
  relief ground (drawn in the floor's place to its square, and below the
  floor's plane in its hollows) stops short of it there, so the sky shows
  through. Read apart on the stage 7 build: the band goes with the flat
  floor (`MERCS_RELIEF_GROUND=off`) and with the painted range
  (`MERCS_SKY_SPIRES=off`); it stays with the skirt left out, the relief's
  per-view cull off, the ground's early depth test off, the spires a hair
  in front of the far plane and either face culled (scratch builds), and
  no ground fragment lands in it (the ground drawn flat magenta, and cyan
  past its square); the spires' glb (the coordinator's `spire_packages`)
  drawn from the same eye shows the strip open, and closed once the
  skipped quads are put back.
- **Built, Enhanced only**: `spires::fill_feet` puts back, for each column
  whose quads are not all flat, the flat quads under its lowest drawn quad
  down to the innermost row, wound as `build`'s, after its triangles and
  before the wrap's seam, so the spire's surface runs unbroken from the
  skirt to its crest (gra4's ring gains 928 quads, gra5's 1,095; a column
  flat all the way out, a gap between spires, gets none, so the gaps keep
  the sky to the horizon the owner accepted). The corners only the feet
  use take the strip row of the foot above them (after the drapes, which
  map every corner's row again). From gra4's plain the sky-coloured pixels
  in the band under the twin peaks go from 672 to 122 with the eye 15 m up
  and from 283 to 1 at 9 m; the feet, flat and facing the dusk sun, draw a
  warm rock. `MERCS_SKY_SPIRES_SEAMS=feet` leaves them as before (and
  `authored` all four mends). Classic is untouched (no spires). No RULE
  version.

## Decision 22: Two shallow materials blended on the ground (N12, Proposed)

Status Proposed; a pilot, **off by default** (`MERCS_MATERIAL_BLEND`). The
owner's review of 2026-10-05: "many of the ground and terrain textures
repeat a bit too much ... we could also add something similar to source
engine's WorldVertexTransition system to smoothly blend two different
materials together on surfaces". Neither original build draws more than one
image on a face; this is an Enhanced presentation departure, listed in the
divergences, and nothing here reaches the simulation, the relief, the
dressing or a recording. A capability demonstration, not approval of its
artwork: both materials are the interim set's.

- **Where it draws.** The paired shallow layer (G4b's slope materials, the
  planar world-XZ projection at the shared 16 m repeat) of every draw whose
  pair's shallow material has a row in
  `resident_world::material_blend::PAIRS`. The pilot has one row:
  SIG1GROU (red-orange laterite) with ROG1GRO3 (red-brown gravel), both
  seamless recipes. On `sig2scn1` that is the floor quad (ground detail
  off), the relief ground (on), and the original or remade canyon sheets
  whose SIG1CLIF key shares the pair. Only the GPU world's material path
  draws it; the CPU stage, the nearest fetch and Classic are untouched.
  `MERCS_MATERIAL_BLEND_PARTNER=<recipe>` swaps the partner for a comparison.
- **How the weights are stored: a world-space mask.** 512 x 512 bytes (red)
  over 12.8 km, 25 m a texel, centred on the flight's start to the nearest
  100 m and held at its edges, in a read-only storage buffer the material
  group binds (binding 11) and the shader filters bilinearly. Rejected:
  - *A vertex attribute* (Source's own choice). The floor is one quad, the
    relief ground is 17 x 17 tiles at four spacings, and a remade sheet has
    216,000 triangles at level 0 and a few thousand at its coarsest. Their
    vertices are unrelated, so per-vertex weights would change at every
    level change and part along every floor/sheet join, and no package or
    tile carries such an attribute.
  - *A texture.* The material group's layout is bound twice by the ground's
    pipeline (groups 2 and 3, the legacy steep material, share it), so every
    texture added to it counts twice in the ground's fragment stage. Summed
    as WebGPU counts, that stage held 1 + 7 + 7 = 15 sampled textures; the
    partner's two maps take it to 19, and a mask texture would make 21,
    against a default limit of 16. wgpu 26 checks the largest group rather
    than the sum (`PerStageBindingTypeCounter::merge` takes the maximum)
    and the RTX 3090 allows far more, so both would draw here, but the mask
    should not add to a count that is already past the portable limit. A
    storage buffer adds no texture, and the mask's field is smooth at 25 m,
    so a 4-load bilinear loses nothing to hardware filtering and levels.
  A world-space mask is the same for every surface at a point, so the blend
  crosses floor/sheet joins, UV boundaries and every level unchanged.
- **How the weights are made** (`Driver`): `landform` takes recipe 3's
  landform weight (N16, `mercs_terrain::region`) for one landform
  (`MERCS_MATERIAL_BLEND_LANDFORM=hills`, the default, or `rolling`,
  `plains`) under the scene's own seed, the same field with ground detail
  off or under recipes 1 and 2 (`relief_install::landform_weights`, tested
  equal to `Relief::landforms`); `noise` a three-octave value noise (260, 110
  and 47 m) seeded by the scene's name; `mask` an authored greyscale PNG
  (`MERCS_MATERIAL_BLEND_MASK`, red, columns along +x, rows along +z,
  stretched over the 12.8 km). The mask holds the field; the shader takes it
  through the driver's band (landform 0.25-0.75, noise 0.42-0.58, an
  authored mask as painted).
- **One weight for every channel.** Both materials are sampled in the paired
  layer's planar frame (`u` along +x, `v` along +z), so their tangent
  normals share a frame and mix directly; the partner's normal x/y,
  roughness and occlusion are packed into one map and its z rebuilt. The
  field, pushed by the variation layer, becomes a weight; the two layers'
  heights (half occlusion, half brightness) lead the edge
  (`MERCS_MATERIAL_BLEND_EDGE`, 0 the weight as it is, 0.5 by default, 1
  crisp), and that one weight blends albedo, normal and ORM together. A
  weight of 0 or 1 stays where it is.
- **The larger-scale variation.** A two-octave integer-lattice value noise
  (47 m and 173 m, the same bits on every device) brightens or darkens both
  layers by up to `MERCS_MATERIAL_BLEND_VARIATION` (0.2) and moves their
  roughness with them (darker reads damper and smoother), and pushes the
  weight so borders are not the mask's own curves. The paired layer itself
  is drawn a second time, turned 36.9° (a 3-4-5 rotation) and at 19 m, in
  90 m patches, its normal turned back into the paired frame
  (`MERCS_MATERIAL_BLEND_TURN=off` is its control); that is what breaks the
  laterite's visible 16 m grid of dark blotches. The partner repeats every
  23 m (`MERCS_MATERIAL_BLEND_REPEAT`).
- **Precision.** The eye's place on the mask and its phase in the partner's
  repeat are reduced in `f64` on the CPU into a new last vec4 of the world's,
  the fan pass's and the ground's `Frame` (`blend_origin`), as the slope
  phase is; within the mask a position is about 1 mm in `f32`. The turned
  layer's coordinate is taken from that place and wrapped per fragment.
- **The steep slope controls are untouched.** The steep band (per pair,
  `band_for`), its triplanar rock and the `dot(n, p)` flip are applied after
  the blend as before: the shading review's `mask` channel is identical with
  the blend off, `landform` and `noise` (0 differing pixels over 34 views at
  strength 20 and with ground detail off). The steep band in the hills is
  N16's open question and is not changed here. The debug channels stay
  truthful: `albedo`, `bumped` and `light` show the blended layer, and a
  new channel, `MERCS_SHADING_DEBUG=blend` (7), shows the partner's share
  (red), the variation (green) and the turned layer's share (blue), scaled
  by what the steep rock leaves.
- **Cost, counted.** No pass, draw, copy or bind group is added. Per paired
  shallow fragment with the blend on: up to 5 more filtered samples (the
  partner's two only where its weight is over 0, the turned layer's three
  only inside its patches and where the partner does not cover it all), 4
  storage loads and 12 integer hashes (three noise octaves); nothing where
  the steep rock covers the layer. Skipping a layer whose share is 0 is
  exact but for rounding: 14 pixels of 70 million differ from the build
  that sampled everything. With it off: the shader takes one uniform branch,
  the world and ground frames grow by 16 bytes, the material block by 32
  bytes (48 to 80), and each material group binds a 16-byte empty mask. On
  `sig2scn1` at 2048 the two SIG materials each carry the partner's two maps
  and a 1 MiB mask: the device holds 1,431 MiB of maps against 1,344 MiB
  off (the budget counts a full material per partner, 1,472 MiB). The mask
  is made once a flight, 262,144 field evaluations on the texture thread.
- **Lever off is the launch base to the pixel**: 0 differing RGB pixels over
  13 self-test frames in seven cases (GPU and CPU world, Enhanced and
  Classic, ground detail off and 20), against 15,244,392 for the nearest
  filter. The GPU test `a_blend_draws_its_partner_where_its_mask_says`
  holds both ends: a mask of 0 draws as no blend (0 of 40,162 pixels
  differ) and 255 draws the partner (40,162 of 40,162).
- **Not decided here** (the owner's): whether to adopt it beyond the pilot,
  and with which driver; the partner material; whether the hills take it.

## Decision 23: The modern sky is Enhanced's sky (S7, wave 5; number a placeholder)

Status **Accepted, to fly**: the owner asked on 2026-10-14 whether the
modern sky had been rolled in ("Was the new sky roled in as well?"), and
chose to have it after stage 2b's first lanes. It takes decisions 17, 20
and 21 out of the prototype stage, with his answers to N13 and N17 (Q43-48,
Q60-66) as their look. Decision 19's band is unchanged. A presentation
departure under [ADR 0019](0019-the-ruleset-switch.md), done end to end as
[ADR 0052](0052-point-lights-fall-off.md) is.

- **`Presentation::sky`** (`SkyStyle`): `Original` in Classic's column,
  `Modern` in Enhanced's; `Remade` (decision 13) stays selectable. `RULE`
  version 24 stores it (after A6's 23, numbered at integration); an older
  career takes its preset's column, a Classic one playing the remade music
  included, so an Enhanced career opens on the modern sky; **a recording
  that predates it replays under the original's sky**, as it was flown.
  `look_preset` and `dressing::classic_look` set the sky aside, so choosing
  a sky moves the sky and nothing else (the shadows and the world's repairs
  follow the look).
- **The lever.** `MERCS_SKY=original|remade|modern` (`classic` is
  `original`) is laid over the flight's presentation, makes a flight Custom
  and is read again where the sky is built (`sky_remade::chosen`), so a
  replay, whose ruleset is pinned, still takes it. `enhanced`, T5's old
  spelling of the remade sky, is no longer read. The Options page's
  Presentation group carries a switch (the modern sky, or the original's
  dome); the review launcher's `-Sky` takes `modern` and, left empty, the
  preset's sky (its Classic block sets `MERCS_SKY=original`).
- **Where it is drawn.** Enhanced draws the modern sky where the mission's
  backdrop is a planet's dome (decision 17's rule: eight or more ring faces,
  bound or not; 65 of the 108 scenes), with the weather table (`auto`) and
  the spires on. A mission whose backdrop is not a planet's dome (a space
  station's dome, an arena with none) draws the original's backdrop, as
  flown, and decision 19's band over it where the world is fogged; its log
  says so (`sky: modern (...), but this mission's backdrop is not a planet's
  dome`).
- **Classic keeps the original's sky**: its column chooses it, Classic's
  look builds no modern or remade sky whatever is chosen
  (`RemadeSky::requested_for`), and the device still declines both under
  Classic's look and the nearest fetch (K6's linear filter samples the
  original's dome, untouched).
- **No pale range** (the owner's Q47, "the paleness of it is a bit
  distracting so I would keep it to the original colours"). Where the
  spires stand, the painted range is not drawn (`painted_range`, tested);
  the default builds spires wherever a ring's skyline is read, so the
  painted range draws only with `MERCS_SKY_SPIRES=off`, and then in the
  painted colours alone: the paler, farther range N13 drew behind it is
  removed from the shader. The spires' own aerial perspective toward the
  horizon (half over 35 km) is decision 21's, which the owner approved
  (Q61: "Looks good to me").
- **What changes in a frame** (S7's self-tests on `sig2scn1` and
  `mcc2scn1`, ground detail 20, props on, against the build before): only
  the sky the world leaves clear (365-401 K pixels a world frame on sig2,
  104-268 K on mcc2), and two small sets beside it: the far world faces
  decision 19's band used to fog (6.7-10.6 K pixels on sig2, steps up to
  58; the modern sky draws its own band in the sky alone, so those faces
  are as with the band off), and HUD pixels over the sky (up to 1.9 K, at
  most 16 levels, the translucent HUD over a different sky). Classic, the
  space dome of `spa1scn1` and `-Sky original` under Enhanced match the
  build before to the pixel.
- **Cost** (counts; the coordinator times it). One full-view pass a view
  as before, at a mean of 5.3 texture samples a sky pixel and at most 6 on
  sig2's chase view (`MERCS_SKY_DEBUG=taps`, `sky_taps_report.py`), down
  from N13's 7.3-8.6 with the farther range gone; the spires one indexed
  draw a view of 35,388 triangles on sig2 (35,666 on mcc2), 21,504
  corners. At sig2's chase view's sky share (9.4 %) two 2,364-square eyes
  take 5.6 M samples a frame; were every pixel sky, 59 M.

### S9's addendum: the green maps' spire haze and the arenas' dome (wave 5, stage 3; to fly)

The owner's answers to stage 2b (2026-10-15): Q6, the spires paler and
bluer than the original's painted mountains on rog1 and mcc4, "Yes please"
to lightening their haze on the green maps; Q8, the Solaris arena,
"Original dome." Q5 (the band on the original's sky, kept), Q7 and Q30
(the rest of the modern sky, kept) stand.

- **What makes the spires pale** (decision 21's shader): the air, toward
  the sky's horizon colour over 35 km (shorter as the weather row's haze
  thickens), and the world's fog through the sky's layer, `min(depth/fog,
  k/sin e)`, which fogs their feet to the fog's colour, as the sky behind
  them is. Measured over the 58 ringed maps (S9's census: the spires'
  pixels in the chase frame, by the modern sky against itself with
  `MERCS_SKY_DISTANT=off`, against the original's painted range at the
  ring's place, by `MERCS_SKY_SPIRES=off`, read in the original sky's frame
  with the band off), the spires' band is lighter than the painted band by
  9.8 to 22.4 L* on the green day maps where the fog reaches them (bet1,
  bet3, bet5, dou1, rev1, rog1, sur1, wou1), and stands 4.1 to 11.6 L* off
  the sky behind it where the painted range stands 10.5 to 25.8 off the sky
  above it. It is no green maps' fault alone: the deserts are as pale
  (dom1 +29.6, mcc1 +28.0, dow2 +25.2), a question to him.
- **The row.** `crates/mercs-texgen/data/sky-spire-haze.csv`, authored (not
  the generated weather table): a scene's `clearing`, `0..=1`, the share of
  both palings the spires are spared (`SpireFrame::clearing`, the light's
  colour's `w` in `sky_spires.wgsl`). The value is the one that brings the
  band's mean L* to the painted band's, read off renders at 0, 0.5 and 1,
  capped at 1: bet1 0.95, bet3 1, bet5 1, dou1 0.75, rev1 0.75, rog1 1,
  sur1 0.70, wou1 0.85. Every other map is unchanged, its frames equal to
  the build before to the pixel.
- **Which maps are green**: the grassland biome (`mercs_dressing::biome`,
  by the floor image: `GRASS00`, `OUT1GROU`, `REV1GRO1`, `SUR1GRO1`,
  `WOU1GRO1`, `ROG1GRO1`, `WOL1GROU`), 19 maps. Of them, bet2 and bet4
  (night; the spires already darker than the painted range), out1 to out4
  (no fog: the clearing moves their band under 1 L*, so the haze is not
  what pales them; out3 a night) and wol1 to wol5 (within 2 to 4.6 L* of
  the painted range already) take no row. `mcc4`, a sand map under dust fog
  that the owner named, and `mcc7`, its twin (the same floor, fog, city and
  weather row), take 0.65: their band's L* is near the painted band's
  (+3.3) but it barely stands off the fogged sky behind it (1.9 L* against
  the painted range's 24.2), and 0.65 is the L* match.
- **The lever.** `MERCS_SKY_SPIRES_CLEARING=off` draws every map's spires
  as N17 did; a number in `0..=1` sets it on every map (review). The log's
  modern sky summary names the row (`the spires' haze cleared: ...`).
- **The arenas.** All six Solaris scenes (`sol1`-`sol6`, the prefix T5's
  recipe 4 holds flat; walled arenas, sol1 and sol4 under a roof) have a planet's
  dome by decision 17's rule (eight ring faces, bound or not) and drew the
  modern sky's clouds with no spires. Where the modern sky is chosen, an
  arena now draws the original's dome (`sky_remade::for_scene`, before the
  modern sky is built), with decision 19's band over it where the world is
  fogged (sol1 only; Q5's "Keep it"); its log says so (`sky: the original's
  dome on sol5scn1, a Solaris arena`). The remade sky (a lever) is kept
  where asked. `MERCS_SKY_ARENAS=modern` draws the modern sky there, as S7
  did (the control).
- **No RULE version.** `Presentation::sky` (RULE 24) stores the column, not
  what it draws on a scene: an Enhanced career still stores the modern sky,
  and the exception and the rows are how that column draws, as the weather
  table is. Neither reaches the simulation, a recording's checked fields or
  a save, so an older career or recording needs no version to keep
  anything: a recording replays the same simulation and draws today's sky.
- **Cost**: the clearing rides in a float the spires' uniform already
  carried unused (no new pass, sample or byte); an arena draws the
  original's dome and band as a space station does.

## Decision 24: What falls round the eye, and lightning on the rain maps (W7, wave 5; number a placeholder)

Status **Accepted, to fly**: the owner's Q62 ("classic should get the
recovered falls as a correction and enhanced gets a modern near-field
rain/snow pass"), Q63 (mcc3's fall stays ash, "what you have") and Q64
(lightning on the rain maps: "bright light and illuminated scene and
cockpit, loud crack sound and all"). A presentation setting under
[ADR 0019](0019-the-ruleset-switch.md), done end to end as
[ADR 0052](0052-point-lights-fall-off.md) is. It closes decision 20's *Not
done*.

- **`Presentation::falls`** (`Falls`): `Recovered` in Classic's column, a
  correction (both builds drew them, this client did not); `Modern` in
  Enhanced's; `None` the control and a recording's that predates the
  setting. `RULE` version 26 stores it, after M6's missile aim at 25. An
  older career takes its preset's column, the falls
  following the look's with the music and the sky set aside;
  `look_preset` and `dressing::classic_look` set the falls aside, so
  choosing them moves nothing else. `MERCS_FALLS=none|recovered|modern` is
  laid over the presentation and read again where the weather is built
  (`falls::chosen`); the Options page's Presentation group carries a switch
  (the modern falls, or the original's); the review launcher takes
  `-Falls`, `-Lightning` and `-LightningAt`.
- **Classic: the original's falls** (`falls::recovered`), read in both
  builds to the draw (what falls, *The
  falls, read to the draw*): nine cells round the camera, the record's rate
  each, at most 45 alive, from 10,000 units above the world's zero, freed
  at zero with no splash; a rain fall's two streaks a sixteenth of its
  velocity long, the 16-bit build's sliver white at an eighth; a snow or
  ash fall's dash, a quarter of its own drift, in its table's palette
  entry by depth, the 8-bit build's colour (the 16-bit build computes the
  entry and draws a fixed grey). Host choices, labelled: its own random
  stream (the original draws from the simulation's), a step of at most
  three ticks (about the original's frame) and four seconds of falls
  filled on a flight's first frame, a line one of the original's 480 lines
  wide, and the run's effect depth (sorted, since Classic's corrections).
- **Enhanced: a modern near field** (`falls::modern`). A box of 28 by 16 by
  28 m about the camera, its centre 2 m above the eye, holds the weather
  table's share of a full field (rain 6,000, snow and ash 4,000): every drop
  a place drawn from the scene's seed, moved by its velocity and sway and
  wrapped into the box, **a function of the mission's time alone**, so it
  holds no state, a replay and both eyes see one field and nothing pops (a
  drop fades over the outer 15 % of the box). Rain falls at 9 m/s as a
  streak of its fall in 0.08 s, 6 mm wide, fading from head to tail; snow
  at 1.1 m/s and ash at 0.8 m/s, as flakes of 3.5 and 2.4 cm that sway; the
  drift is the record's sideways-to-down ratio at 0.35 of the fall; the ash
  takes the record's first palette colour (the table's R2). Lit by the
  scene's ambient and half its directional lights, drawn towards the fog by
  distance. Drawn after the trail particles in each view, its corners in the
  world projected about that view's own eye, tested against the world and
  writing no depth. Comfort: nothing nearer than 0.4 m, fading in to 1.5 m;
  a drop thinner than a pixel drawn a pixel wide at its share of the alpha.
- **Lightning** (`falls::lightning`), under the modern falls on a scene
  whose row rains (`wol1`, `wol2`, `wol4`): windows of 12 s, a stroke in
  about three of five (none in the first), each one to three pulses that
  die away in about a quarter of a second, a function of the tick and the
  scene's seed, never in the simulation. **The pulses stand at least
  0.35 s apart**, so no more than about three flashes a second, the
  guidance for full-field flashing a photosensitive viewer can bear (a
  headset's flash fills the view; a real stroke flickers faster). A flash
  lifts the scene light's ambient by (0.5, 0.55, 0.7) at full, which the
  world, the ground, the remade Mechs, the dressing and the cockpit
  interior all take; draws the world's fog colour 55 % of the way to a cool
  white, so the rain's haze lights up; and lights the modern sky's clouds
  through `ModernSky::flash`. `MERCS_LIGHTNING=off` turns it off (a comfort
  switch); `MERCS_LIGHTNING_AT=<seconds>` adds a stroke.
- **The thunder**: neither archive carries a thunder sound (the census in
  the reverse-engineering document); none is invented or downloaded. Each
  stroke's clap comes due its distance's travel at 343 m/s later (2 to
  17 s) and goes to `falls::lightning::thunder`, which logs it: the hook a
  sound the owner chooses plays from.
- **Not built**: the `rain` loop the `WOL` scripts play is a sound task,
  which this client does not run (the owner's Q21 runner is later); no
  splash, wet ground or rain on the canopy.
- **What changes in a frame** (W7's self-tests at 1920x1080, ground detail
  20, props on, against the build before): on `sig2scn1`, which carries no
  record, nothing in either preset (0 pixels over 13 frames); on the eight
  weather maps only the falls and, under a flash, the light. With
  `MERCS_FALLS=none` every frame of `wol1`, `iva1` and `mcc3` matches the
  build before in both presets. Pixels changed over the 13 frames: `wol1`
  426 K under Enhanced and 20 K under Classic, `iva1` 79 K and 785, `mcc3`
  58 K and 1.2 K (the cockpit's screens and its shadows' frame unchanged).
  A flash at its peak lifts `wol1`'s chase view's sky from 109 to 252 in
  display levels, the Catapult from 52 to 83 and the cockpit interior from
  30 to 42; both eyes of the stand-in headset take the same lift.
- **Cost** (counts; the coordinator times it). The modern field, one view
  of the chase camera at 1920x1080: rain 4,200 drops, 1,689-1,941 quads
  drawn; snow 3,000, 1,165-1,334; ash 4,000, 1,615-1,855; three projections
  a raindrop and two a flake on the CPU, handed to the device in runs
  of 512 quads with the trail particles' state; a headset's two
  2,364-square eyes draw 1,911 quads each on `wol1`. The recovered falls:
  126 alive on `wol1` (128 streaks a view), 135 on `iva1` (55 dashes), 180
  on `mcc3` (59). The lightning: a scene light and a fog colour a tick, and
  the sky's existing `flash`.

**Near flakes are round (2026-12-23).** Each flake was one plain square, whatever its size, and near the camera the squares
showed (the action shots of that day; the owner: "I do agree with the faults"). A flake of 3 pixels or more is now a soft,
slightly uneven round: its middle at the flake's alpha, its rim clear, in four quads. It takes nearly the light its square
did. Smaller ones stay one dot. Ash the same.

### The thunder and the comfort row (W8, wave 5 stage 3)

Status **Built, to fly** (2026-10-15). A section of decision 24, not a new
decision; no `RULE` version (sound and a machine setting reach no save and
no recording).

- **The owner's thunder plays at the hook** (his Q9: "I have three good
  thunder sounds ready to go"; the format named as 44.1 kHz mono 16-bit
  PCM). `assets/thunder/thunder{1,2,3}.wav`, committed as delivered with a
  README naming them his (`MERCS_THUNDER_SOUNDS=<directory>` moves them).
  Each stroke's clap (`falls::lightning::thunder`, from `Client::step`, its
  travel delay applied) is kept by the weather and played at the frame's
  sound pass (`falls::thunder`, beside the sound tasks' pass, so heard from
  the camera and in a headset from the head):
  - **which of the three**: the one the stroke names, `Stroke::variant`,
    drawn from the scene's seed with the stroke's other draws, never the
    simulation's random stream;
  - **how loud**: the clap's loudness (`1` at 600 m to `0.2` at 5.4 km) as
    the voice's level;
  - **from where**: `Stroke::bearing`, drawn the same way, at the stroke's
    distance from the listener, panned by the host's law as every placed
    sound (`SoundHost::pan_for`, the law `request_heard_from` takes). The
    one-shots' distance stand-in (`MERCS_AUDIO_FALLOFF`, fitted to a fight's
    tens of metres) is not applied: it would drop a clap kilometres off,
    and the clap's loudness is its own distance law;
  - **held** with the mission menu, the pause key and a lost focus, as the
    sound tasks and the music;
  - **Enhanced only**, as the lightning is (his Q10): there is a storm only
    under the modern falls on a rain map. `MERCS_THUNDER=off` plays none.
- **A 16-bit path for the project's own sounds** (`mercs_audio::own`).
  Every original voice is unsigned 8-bit mono, and the mixer kept every
  one-shot so; a nine-second roll at 8 bits loses its tail and its depth.
  The mixer gains **three voices of their own** (`OWN_VOICES`, after the
  one-shots' sixteen and the sound tasks' eight, `MIXER_VOICES` 27) that
  play a whole signed 16-bit sample once at its own rate, resampled as any
  voice. **A clap takes no fight's voice, and no fight's sound takes a
  clap's**; three claps can sound at once (a stroke at most every 12 s
  window, a clap up to 18 s late and 9 s long), and a fourth takes the one
  with the least left. The archive's sounds keep the 8-bit path, unchanged:
  `an_archive_sounds_samples_and_mix_are_unchanged` (mercs-audio,
  archive-backed) holds an `SFLX` one-shot's and a `RIFF` loop's decoded
  samples and their mix at 11,025 and 48,000 Hz to digests taken at the
  build before.
- **The comfort switch is an Options row** (his Q11, "Yes"): *Lightning
  flashes on the rain maps*, on the Presentation page beside the falls'
  switch, on by default, kept with this machine's settings in
  `graphics.json` (`Graphics::lightning`; a file from before the row reads
  it on), as the other comfort setting (*Less flashing*) is.
  `MERCS_LIGHTNING` overrides it and the row says so. Off turns the flashes
  off (no light on the sky, the scene, the fog or the cockpit) and leaves
  the rain and the thunder: the storm still strikes, unseen.

## Decision 25: buz1's runway paved and the decals redrawn, Enhanced's remade images (P10, wave 5 stage 8; number a placeholder)

Status **Proposed, built, to fly**. The owner's Q9 of stage 7: "lets make
the runway a paved texture please and I'd also like to remake the '07'
decal on the start of the runway at higher resolution (and the same goes
for any other decals/billboards in the game, preferably)", and of Classic:
"Agreed, enhanced only." A departure, drawn only: no face, support or
collider moves, and nothing simulated reads an image, so no `RULE` version.

**The census** (`docs/design/texture-families.md`, *Decals and
billboards*): of the images the world draws, the ones with lettering,
numerals, insignia or markings are the runway number `NUM07` (restored, 8
scenes), sol1's billboard `LRANIM01`-`32` (restored, animated), the
Federated Commonwealth fist `THFEDCOM` on structures, the streets'
markings (`STREET00`, `STREET01`), `ASPHALTS`' edge stripes and a few
facades' small signs. The last four already had recipes that keep their
layout (decisions 8 and 9: markings measured as shapes, pictures traced
along their outlines at the remade size). The two restored images had
none: a palette image's pixels are its scene's palette's, so it has no
pixel key, and the remade textures drew the archive's 64 texels, linearly
filtered, over a 33 by 61 m face.

1. **Remade images beside the committed recipes** (`mercs_texgen::remade`,
   `crates/mercs-texgen/remade/<family>/<NAME>.json`): departures, each
   naming by its `key` the image it stands in for under Enhanced. The
   families table and `recipes::committed` are unchanged; the client adds
   them to a flight's and the bake's recipes
   (`resident_world::remade_images::extend`), so they reach exactly what
   the remade textures reach (a look that is not Classic's, the remade
   textures, the GPU world, the linear filter).
2. **A restored palette image is found by its name**: its key is the
   SHA-256 of `"OpenMercs restored image key v1\0"` and its `CEL` name
   (`remade::restored_key`), set on each restored frame
   (`remade_images::restored_keys`, from `RestoredId::frame_names`).
3. **A redrawn decal draws its own cut-out** (`Recipe::cutout`: a paint
   pattern less a clear one, read at each texel's centre), so a keyed
   decal needs no original and its maps ship with the free recipes
   (decision 7). `Recipe::needs_original` now decides what is traced: a
   keyed or graded recipe without a cutout, or a structured one. No
   committed recipe sets it; no digest moved.
4. **The '07'** (`remade/signage/NUM07.json`): measured from its pixels (a
   per-row census of the painted texels and least-squares fits of the
   7's stem and the 0's outline): the 7 as stored (mirrored, the face
   mirrors it back), its stem, bar and hanging serif; the 0 an ellipse
   with its slot of a hole; black road paint with the original's worn
   brown rim along every edge; the original's cracks and chips worn
   through, each where its clear texels are. Both archives hold the same
   bytes for `NUM07` and `LRANIM*`.
5. **buz1's runway paved** (`remade/paved/BUZ1GRO3-CONCRETE.json`, and
   `-ASPHALT.json` its alternative): under the key of W13's copy of
   `BUZ1GRO3` that the strips draw (the image's key turned,
   `markings::own_key`), fitted to the strips' texels: one tile is 148 m
   across and 180 m along, the strips 68.3 m wide over its middle half
   (texels 61 to 120 of 128); concrete slabs about 7.4 by 7.5 m with sealed
   joints, a tined finish across, hairline cracks, tyre rubber down the
   middle, the mesa's sand drifted along both edges. **Concrete is the
   default**: the original's numerals are black road paint, which a pale
   runway carries and asphalt swallows. `MERCS_RUNWAY=concrete|asphalt|own`
   (`own`: W13's stone, the control). Where W13's markings do not apply
   (the slope materials off) the strips keep `BUZ1GRO3`'s recipe.
6. **A keyed face in a remade material casts by the material's alpha**
   (`world.wgsl`'s `fs_shadow_keyed`): the caster read the original
   image's alpha, so the redrawn '07' cast the original's staircase. It
   now reads the material's albedo alpha where the face draws one (not a
   world-mapped pair), cut at half: a compressed clear block keeps a few
   levels, which cut at zero cast a speckle over the whole face (shown:
   the speckle went with the half cut). Every other face casts as before.
7. **The levers**: `MERCS_REMADE_DECALS=off` draws the archive's decals;
   `MERCS_RUNWAY` above. Both read when a mission's textures are planned;
   the launcher passes them through `-Levers`.

**Not done** (listed for a successor): sol1's billboard, 32 frames of
script lettering ("Death or Glory") drawn by the stage, which takes no
material for a world face (T4a's stage albedo is the actors'); the other
traced signage is left as decisions 8 and 9 made it. (P11 did the
billboard: decision 26.)

## Decision 26: buz1's runway asphalt, and the stage draws an animated world face's remade frame: sol1's billboard (P11, wave 5 stage 9; number a placeholder)

Status **Proposed, built, to fly**. The owner's answers of stage 8: Q18,
"Make the runway asphalt in enhanced. It reads better and the new '07'
looks good on it."; Q19, the '07' stays black; Q22 (sol1's billboard),
"yes, with the next texture lane". Enhanced only, as stage 7's Q9 ("Agreed,
enhanced only"). A departure, drawn only: no face, support, collider or
stored setting moves, so no `RULE` version.

1. **The runway asphalt by default.** `MERCS_RUNWAY`'s fallback is
   `asphalt` (`resident_world::remade_images::runway_of`); `concrete`
   (P10's default) and `own` (W13's stone, the control) stay words. The
   recipes are P10's, unchanged. buz1 is re-baked into
   `imports/remake/world/p11/bake-2048-20261021` (P10's folder copied,
   buz1 alone baked again; the other seven scenes that draw the '07' keep
   their maps, since `NUM07` did not change); the next flight build's
   `ShippedTextures` names it.
2. **The stage draws an animated world face's remade frame**
   (`resident_world::stage_world`). The GPU world holds one image a face,
   so a face whose image changes as the clock runs is the stage's
   (`ResidentWorld::of`: a restored identifier that animates, a face-task
   face, a class 2 face). The stage draws the frame the clock is on by its
   index into the mission's images and looks that index up among the
   remade albedos it holds first (decision 11's path for the actors,
   `hardware::stage_albedo`). So a restored identifier's frames, each keyed
   by its name as the archive's frame is (`remade::restored_key`), are now
   jobs of the remade textures that dress the stage's images
   (`textures::jobs`' `frames`): the albedo alone, with its levels and its
   alpha (a keyed frame stays keyed), lit by the stage's flat light per
   face as the original frame is. No shader, binding or pass changes.
   - **Where**: what the remade textures reach (not Classic, the linear
     filter), under the GPU world, where the stage samples by its levels:
     `Hardware::stage_takes_world_albedo`, true with the mips (on by
     default) or the actors' albedo, both of which fill the device's shader
     with the gradient fetch. The actors keep their originals (owner D10)
     whatever this does.
   - **Which**: the restored identifiers alone. The census
     (`texture-families.md`, *The stage's animated world faces*; an archive
     test over the 108 scenes as Enhanced assembles them and with the cards
     restored): sol1's billboard is the one with recipes; the smoke and
     fire cards' frames have none (and Enhanced leaves the cards out); the
     rotor discs' blurs have none; the lattice towers' `M1TWLEGS` and
     `UTRWLD13` have committed recipes but are left (class 2 is not taken),
     since their Enhanced look is the owner's Q16 of stage 8, lattice
     geometry; the face tasks draw palette entries.
   - **The size**: a texture only these faces draw is made at most at 1024
     (`stage_world::MOST_SIZE`), eight times the billboard's 128 texels:
     its 32 frames hold about 170 MiB of albedo with their levels on the
     device, against 680 at 2048. They are made on a flight's first sol1
     mission (about 1 to 3.5 s each at 1024 on half the threads, most for
     the fullest frames) and read from the texture cache after; the bake
     does not ship them, since the stage takes texels, not BC7 blocks. Until
     they arrive the stage draws the archive's frames.
3. **sol1's billboard remade** (`remade/signage/LRANIM01`-`32.json`,
   written from the archive by `tools/remake/remade_lranim.py`; nothing of
   the original is committed). Looked at first, and measured: every frame
   is a subset of one lettering (the union of the 32 frames' painted
   texels, 3,201 of them; no frame paints outside it), and every painted
   column of a frame holds one palette entry of sol1's `SOL10NDA` (47
   (252,12,12), 10 (196,0,0), 9 (100,0,0), 8 (36,0,0)): "Death or Glory"
   is written on over frames 1 to 16, each column fading from bright to
   dark red behind the pen, wiped off from the left over 17 to 31, and
   frame 32 is empty.
   - The lettering is followed along its outline (the union's signed
     distance interpolated to 8 times the size, as decision 5 carries a
     keyed mask), thinned to its centre lines, each smoothed along its
     length so the texel steps leave no wobble, and laid as 504
     round-ended strokes, each as wide as the outline there.
   - Each frame's cutout paints the strokes that frame paints (half or more
     of the original texels a stroke covers), so the writing on and off
     follows the original stroke by stroke; its colour is laid by column as
     the frame's own runs; its broad colour is the mean of what it paints,
     so the generator's colour match keeps the fade.
   - **Lighting**: under Enhanced the stage lights the remade frame by its
     flat light per face, as it lights the archive's frame there; the 8-bit
     build drew the lettering unlit (its entries 8 and 47 are held at every
     light level, the sol1 read), and Classic holds the billboard at full
     colour (K6), but Classic draws the archive's frames. Whether the
     lettering should glow under Enhanced is put to the owner. He answered
     "Yes" (stage 9's Q3): since E7 the billboard's channel is drawn at
     full colour under Enhanced too, on the face whatever draws its frames
     ([ADR 0081](0081-sol1s-beacons-stronger-and-all-four-shown-the-billboard-glowing.md),
     `MERCS_ARENA_BILLBOARD=lit` the control).
   - At the archive's 45-tick period, by the restored registry's clock
     (E5), unchanged.
4. **The levers**: `MERCS_RUNWAY` as above; `MERCS_REMADE_DECALS=off`
   draws the archive's '07' and billboard frames (the control). Read when a
   mission's textures are planned.

**Since P12** ([ADR 0082](0082-sol1s-billboard-drawn-from-its-strokes-with-a-halo.md),
a placeholder): the owner's Q4 of stage 9, "I don't want to be spending
more than 50 MB of video memory on it". The billboard's 32 frames are no
longer made as 1,024-texel images (170.7 MiB). The stage's shader draws
each frame from the 504 strokes of these recipes (124,544 bytes on the
device), with a halo that follows the lettering. `MERCS_BILLBOARD=frames`
draws the images of point 2 as before.

## Decision 23, amended: the clouds keep their place through a wrap (round fourteen, cloud-jump)

The owner, after flying round thirteen's build: "the clouds in the sky in
enhanced mode still jump to a new position about 38 seconds into the a
mission. Can we resolve this bug?"

- **What jumps, caught first** (`MERCS_SKY_TRACE`, a line a simulated
  second of each layer's place and offset, `MERCS_SKY_TRACE=<a>-<b>` a line
  a tick; `MERCS_SELFTEST_STILLS_AT`, cockpit stills at given frames with
  their ticks). On bet1scn1 with the Mech standing at its start, the low
  layer's place across `z` runs from 0.1705 repeats down 0.0042 a second
  and crosses zero between ticks 7429 and 7432 (41.05 s); the offset the
  shader is handed steps from 0.0000 to 1.0000. Stills at ticks 7426 and
  7435: 26.3% of the top third's pixels change by more than 8 levels,
  against 1.6% over the 0.8 s before. Walking (the self-test's circle) the
  same layer wrapped at 39.5 s, near the owner's "about 38 seconds"
  (bet1scn1 is the launcher's default scene). On mcc4scn1 (the Mech at `x` 0, `z`
  149,547) the low layer wraps near tick 13799 (76.2 s): 14.2% of the
  pixels against 0.7%. The middle layer wraps on bet1 near 30 s and on
  mcc4 at 54.5 s, the high near 19 s and 35 s; at the shipped covers
  (0.30 and 0.35 against the low layer's 0.49) little of either shows, and
  mcc4's middle wrap changed 1.4% of the pixels, as much as any frame.
- **Not a clock, a bake or the fade**: the moment is where the eye stands
  in a layer's repeat and how fast the layer drifts. At the shipped
  `skyAnim` (.01, .05) and `MERCS_SKY_WIND`'s quarter, a layer wraps
  across `z` every 241 s (the low), 153 s (the middle) and 301 s (the
  high); bet1's start puts the low layer's first wrap 41 s in. The tick is
  continuous, the device's images are held at one revision throughout,
  and the modern sky's noise is made once.
- **Why a whole repeat moved anything**: `Plan::terms` wrapped each
  layer's place at one repeat (`place - place.floor()`), and
  `sky_modern.wgsl` samples the heaped and broken layers' second octave
  at `uv * 3.17` and the streaks at `uv.x * 0.3 + uv.y * 0.05`, neither
  of which repeats over one: every wrap moved the second octave by 0.17
  of its own repeat, and the streaks by 0.3 or 0.05 of theirs.
- **The fix**: the place wraps over `PATTERN_REPEATS`, a hundred repeats,
  the fewest over which every term the shader samples repeats (the
  noise and the slab's `uv * 4.0` over one, the octave over a hundred,
  the shear over twenty). The shader and every value of the look are
  unchanged; the clouds drift as before and carry on through what was
  the wrap. Under a hundred repeats an `f32` holds a layer's place to ten
  units of the widest span. A layer whose place starts below zero (the
  middle and high on bet1) now shows the one continuous field rather than
  the phase the old wrap had already stepped to; at the shipped covers
  that moved no pixel by more than 8 levels in either still before bet1's
  low wrap (17,379 pixels by less).
- **The test**: `sky_modern::tests::a_wrap_keeps_the_clouds_in_place`
  emulates `sheet`'s shape on the CPU from the noise image (and checks
  the shader still reads the octave, the shear and the slab's scale it
  emulates), a frame either side of crossings at 0, 1, 2, 37, 100, -100
  and 1,300 repeats, along each axis, heaped and streaked: the old wrap
  moves a pixel's shape by 0.11 to 0.40, the new by no more than a
  frame's drift (0.0007 at most).
- **Classic is unchanged and had no jump**: the original's scroll wraps
  bet1's sheet at 20 s and 40 s, and its stills change by no more across
  either wrap than in any other second (a mean 16.7 to 16.9 a second).
  The remade sky (decision 13, a lever) was checked in round fifteen
  (below): it does not jump.
- **Evidence**: `<lane-scratch>\cloud-jump\` (outside the repo):
  `bet1-before\`, `bet1-after\`, `mcc4-before\`, `mcc4-after\`, each
  with its `stdout.log` (the per-second trace) and its stills
  (`still-40.8s.png` and `still-40.85s.png` either side of bet1's low
  wrap, `still-75.8s.png` and `still-75.9s.png` of mcc4's);
  `c-bet1-still-b\` for Classic. After the fix the pairs change 0.1%
  (bet1) and 0.4% (mcc4) of the pixels.

### The remade sky through a wrap: checked, no jump (round fifteen, sky-remade)

The remade sky (decision 13, `MERCS_SKY=remade`) has one moving layer,
its cloud sheet, and that layer cannot jump at a wrap. `sky_remade.rs`
hands the sheet the original's scroll (`mercs_app::sky::SkyScroll`), which
wraps by subtracting 1.0, one whole repeat of the image. `sky.wgsl`
samples the sheet once, at the plane's coordinates plus that scroll,
through a sampler that repeats in both directions. It has no second
octave and no shear. A wrap moves the coordinates by exactly one repeat,
so the same texel is sampled either side of it. The ring and the panels
do not move.

At bet1scn1's and mcc4scn1's authored rates (5.52e-5 and 2.76e-4 of the
image a tick), the sheet wraps across `v` every 3,620 ticks (20 s) and
across `u` every 18,100 ticks (100 s). Both wrap together at tick 18,100.
The flight exe `e80944af` (`<flight-builds>\e80944af\`, the same sky
code as `3075abf3`) was run under Enhanced with `MERCS_SKY=remade`, the
Mech standing, `MERCS_SKY_TRACE=1` and stills either side of each wrap.
The share of the top third's pixels that changed by more than 8 levels
across each wrap, against the same-length pairs around it:

- bet1, `v` at ticks 3,613 to 3,622: 0.2% (neighbours 0.2%).
- bet1, `v` at ticks 7,235 to 7,244: 0.2% (neighbours 0.5%).
- mcc4, `u` and `v` at ticks 18,092 to 18,101: 0.1% (neighbours 0.6% to
  0.7%).

Round fourteen's modern-sky jump changed 26.3% on the same measure.
mcc4's `v` wrap at ticks 7,235 to 7,244 fell while the Mech was under
fire. The camera shook, so every pair there changed 26% to 63%. Seen at
full size, the clouds keep their shape across that wrap.

**Classic never draws the remade sky.** `RemadeSky::requested_for` builds
no remade sky under Classic's look, whatever `MERCS_SKY` asks for, and
the device's `draw_sky` declines it under Classic's look or the nearest
fetch (tests
`classic_s_look_declines_the_remade_sky_under_the_linear_filter` and
`the_nearest_fetch_declines_the_remade_sky`; since 2026-12-08 both are blocks of
`two_eyes_see_one_sky_and_the_world_stays_in_front`). A Case C run with
`MERCS_SKY=remade` logged "sky: the original's, as Classic's look keeps
it (Remade chosen by MERCS_SKY is set aside)" and drew the original's
dome.

Evidence is in `<lane-scratch>\sky-remade\` (outside the repo):
`bet1-a\` and `mcc4-a\`, each with its `stdout.log` (the trace and each
still's tick) and its stills; `crop-bet1-19.85-19.9.png`,
`crop-mcc4-39.75-39.8.png` and `crop-mcc4-99.4-99.45.png`, the wrap pairs'
skies at full size; `c-bet1-remade\` for Classic. Nothing was changed.

## Decision 27: The ASTC twin, for a device without BC (the android lane's phase D, 2026-11-29; number a placeholder)

The phone (Mali-G1 Ultra) samples no BC7, so the remade world's maps were drawn there only if made on the
device, uncompressed: bet1's 26 at 2048 took 45 s and 1792 MiB. Without the shipped BC7 folder, `Auto`
drew the originals. The owner's word (design plan, *His word*): a desktop tool bakes
ASTC files that ship ready, and no encoder enters the client.

- **The device's block format** (`compression::Blocks`): BC7 where the device has BC (every desktop, as
  before), else ASTC 4x4 where it has ASTC, else none. `hardware::request_device` asks for ASTC, and ASTC's
  HDR profile, only where the adapter has no BC, and notes the format. Before any device it is ASTC on
  Android and BC7 elsewhere.
- **The shipped folder follows it**: `texture-cache-astc` on an ASTC device, found beside
  `bundled::launch_exe()` (the app's `files/bundled` on Android). `MERCS_TEXTURE_COMPRESSION_SHIPPED` names
  either. `Auto` is remade where the folder of the device's format is found.
- **ASTC files are BC7's packed form under their own magic** (`MASTC\0\0\x01`, `<key>.astcz`), keyed by
  P8's recipe key (*Keyed by recipe*, key layout 3) under their own domain (`OpenMercs ASTC blocks v1`). An ASTC device has no
  player's cache and no encoder: a map the folder misses goes up uncompressed, as before.
- **Baked by `--probe astc-bake`**: bc7-bake's plan and texels, each level encoded by Arm's `astcenc` 5.7.1
  (`-cs -thorough` colour, `-cl -medium` data; the owner's word), its version and SHA-256 in each manifest.
  The 108 scenes: 281 maps, 963,130,261 bytes, P11's set to the recipe, slot and size. Against the
  source, ASTC beat this client's BC7 on all 26 of bet1's maps (colour +2.0 to +5.1 dB, data +0.3 to
  +11.7).
- **The traced maps at the lower tier on Android** (`Job::made_at`): never shipped and never encoded on
  the phone, they go up uncompressed at 1024. The shell's first-run build runs only where the format is BC7.
- **The rooms' maps as loose files** (`compression::Loose`, D3): `<map>.astcz` beside each map, keyed by
  the SHA-256 of its source file. The half-float light and emission maps use ASTC's HDR profile. A
  flipbook's frames and a screen's base stay uncompressed. Baked by the ignored test `room_astc_bake`: 132
  maps, 156 MB.

**Measured on the phone** (`docs/perf/PHONE_FRAME_CENSUS.md`, *With ASTC*):
- **bet1 at High**: `26 maps as ASTC, 138 MiB in place of 554`. GPU 21.7 ms against 23.1 uncompressed.
  The remade world still costs about 4 ms over the originals on Mali, spread over its shading (no part
  over about 1 ms; the register spill malioc reports costs about 0.3).
- **The world materials' anisotropy is 4x on Android** (`MERCS_MATERIAL_ANISOTROPY`, the owner's word;
  16 elsewhere).
- **The starport**: 1.23 GB of graphics memory against 1.94 uncompressed, the SoC about 11 C cooler, the
  frame rate unchanged.

Not yet: the remade Mechs' albedo, normal and ORM (D2; their other four maps hold slots and fields that
lossy blocks would break); the dressing (D4); a package that carries the ASTC folders (phase F).

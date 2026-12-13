# The phone's draw calls: what they cost, and the batching set aside (android lane, 2026-11-29)

**Status: set aside** (the owner and the lane agreed, 2026-11-29). On the owner's phone the flight is
GPU-bound, so fewer draws save CPU that does not show as frame rate. The work matters on phones with
slower CPUs; it waits until it can be measured there, or on this phone with a slower CPU stood in
(below). The census tool and three small levers from this work are on `fleet/android`, all off by default.

## What a frame draws

Measured with `MERCS_PASS_CENSUS=on` (`crates/mercs-client/src/hardware/pass_census.rs`, commit
`349885b3`): every function that records into a render pass counts its calls, printed every 600 frames as
a frame's mean. The phone: OnePlus Ace 6 Ultra (Dimensity 9500, Mali-G1-Ultra), the census window case
(`city-win`: the owner's bet1 flight replayed in the window, High, 2772x1272). Run `AJ-passes`; read with
`<lane-scratch>\android\s6\pass_census_read.py`.

| A frame | count |
| --- | ---: |
| render passes | 10 |
| draws | 1064 (689 indexed) |
| bind group sets | 1359 (460 the same group set again) |
| pipeline sets | 64 (31 the same again) |
| vertex buffer sets | 355 |

| Where | draws | bind groups | other |
| --- | ---: | ---: | --- |
| the world's pieces (`world encode_world`) | 482, one instance each | 919 (457 unchanged) | |
| the foliage (`foliage encode_foliage`) | 330: about 165 cells, laid shadows then plants | 331 | 330 vertex buffers; about 114 plants a draw |
| the world's depth prepass | 96 | 6 | |
| the world's shadow casters | 83 | 13 | |
| the stage's own draws | 34 | 47 | 34 pipelines, 31 unchanged |
| props (`instanced`) | 19 + 7 | 19 | |
| the rest | 1 to 3 each | | |

**93% of the draws are the world's pieces and the foliage's cells.**

## What they cost on this phone

From simpleperf on the flight's main thread (`<lane-scratch>\android\s6\perf-win-d.sh`, DWARF
unwinding: the driver's libraries keep no frame pointers; `simpleperf report-sample --remove-gaps 0`,
or a third of the driver's samples are dropped):

- recording the passes (wgpu-core's `render_pass_end`): **24% of the main thread**; of it the draws 12.5%
  (mostly **Mali's driver copying on every `vkCmdDraw*`**: `memmove` under libGLES_mali), `set_bind_group`
  5.1%, `set_vertex_buffer` 2.9%, `set_pipeline` 1.0%;
- `queue.submit` 10%; libGLES_mali anywhere in the stack 29%;
- the main thread runs about 63% of a core at about 80 frames a second: about 8 ms a frame, so the
  draws are about 1 ms of it.

**The frame is GPU-bound** (GPU busy 11 ms against about 7.4 ms of CPU work), so CPU saved here does not
raise the frame rate, and the window's "CPU work" column does not see a few tenths of a millisecond (the
time saved is spent waiting elsewhere in the frame). **Judge a CPU lever by its share of the main thread in
a profile**; a window run checks that nothing got worse.

## Levers built and measured (all off by default, exact)

| Lever | What | Counts | Main thread |
| --- | --- | --- | --- |
| `MERCS_DRAW_LEAN=on` (`428a3757`) | the world's material group and the stage's pipeline set only when they change | bind groups 1359 -> 901, pipelines 64 -> 33 | not measurable (window: no change) |
| `MERCS_WORLD_BATCH=on` (`428a3757`) | the world's opaque pieces drawn in order of pipeline and image (colour pass only) | bind groups -> 509 | not measurable |
| `MERCS_FOLIAGE_LIST=lean` | the foliage's cell list: a fast hasher, the makers woken only when the missing cells change, buffers kept | | `foliage::draw` 13.7% -> 10.0% (about 0.28 ms) |

Unchanged state sets are cheap (wgpu likely drops them before the driver); **the cost is the draws
themselves.** Sorting the world's pieces for the depth passes as well doubled their draws (they join a
placement's pieces across images): sort only the colour pass.

## The batching set aside

### The foliage: 330 draws to about 12

Today each cell has its own instance buffer and its terms in a uniform slot (a dynamic offset a draw),
and each class and level has its own corner count, so a draw cannot span cells. The design that does
not depend on how Mali's driver handles indirect draws:

1. **One pooled buffer** for every held cell's plants (storage and vertex usage), with an allocator
   (cells vary in size; a free list, grown and repacked when it fragments).
2. **The cells' terms in a storage array** indexed by the drawn cell's number, in place of the uniform
   slot and its dynamic offset.
3. **A compute pass a frame** gathers the drawn cells' first `count` plants (the plants tall enough to
   see, already sorted tallest first) into one stream, nearest cell first, writing each plant's drawn
   cell number beside it.
4. **One draw per class, level and pass** (laid shadows, plants; depth first where its lever is on):
   about 12 draws.

Exact but for the order of plants at exactly equal depth. Check how the laid shadows blend before
reordering them. Cost to build: several hours (allocator, compute pipeline, `foliage.wgsl`, the
shadow pass, the desktop's exactness pairs).

An alternative, smaller step: multi-draw indirect (`Features::MULTI_DRAW_INDIRECT` and
`INDIRECT_FIRST_INSTANCE`, both to be checked on the phone's adapter), each cell an indirect draw
whose first instance is its offset in the pool and each plant carrying its cell's number. Whether Mali's
driver spends less CPU on one multi-draw than on its draws one by one is unknown: measure that first
with a probe.

### The world: about 500 draws

**No two pieces in a call share a mesh** (the tally `n: world pieces drawn` equals `n: world pieces'
meshes`): every placement's faces have their own index range, so instancing joins nothing. The routes:
multi-draw indirect (a run of pieces with one pipeline and image as one call, each piece's placement as
its first instance), or a placement number per vertex so runs of one image across placements draw as
one range. Bigger than the foliage's; do it together with it if batching is taken up.

## How to measure it when it is taken up

- **A slower CPU on this phone**: `MERCS_ANDROID_CORES` (`cpu_hint.rs`) pins the main thread to chosen
  cores. On the middle or the small cores the frame becomes CPU-bound and fewer draws show as frame
  rate. Find a core set where the window flight is CPU-bound first (the frame rate falls and GPU busy
  stays about the same).
- Or a slower phone, if the owner has one.
- The draw census (`MERCS_PASS_CENSUS=on`) before and after; a DWARF profile's share of the main thread
  (`s6\split_fn.py <samples> <tid> <symbol>`).
- Exactness on the phone: the city self-test's stills, **with `MERCS_DRESSING=off` for anything that is
  not the foliage**. With the dressing on the stills catch the foliage's cells ready in some runs and
  not in others.

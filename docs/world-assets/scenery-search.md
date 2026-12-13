# Deterministic scenery search (G6)

The owner's wave 3 D6 authorizes a faster scenery search in `mercs-sim`.
`scenery_search::TargetIndex` adds a conservative hierarchy above the existing
sphere, box and polygon collision tests. It changes no collision shape, support
height, AI policy, recording format or rule. It applies to both presets; there
is no new gameplay lever or departure from the simulation's previous answers.
ADRs 0048 and 0049 remain Proposed.

## Search and ordering

The index groups contiguous targets into leaves of at most eight. Parent boxes
are the union of their children. A preorder traversal skips a rejected subtree;
a surviving leaf visits its targets in their original order. It allocates
nothing per query and does not sort candidates or prune by nearest distance.
The original order of actors, scenery, thrown parts and stand-ins is retained,
including each caller's equal-distance tie rule.

Rejection uses the narrow phase's own `f32` slab operations and parallel-axis
threshold. Every accepted target already has to pass that slab gate, including
a sphere target or a polygon range. A union box contains each child's slab
interval under the same monotone arithmetic; a rejected group therefore cannot
contain an accepted target. A tighter `f64` geometric test would not be the
right oracle for rounded `f32` boundary hits. Invalid bounds fail open, and tiny
lists use the exhaustive iterator.

The existing `SupportSurface` grid is unchanged. Support still tests the same
boxes, triangles and relief field. The support suite's exhaustive comparison
and moving-surface tests remain part of the simulation test run.

## Invalidation and cost

`MissionRuntime::step` rebuilds the hierarchy after `step_path_tasks`, before
rays, AI avoidance and actor sweeps. Rebuilding scans each target once and
unions the parents, O(N), reusing its vector allocation. No triangle data is
copied. During the remainder of a step, relief can append targets; these form
an exhaustive ordered tail after the indexed prefix. Destruction changes only
removal flags: each caller retains its previous filtering, including the
existing actor sweep/avoidance behavior toward removed entries.

At the end of the step the index is cleared while retaining allocation.
Queries outside a step are exhaustive. This matters because scenery is a public
`Vec`: callers, tests, sheet installation and world replacement can edit it
between steps without an invalidation API. No cached bounds survive those edits.
A future writer that modifies the scenery prefix during a step must rebuild or
clear the index before another query. Movement after the rebuild is not allowed.

Projectile updates build one index for the immutable target slice and reuse it
for every projectile's sweep. An empty pool skips construction; seekers still
read the complete target slice. Target lists of eight or fewer are exhaustive.

On the 64-bit build a node occupies 48 bytes. There are fewer than N/2 live nodes
for N > 8, hence less than 24N bytes of live bounds, plus vector spare capacity
and its header. Runtime capacity follows the largest indexed scene seen; the
projectile index is temporary. This is in addition to the original target list.
Candidate reductions below do not include rebuilding cost and are not timing
claims. Quiet performance checks must measure construction and traversal too.

## Correctness evidence

The new synthetic suite compares complete ordered hit lists, including distance
and all normal components as float bits. It covers boxes, terrain triangles,
vertical/diagonal/zero-length rays, exact edges, ties, coordinates at +/-1e8,
nonfinite inputs, malformed boxes, moving and replaced targets, logical removal,
appended tails, shrinking lists, and the line-of-fire overlap exclusion.
Direct runtime tests compare indexed and exhaustive reticle/aim, world sweep,
AI probe and line-of-fire results across updates, then verify clearing at return.

The grid fixture makes 10,404 queries against 1,024 targets: 88,272 narrow-phase
candidates versus 10,653,696 exhaustive candidates, with all 7,145 ordered hits
identical. The same queries perform 120,456 broad-group tests; rejection work is included alongside the narrow-candidate count.

The archive oracle uses target corners and centres with vertical/diagonal rays:

| Scene | Targets | Indexed candidates | Exhaustive candidates | Identical ordered hits |
| --- | ---: | ---: | ---: | ---: |
| sig2scn1 | 75 | 10,740 | 33,750 | 753 |
| lut4scn1 | 113 | 22,104 | 76,614 | 1,472 |
| bet1scn1 | 168 | 34,315 | 169,344 | 2,432 |

`mission_fight` passes all five archive tests, including ground relief on/off
and the exact lazy-versus-prebuilt-relief checkpoints. See the worker report for
final checks, the soak anchor and deferred coordinator checks.

## Reproduce and continue into G5

Run from the relevant worktree with `CARGO_BUILD_JOBS=1`, its own target directory,
and `MERCS_PRJ` set to the installed-tree **MW2.PRJ file**. Use `MERCS_RELIEF=off`
for a true rule-off control: `0` enables the rule at flat strength.

```powershell
cargo test -p mercs-sim --release --locked scenery_search -- --nocapture
cargo test -p mercs-app --release --locked --test integration scenery_search -- --ignored --nocapture
cargo test -p mercs-app --release --locked --test integration mission_fight -- --ignored --nocapture
cargo test -p mercs-app --release --locked --test integration soak:: -- --ignored --nocapture
```

The real remade-sheet oracle is in the client, where the package loader already
lives; no dependency was added to the app for testing. Set the package directory
explicitly before running it:

```powershell
$env:MERCS_WORLD_ASSETS_DIR = '<imports-share>/remake/world/w3s/detail-2026-10-03a/packages'
cargo test -p mercs-client --release --locked scenery_search_matches_exhaustive_over_real_remade_sheets -- --ignored --nocapture
```

It requires all nine sig2scn1 sheets to place, installs their actual 4,096-triangle
chunks, asserts positive hits and fewer candidates, and compares every ordered
hit's distance/normal bits for front/back rays through sampled chunk triangles.
It is CPU-only. The coordinator owns compiling/running it with the client replay,
probe and render checks to avoid a duplicate client build in the worker lane.
G5 should repeat it after W5b/G4b, keep ground detail both off and on, and retain
the existing steep collision geometry approved by the owner.

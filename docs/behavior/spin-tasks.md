# The spin tasks: the wind turbines' blades

Status: **read in both Titanium simulation builds and built** (W8, wave 5
stage 3, 2026-10-15): the handler's create, update and destroy arms, what
stops a blade, and the census. The owner's flight note on stage 2b's Q12:
"I noticed the large turbines which are supposed to be spinning before they
are destroyed are currently not animated." Unflown.

Addresses are the 16-bit `mercsw.dll`'s (SHA-256 `0E3D7CCC...2376`) unless
marked; the 8-bit `MERCSW.DLL` (unpacked, `ref_env/analysis/mercsw8/`) was
read beside it and agrees in every rule below, in fixed point. The parser
is `mercs_formats::spin_task`, the turn `mercs_sim::spin_motion`, the
resource walk `mercs_app::spin_tasks`, the client's drawing `turbines`.

## What turns them

A `TSK\0` chunk of **type 0**: the dispatch table `0x100A1130`'s entry 0,
`0x1000E170` (8-bit table `0x100831A0`, entry `0x100099E0`). The world
loader's `TSK\0` arm attaches it to the object its text names and the task
walk runs it once a frame for as long as that object is not hidden, as it
runs every task ([the sound tasks](sound-tasks.md), *What starts one*; the
walk `0x1005F169` skips an object whose flag word carries `0x800`). The
task type was the one of the six with no reader in this project
([BWD audio selection records](../formats/bwd-audio-records.md), *`TSK\0`
kind 4*, counts 6 of kind 0).

- **Create** (selector 0). A `0x1C`-byte record. The text is split at `;`
  (`strchr`); after it `sscanf("%f,%f,%f,%f")` (`0x1008B83C`; 8-bit
  `0x1006AA98`) reads three rates and a period:
  - `+0x08`, `+0x0C`, `+0x10`: degrees about the node's own `x`, `y` and
    `z` a period (the 8-bit build stores each as 16.16 fixed point,
    rounded: `fmul 65536.0`, `fsub -0.5`, `ftol`);
  - `+0x14`: the period in **ticks**, the fourth number times 181
    (`fmul [0x10087114]`); where that is under `1e-7` across
    (`fabs`, `fcomp [0x10087118]`) it is set to 181.0, a second (8-bit:
    truncated to an integer, and 181 where that is zero, `0x10009B84`);
  - `+0x18`: the clock at create, the mission tick;
  - `+0x00`: `atoi` of the text before `;`, rebased by the namespace
    (`0x1007076A`) and found as an object (`0x1005E7FB`, `0x1005E8D2`); none,
    and the create answers 0 and the task is not kept.
- **Update** (selector 1). No record, no object or no node: the update
  answers 0. Otherwise the node is fetched again (`0x1000466D`) and

  ```text
  t = (clock - [+0x18]) / [+0x14]                  ; periods since the last pass
  0x1005AB08(node, [+0x08]*t, [+0x0C]*t, [+0x10]*t, 0)
  [+0x18] = clock
  0x1005AF3D(node)                                 ; refresh the subtree
  ```

  The 8-bit build: `((clock - last) << 16) / ticks`, then each rate times
  it, `shrd 16` (`0x10009A3F`-`0x10009A8A`), the same call (`0x100438E0`)
  and refresh (`0x10043BD0`).
- **Any other selector**, the destroy (2) and the re-arm (-1) included:
  nothing (`0x1000E192` jumps to the common tail, which answers 1; 8-bit
  `0x100099F7`).

`0x1005AB08` builds the rotation through `0x10031EC9`, whose unit is
degrees (the animation, *The rotation unit is degrees*),
and multiplies it onto the node's **local** matrix (`0x1005A926` through
`0x100319C8`), so a node turns about its own axes through its own origin,
whatever its placement turned it to; every so many concatenations the
matrix is re-orthonormalised (`0x1003247E`, the counter `+0x78` reloaded
from a rolling `0x40..0xBF`). The turn a pass is the rate times the ticks
since the last pass, so the angle at any tick is the rate times the ticks
since load over the ticks a period, at any frame rate, less the steps'
rounding.

## The census, over the archive and the 108 mission scenes

`spin_task_census` (mercs-app, archive-backed). **Six type 0 tasks in the
archive, all in `IVA1ARE1`, reached by `iva1scn1` alone.** No other
resource turns anything this way (the 346 type 1 tasks are image
animations, `"88,92,93,94,95"`-shaped frame lists, not turns).

`IVA1ARE1` stands three turbines. Each is an `S_BWNDML` placement whose
`GT\0\0` record is "Wind Power" (keys 4, 13 and 22, their wreck stubs 3, 12
and 21), with two "Blade" placements hung from it, each with a `GT\0\0`
record, hit points and a wreck stub of its own (blades 6 and 8 on turbine
4, stubs 5 and 7; 15 and 17 on 13; 24 and 26 on 22). Each wreck stub
carries a part whose record is flagged `0x8000`, so a wreck is thrown as
debris (effect records, *The removal*). The tasks turn
the six blades about their own `z`:

| Task text | Blade, on turbine | Rate |
| --- | --- | --- |
| `8;0,0,90,1.0` | 8, on 4 | 90 degrees a second |
| `6;0,0,120,1.0` | 6, on 4 | 120 |
| `15;0,0,90,1.0` | 15, on 13 | 90 |
| `17;0,0,120,1.0` | 17, on 13 | 120 |
| `24;0,0,90,1.0` | 24, on 22 | 90 |
| `26;0,0,1201.0` | 26, on 22 | **1,201**, probable |

**The sixth task lacks its last comma.** The scan reads `1201.0` as the
third number and stops, so the fourth is never written and the handler
multiplies whatever its stack slot held (`[ebp-0x1c]`; 8-bit `[ebp-0x0c]`).
That slot is probably either the previous call's period (the loader calls
the handler for each chunk in turn from one frame, and the task before it
authors `1.0`) or a stray word; a stray pointer or small integer read as a
float is far under `1e-7` and takes the handler's own fallback, a second.
Either way the period is a second and the blade turns 1,201 degrees a
second, ten times its siblings: so this client reads it. Only a stray word
that happened to be a normal-sized float would differ, and that is not
read. The authors plainly meant `120,1.0`. **The owner's Q7 of stage 3**
("lets correct it"): this client turns blade 26 at 120 degrees a second in
both presets, a data correction (W9, `mercs_app::spin_tasks::corrections`,
matched on the resource and the task exactly as read, so the census asserts
it meets this task and no other). `MERCS_SPIN_TASKS=authored` turns it as
authored, at 1,201, the control.

The turbines' own sound tasks, `windmill` on keys 4, 13 and 22, are in
[the sound tasks](sound-tasks.md).

## What stops a blade

**Its object's removal.** When a static is destroyed, `0x1005F301` (8-bit
`0x10046630`) marks its node removed and hidden (`0x200 | 0x800`), sets bit
`4` on its contact, and **ends every task on the dying object's list**
(`0x1005F1F2` → `0x100681A0`, each task sent the destroy selector and
unlinked; 8-bit `0x10046550` → `0x1004D070`) before it reveals the wreck,
carrying the standing node's world matrix onto it. A spin task's destroy
arm does nothing, so the blade's matrix keeps the angle it had: the
revealed wreck appears at that angle. A blade is removed when it is shot
down itself, or with its turbine: `0x1005F52B` removes a registered child
whose parent is removed (the turbine's two blades hang from it). A
turbine's `windmill` sound task is on the turbine's own list, so the
turbine's removal ends it too (its destroy arm lets the voice go).

An object hidden but not removed (a child that is not a registered static)
is skipped by the walk, its task frozen; no spin task is on such a node.

## What this client does

- **The blades turn, in both presets**, being the original's own
  behaviour (`turbines`): each standing blade's faces are drawn through
  its turn's carry (its baked frame, the turn about its own axes, the
  frame's inverse), in the GPU world and the CPU stage, culled on its
  carried sphere, as a path task's object is; the target view and the
  target box take the same carry. The turn is a function of the mission's
  tick, so a replay and every eye see the same angle. `MERCS_TURBINES=off`
  stands them still, the control. The mission logs `turbines: <scene>: ...`,
  with blade 26's row marked corrected.
- **A destroyed blade stops**: its standing faces are no longer drawn and
  its wreck is (as before), so no stopped blade is ever seen turning.
- **Drawn only: two things do not follow the turn**, because both reach the
  simulation, and are put to the owner:
  1. the blade's collider stays where the world baked it (the original
     would turn it with the node);
  2. a destroyed blade's wreck is thrown from the baked angle, where the
     original reveals it at the angle the blade had turned to.
  Neither shows in a self-test; a shot at a turning blade meets its baked
  box.

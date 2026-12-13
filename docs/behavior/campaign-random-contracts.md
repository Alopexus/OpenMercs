# Random contracts

Implemented, 2026-09-22. Evidence: static analysis of MW2SHELL.DLL
SHA-256 3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3.
Addresses below apply only to that image. Original listings and strings remain
local under the research protocol.

The generator at 0x1004F490 builds BWD resources before launch. The simulation
loads those resources through its normal scene loader; no new combat rules are
required. The earlier assumption that the simulation needs an independent
procedural generator is withdrawn.

## Selection and random stream

0x1006ADAB supplies the definition digit, success/failure awards, current
campaign year and seed. Its initial stream is MSVCRT rand, seeded by the clock
modulo 256,000,000; subsequent offers draw a seed and reseed. 0x100507B4 returns
trunc(lower + rand / 32767.0 * (upper + 1 - lower)). This has an endpoint defect:
32767 can return upper + 1. A safe implementation must bound that result and
record the departure rather than indexing past the original tables.

Year -1 draws 3044 through 3054. Other years below 3044 are rejected. Mission
type 0 draws 1..3; the three types are search/destroy, defend, and reconnaissance.
Difficulty 0 becomes 2. The campaign caller uses these defaults.

The generator initializes 30 scenario choices (ten families, three sizes) from
one compiled template at 0x100B5410. It rejection-samples them until size < 3
and the family type matches: (family + 2) % 3 for families 0..6, otherwise
(family + 1) % 3. Thus campaign contracts have one or two enemy groups.

It selects size distinct objective areas from indices 0..25, then 24-size
distinct scenery areas from indices 26..48. It swaps each objective position
with a random selected position. All 49 area extents are 71,000 square. Areas
pack from (-125000, -125000), with 25,000 spacing, wrapping at 125000 and
skipping any rectangle strictly enclosing the origin. Only areas fitting before
the north bound are emitted. If packing omits a selected objective, the original
reshuffles and tries again. Its loops have no explicit bound.

## Planet, factions, and enemies

0x10050F32 selects one of 55 environment prefixes, an owner faction 0..2, and
one of 15 displayed planet names independently when no planet is specified.
It selects a different faction 0..2 as the other side. Defend makes the owner
the employer; the other types make the owner the enemy. After 3049, the enemy
is replaced by a random Clan faction 3..6. The environment include is the
selected prefix plus plt1. Compiled display strings are runtime source data.
When a planet name is specified (not on the campaign path), its entry's
second word supplies the owner faction (low half) and the environment index
(high half) instead of the draws. The 55 prefixes name 55 distinct planet
resources, each in the archive. Apart from the template's explosion library,
the planet's map is the only resource of a contract's world that binds
images, so the planet decides the floor and every area's sheet images (see
the ground classes).

0x100509FF generates 1..3 enemies per group (1..2 for defend), by drawing
0..29 or 0..19 and dividing by ten. Difficulty 2 starts at skill row 5,
incrementing for each group, with the table index bounded to 1..8. Its seven
attributes are at 0x100B5B88, stride 14; the spawn writer clamps the two
skill fields to 1..5, replacing out-of-range values with 5.

0x10050E40 chooses chassis pools by year: 3044/45 pool 0, 3046/47 pool 1,
3048/49 pool 2, 3050+ pool 3. Before 3050 it draws 0..1000; a result >=750
chooses any pool from zero to the current pool. Pool sizes are 11, 10, 8, 18;
selection draws 0..(size*10-1) then divides by ten. Each chassis uses its
three-character configuration prefix plus 00std. Each group draws distinct
pilot-name indices by drawing 0..129 and dividing by ten.

## Resources and settlement

The generator copies the chosen misNscnK template to ranDscn1, generates
ranDwld1 with planet, enemy-group and positioned area includes, copies each
objective area to misNareK, and emits randnavK. Group specifications use the
existing GPS structure, first member lead flag, enemy control type, seven
attributes, chassis/configuration references, and faction/pilot display names.
The templates retain their authored objectives and start points. Contract award,
expense, successor, salvage and casualty rules remain those of the RAN definition.
The generator's texts print the success award (the definition's
`contract_award_a`) as the offer's *Maximum Pay … plus bounty and bonus*, with
*Minimum Pay: Bounty*, and as the briefing's *Mission Pay*; the settlement pays
it as the contract compensation. See
[the mission result](campaign-mission-result.md), *Contract compensation*.

The generator also writes the contract's two debrief texts, `ranNdbfs`
and `ranNdbff`, from two strings compiled into the shell (`0x100B7100`
with the success award grouped by commas, `0x100B7084`), which the
debrief opens by name instead of the archive's (`0x100076EB`). This
project reads the two strings with the rest of the catalog and builds the
text at the debrief (`mercs_campaign::debrief::random_text`); see
[the mission result](campaign-mission-result.md), *The debrief's text*.

The implementation must keep each offer distinct, persist its exact generated
resources and presentation, install them only for that mission, and carry them
across departure, pre-flight save and reload. Missing source resources must
refuse generation with a useful reason. No original assets enter the repository.

## Runtime and persistence

The client reads the supported MW2SHELL.DLL beside the selected MW2.PRJ as data,
never executes it, and checks its complete-file fingerprint before resolving
catalog addresses. Only runtime strings and the chassis pools are read from
that file. Original DLLs, BWDs and string dumps stay outside the repository.
The mission templates and area resources are present in the archive; sampled
RMG loose-file copies were checked byte-for-byte against those equivalents.

Each generated offer carries the exact scene/world/area/navigation/enemy BWDs,
seed, year, employer and concise briefing. CONT v2 stores those values and the
active contract snapshot. CONT v1 and container versions 1..3 remain readable;
old disabled random offers generate when opened with the required source.
Migration derives its seed from the saved state, so even reloading the unmigrated
slot before saving reproduces the same offers.
A failed generation records a reason, retried on the next save load. A successful
offer never rerolls on selection, screen navigation, departure, reload or launch.
The full snapshot crosses Launch and overlays the mission's resource map only.

The world writer wraps each cell's includes in a translated `BLK`. The loader
must carry that already-open block through `INCL`, independently of the pending
`BLKX` accumulator (which the outer block has consumed). Included area/terrain
blocks compose with it, and NAVP positions take the active matrix at their chunk.
Both spawn-marker gathering and runtime navigation contacts use those positions.
This was missing in the first delivery: the owner's seed 32202 stacked terrain
and buildings near the origin and left Nav Alpha there too. The correction is
in the loader, so saved snapshots remain valid without changing their seed or
resource bytes. See [world construction](../formats/bwd-world-construction.md).

Selection errors, invalid source data, dependency cycles and exhausted retry
limits refuse generation. The save reader bounds resource count and size, rejects
invalid BWDs/names, duplicate resources and inconsistent scene/readiness fields.
New CONT v2 files are rejected by older executables; ordinary CONT v1 files keep
their reference encoding.

The initial implementation covers campaign defaults (random mission type,
medium difficulty, unspecified planet), including free play. Since ADR 0274
the generator also takes the other three inputs (`generate_with`, `Inputs`):
a chosen mission type takes no draw; the difficulty sets the first group's
skill row (1 to row 6, 2 to row 5, 3 to row 1) with no draw; a named planet
takes its environment and owner from the word beside its name
(`0x100B5AA4`) and skips those three draws. The career's call passes every
one at its zero and builds what it built. Instant Action's entry point
(`mercs_campaign::instant_action::build`) writes the picked enemy lance over
every generated group as the shell does; it has no setup page yet. The original seed-allocation order, unsafe endpoint,
unbounded retries and scratch-file/logo export are declared differences in the
[divergences register](../divergences-from-the-original.md).

Contact-flag finding: the generator's GPS writer at 0x10060EB5 explicitly
writes 0x1000 at +0x22. Its output routine at 0x10008250 writes that command
buffer without rewriting the flag. This supplies an original shell-side producer
for the sensor's unclamped local-contact path, absent from the archived GPS
corpus. The simulation's existing handling is retained. Shipped loose en01star
files are prebuilt examples and are not evidence of this writer's output.

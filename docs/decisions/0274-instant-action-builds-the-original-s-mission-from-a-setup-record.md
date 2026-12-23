# ADR 0274: Instant Action builds the original's mission from a setup record

Status: built, unflown (2026-12-10, lane wr12-ia1); amended 2026-12-11 by lane wr12-iapage: the setup page, by a
lever (section "The setup page"); **amended 2026-12-11 by lane wr13-ia2 on the owner's answers to checklist 10
(section "His answers, and what was built"): the page is what INSTANT ACTION opens by default in both presets, the
page's difficulty sets the enemy's pilots, and a generated world draws the remade sheets by default in Enhanced.**
Amended 2026-12-21: the variant lists offer what the original's offered, `00std` to `49std` (and an add-on's
variants), and end each chassis with the player's saved designs (the last section).
No rule, no ruleset version: a career's random contract builds what it built, to the byte.

## Why

The owner, 2026-12-07: "properly flesh out the 'Instant Action' system with random world gen (perhaps with a seed
generator) and the other features that the original game's Instant Action mode featured as well". On the read's
three options, 2026-12-10: "I think Option B for now, with a potential option C (map select) to come as a later
addition in a future release version." Option B is option A (the original's Instant Action on the world the
generator builds) plus the generator's own pieces remade. This is A's engine half; the page is the next lane's and
the remade pieces are an asset project.

## What the original does

From `MW2SHELL.DLL` (16-bit Titanium), through the decompiled functions of lane wr11-ia-read's read
(`<imports-share>\remake\world\world-remake-11\ia-read\ia-read.md`). **Seen** in the code unless
marked *inferred*.

- **The generator's inputs** (`0x1004F490`, the `mw2rmg.cfg` record): year `-1` (drawn 3044..=3054), both pays 0,
  the mission type (`+0x1E`), the difficulty (`+0xE1`) and the planet's name (`+0x0E`). A type of 0 is drawn 1..=3
  with one draw; a chosen type takes no draw. A difficulty of 0 becomes 2, with no draw. A type outside 0..=3, a
  difficulty above 3 or a name not among the 15 planets is refused.
- **The difficulty** sets the generator's first enemy group's skill row: 1 to row 6, 2 to row 5, 3 to row 1; each
  later group one row on, bounded to 1..=8 (`0x100509FF`).
- **A named planet** (`0x10050F32`) takes its environment and owner faction from the word beside its name
  (`0x100B5AA4`, stride 8: owner in the low half, environment index in the high half), and the three draws of
  environment, owner and displayed name are not taken. The other faction is still drawn.
- **The two lances** (`0x10053192`, `0x10052829`, `0x10052540`): after the generator, the shell rewrites `userstar`
  with the player's lance (group 0, attribute row 0, the point in slot 7, labels `MechWarrior`, `Friend 1`,
  `Friend 2`) and **every** `en01star` to `en05star` with the same enemy lance (group 1 to 5, the lead flag on
  point 0, labels `Enemy 1` to `Enemy 3`, contact flag `0x400` at `+0x22`). So each group the template places is a
  copy of the picked lance (*inferred* for flight: not flown). A **random** enemy point `k` takes the chassis of
  the generator's first group's member `k` (record `+0x28 + 16k`), and is empty when that group is smaller. Its
  variant is the chassis's standard one (*inferred*: the shell passes no variant; the generator wrote `xxx00std`).
  The generator's pools hold the aerospace fighters (`aro00std`), so a random point can be one; the shell's writer
  finds its stem by the first row of the 71-row table with that key, row 62, the Stuka's, whichever fighter the
  generator drew (*inferred* from the scan in `0x10052540`; not flown).
- **The picked enemies' skill comes from the game's difficulty** (`mw2dif.cfg` byte `+5`): EASY row 7, MEDIUM row
  6, HARD row 5 (`0x10052829`, base `0x100B78C0` = 8). The generator's own rows, which the Mission Parameters
  difficulty sets, belong to Mechs the overwrite discards. **So in the original the Mission Parameters difficulty
  changes nothing that flies** (*inferred* from the code; not flown).
- **No pay, no save, no debrief screen**: the career save is skipped in mode 2 and the shell returns straight to
  the Instant Action screen (`0x10043178`).
- **The seed** is the clock (`srand(time(NULL))`, `0x100538FB`); the record's seed field is never used and the
  player never sees one.

## The decision (built)

- `mercs_campaign::random_contract::generate_with(name, &Inputs, seed, source)`: the generator with the three
  inputs, as above. `generate(name, year, seed, source)`, the career's call, is `generate_with` with
  `Inputs::career(year)` (every new field at its zero), which takes exactly the draws it took before. The catalog
  reads each planet's word (`Catalog::planet_homes`).
- `mercs_campaign::instant_action::build(&Setup, game_difficulty, source, ruleset) -> Mission`: the entry point.
  It generates under `RAN0CAM1` (scene `ran0scn1`), writes the enemy lance over every `en0Nstar` the world
  includes as the shell does, and returns a `career::Launch` with the player's lance (his Mech and up to two lance
  mates, any of the shell's 62 chassis rows, any configuration the source holds). The session starts it as it
  starts a career launch (`assembly::start(.., Some(&mission.launch), ..)`). Nothing settles or saves: the client's
  Instant Action arm flies it and returns to the shell loop, as it does today with `bet1scn1`.
- A roster pilot's attributes over a matching Mech (`0x10052540`'s `param_7`) is **not established**, and is not
  built: every Mech of the player's lance flies the shell's row 0.

Both presets build the same mission: this is a recovery, and goes to Classic too.

## The departure: the mixed seed (Instant Action's alone; for the owner's word)

The original has no seed a player sees. Ours shows one so a mission can be flown again or passed on. Typed seeds are
small numbers, and the stream's first draw (the year) grows with the seed: every seed below 911 would fly 3044, so
early chassis pools and no Clans. **The typed seed is mixed before use**: `instant_action::mix_seed`, the finaliser
of MurmurHash3 (`fmix32`) over the seed plus `0x9E3779B9`, in wrapping 32-bit arithmetic. It is fixed (a test pins
five values): the same typed seed is the same mission on every machine. A career's seeds are not mixed.

## Difficulty: a proposal (built on his word, 2026-12-11: see the last section)

Built as the original: the Mission Parameters difficulty is passed to the generator and sets only the rows of Mechs
the shell then replaces; the enemy lance takes the game's difficulty. If he wants the setting to bite, the smallest
change that keeps the original's tables is: **the enemy lance takes the generator's row for its difficulty instead
of the game's** (easy row 6, medium row 5, hard row 1, each later group one row on), which is what the generator
would have given its own Mechs. That is a departure (a rule of its own, Enhanced's unless he says Classic too), and
it changes what flies. Which row is the stronger is itself not established (the rows' seven fields were not
decoded), so "hard = row 1" wants a look at the rows first.

## Open questions for him (answered 2026-12-11; see the last section)

1. **Difficulty**: keep the original's (it changes nothing that flies), or the proposal above?
2. **The mixed seed**: accept the departure (a typed seed, mixed, the same mission everywhere)?
3. **Classic too?** The recovery goes to both presets; the mixed seed is needed by both pages if both show a seed.
4. **The remade sheets in a generated world**: whether they draw by default (today `REMADE_SCENES` leaves
   `ran*scn1` out; `MERCS_WORLD_ASSETS=remade` draws them).
5. **A random enemy point may be an aerospace fighter** (the generator's pools hold them), as in the original
   (inferred): keep it, or redraw a Mech?
6. **The page** (a first cut, by the lever): its layout, the default Mech (the Timber Wolf), the seed kept until
   ROLL rather than rolled on each return, START as LAUNCH, and whether it becomes the default.

## The setup page (built, lane wr12-iapage; a first cut for him to fly and mark up)

**The lever** (as first built; since 2026-12-11 the page is the default and `MERCS_INSTANT_ACTION=bet1scn1` the old
button, see the last section). `MERCS_INSTANT_ACTION=setup`: the title's INSTANT ACTION opens the page in the title's wide pane
(`mercs-client/src/ia_page.rs`, beside the MULTIPLAYER page). Unset, or any other value, the button is what it was
(`Shell::instant_action`, `Effect::InstantAction`, `bet1scn1`), and the page is never opened. There is no design
board: the page copies the menu pages' controls (glass rows, amber segments, the page buttons) and the Hangar's
turning preview (`bay_detail::preview`).

**The record and its presses are the shell's** (`mercs_shell::instant_action::SetupPage`, held in
`Shell::instant_action` for the shell's life): the page draws them and nothing else.

- **Your lance**: three points. Point one (YOU) is always a Mech; points two and three (FRIEND 1, FRIEND 2) are
  NONE or a Mech. Each row cycles its chassis between two arrows (the original's prev and next) and, beside them,
  its configuration. A NONE between two Mechs is left out, so the later Mech flies as `Friend 1`.
- **The chassis offered** are the 62 rows the original's screen cycles (Battle Suit to Kodiak) that the archive
  holds a configuration for, each with every configuration of its key in the archive's `MEK` group, the standard
  `xxx00std` first. Lab designs are not offered: outside a career there are none, and the original's Instant
  Action MechLab is not built (below). (Since 2026-12-21 the lists offer `00std` to `49std` alone and end with the player's
  saved designs: the last section.)
- **The default Mech is the Timber Wolf, `tbr00std`**, not the original's default, chassis row 0, the Battle Suit,
  which no player would pick to fly a lance: the Mech of the game's box and of the series, and a heavy that can
  carry a random lance alone. It is the Mech the title's INSTANT ACTION flies today on `bet1scn1` too (lane
  wr11-ia-read's `ia_first_scene`), so the lever changes the mission and not the Mech under him.
- **The enemy lance**: three points, each RANDOM (the default) or a Mech. The original also lets the enemy's
  points two and three be none; the page does not offer it (the brief's "RANDOM or a Mech"), and a record with a
  smaller enemy lance can be built by the entry point.
- **Mission**: RANDOM (the default, drawn), SEARCH AND DESTROY, DEFEND, RECON.
- **Difficulty**: EASY, MEDIUM, HARD, MEDIUM the default (the record's 0 is built as 2). Under it, in small type:
  "As the original: no effect on the mission. The enemy's skill follows the game's difficulty (Options)." That is
  the first question below, put where he will see it.
- **Planet**: RANDOM (the default) or one of the fifteen, by the catalog's names (the original's `MW2SHELL.DLL`
  beside the archive; without it the page says the planet is drawn, and LAUNCH is refused with the generator's
  reason, on the page).
- **Seed**: the typed number shown (never the mixed one); a field to type one (a whole number 0 to 4294967295;
  anything else is refused on the page and the seed stays); ROLL draws a new one from the clock, in six digits;
  COPY puts it on the clipboard. **The seed is kept after a mission until ROLL** (the original rolls a new
  mission on every return): the page says so under the field. Since 2026-12-24 opening the page from the main
  menu draws a new seed too; the other choices stay.
- **LAUNCH** builds the record (`instant_action::build`) under the game's difficulty (Options: EASY 0, MEDIUM 1,
  HARD 2) and the shell's ruleset, and hands its launch to the client as `Effect::InstantActionMission`, which the
  Instant Action arm flies with `Some(&launch)` (`build_mission`, and the preset restart's relaunch). A refusal is
  the page's footer text, in amber, until the next change; nothing launches. The footer otherwise says what the
  last LAUNCH built (its seed, year and briefing line). **START on the pad is LAUNCH** while the page shows (the
  walk's last stop is a long way down). **BACK** (the page's, Escape, the pad's B) returns to the title with the
  record kept; another of the column's buttons hides the page the same way.
- **The mission's end** returns to the shell loop as before, and the title shows the page again, the record as it
  was. The client logs one line at the launch: `instant-action: scene ... seed ... year ... player ... (seated
  chassis ...) lance [...] actors [...] enemy en0Nstar=...`.

**Not built.** The touch page: with `MERCS_TOUCH_SHELL` set the page opens in the touch title's pane with the
desktop's rows and arrows (not looked at). A touch page needs a board: the six points as kit rows 48 high, each opening a chassis list (a sheet
over the page, 62 rows with the tonnage, a finger's scroll) rather than 62 arrow presses; the variants as a
second list; the parameters as the kit's choice cells; the preview as the touch Hangar's drag lane
(`bay_detail::turn_lane`); the seed field on the touch keyboard; LAUNCH as the kit's primary in the footer. **The
Instant Action MechLab** (the original's lab in mode 2: no funds, no prices, "In Stock" hidden, the chassis count
fixed at 62, designs saved as `mek\xxxNNusr.mek`): it needs a scratch career holding the one Mech (as the co-op
player's lab does, `coop::CoopLab`), the lab's money and stock gates turned off for it, and a store for the designs
outside any save that the roster reads beside the archive's `MEK` group.

## The remade sheets in a generated world

Not a new lever: `MERCS_WORLD_ASSETS=remade` already draws the remade world on any scene, `ran0scn1` included
(`world_assets::chosen` reads it before the flight's default; seen in the code, not flown). Unset, a generated world
draws the archive's, as today. Matched as the client matches a package (the `POLY`'s name **and** its geometry key
in the scene basis; another scene's own package left out), the 36 package roots the launcher names for the flown
build `wr11-1-2bfa78f4` give **17 of the 28** terrain-sheet keys the generator's areas place: `black1` to `black7`,
`dunes` and `mesa1` whole; none of `airport`, `aaterra`, `abterra`, `mesa2` to `mesa9`. That is the read's 17 (it
matched by name alone); no correction. No structure, face-set or prop key has a package. Whether a remade sheet sits
right in a generated cell under another planet's images is not seen (no frame was made).

## Measured (lane notes `wr12-ia1.md`; logs in the lane's scratch)

- **A career builds what it built.** The instrument's `ia_career_hashes`: the read's 3,000 spread seeds through the
  career's call, with the board's year and with `-1`, folded into one digest each: `f033a4605eac8d22` and
  `f8a7b5f2d075f255` at `fe56f47c6` before the change, the same after, 0 refusals.
- **Every record assembles.** `ia_setup_census`: 4 mission types x 4 difficulties x 16 planets (drawn and the 15)
  x 100 typed seeds = 25,600 records; all built, all assembled, each the same twice; 400 through the session's whole
  start with the launch, every one seating the player's Mech and his lance. Each named planet drew only its own
  environment. Typed seeds 1 to 100, mixed, drew every year 3044 to 3054 (5 to 12 each).
- The behaviour test (`mercs-session/tests/instant_action.rs`): the entry point, its refusals and the session start.

### The page (lane notes `wr12-iapage.md`; logs in the lane's scratch)

- **The shell test** (`mercs-shell/tests/shell_walk.rs`,
  `the_instant_action_setup_page_builds_launches_and_goes_back`): the record a set of presses builds, LAUNCH
  handing exactly `instant_action::build`'s launch for that record, a refusal kept on the page with nothing
  launched, BACK to the title with the record kept, ROLL alone changing the seed.
- **Launched from the page, headless**: the client at the title, `MERCS_INSTANT_ACTION=setup`, the pad script
  pressing INSTANT ACTION (four Downs and Accept) and then START, both controller levers off. Defaults: `scene
  ran0scn1 seed 717212 (mixed 3895412298) year 3047 player tbr00std (seated chassis timbrwlf)`, seven actors, the
  random enemy lance `tre00std+cat00std+crb00std` in both enemy stars, flown at 56 frames a second until stopped.
  With a walk on the page first (Down, Accept, four Rights, Accept): `seed 455768 year 3052 player smn00std (seated
  summoner)`, `en01star=en02star=kdk00std`, three actors: the walk had changed YOU by one chassis and ENEMY 1 from
  RANDOM to the Kodiak, and the generator's first group, one Mech, left the two random points empty. Which control
  each step rested on is inferred from that result. With the lever unset the same script flies `bet1scn1`.
- **The shell's pictures** (`--selftest-shell`, 1920 x 1080), against the flown build `wr11-1-2bfa78f4`: 46 equal,
  the known 10 different (the Hangar's four, the repair's three, the store's two, the crest browser), and the new
  `shell-title-instant-action.png`. Taken in the middle of the run the page's picture moved 39 later pictures by
  one level (and a text cursor): it shares the toolkit's state with them, so it is the run's last picture.

## His answers, and what was built (lane wr13-ia2, 2026-12-11)

His answers to checklist 10 (flown with `wr12-1-f1420375` and `MERCS_INSTANT_ACTION='setup'`, the runs
`<flight-runs>\fleet-title-e-bet1scn1-20261211-2*`), quoted:

- Line 12.1: "Mode appears to be working well." With `MERCS_WORLD_ASSETS='remade'`: "This is working well too. It
  looks like we have quite a lot of assets still needing the remake treatment. Anything that can show up in an
  Instant Action scenario should get a remake pass but I like what I'm seeing so far."
- Question 1, the difficulty: "Enhanced and Classic, lets get it working properly."
- Question 2, the mixed seed: "Accept."
- Question 3, Classic too: "Classic too."
- Question 4, the remade sheets in a generated world: "On by default in Enhanced. Left out in Classic."
- Question 5, an aerospace fighter as a random enemy: "Keep it."
- Question 6, the page: "It's quite good currently. The canopy glass on the mech previews is a bit scuffed though
  and may need to be fixed. Can we display the remade mechs in that preview window if they are available also (when
  enhanced mode is selected, specifically)?" (The glass and the remade Mechs in the preview are the next lane's.)
- In a dialog at 23:15 on 2026-12-11, to "Should the title's INSTANT ACTION button open the setup page by default
  now, in Enhanced and Classic, instead of flying bet1scn1?": "Yes, the default (Recommended)".

### The difficulty works (both presets)

**What a row is** (seen in the code). The five numbers of a skill row (`personnel::DIFFICULTY_SEED`, the same table
as the generator's `SKILLS`) are the first five of the eight halfwords a `GPS` record hands the AI, read by
`mercs_sim::ai::AiConfiguration::from_serialized_state` (`mercs-assets` `mission_runtime.rs`, the spawn path):
slot 0 the firing draw's modulus less one (a decision fires on one draw in `slot 0 + 1`, `mission_runtime.rs`
`fire_decision`), slots 1 to 3 the three ranges in metres (times 100 in the world's units), slot 4 the skill byte,
one the best (`manoeuvre::SkillFlags`: precise below 4, the torso's pan below 6, the elite's below 2; and
`convergence::retained_per_tick`, the share of aim error a tick keeps). **Row 1 is the strongest on every field**
and the rows weaken downward: row 1 `[1, 850, 1, 850, 1]`, row 5 `[4, 450, 1, 450, 3]`, row 6 `[5, 350, 1, 350, 4]`,
row 7 `[6, 300, 1, 300, 6]`. So the generator's own order, EASY row 6, MEDIUM row 5, HARD row 1, is EASY the weakest
and HARD the strongest, as wanted; no reordering was needed.

**What the game's difficulty (Options) does to the enemy today** (seen, `mercs_sim::difficulty`): every actor's
front and rear armour at spawn, an opposing one x1, x3 or x4 for EASY, MEDIUM, HARD; EASY also clears every AI
actor's pilot record (slot 6); the player's own armour x4 and his heat dissipation x1.4, x1.0, x0.9. In Instant
Action it also set the picked enemy's row (7, 6, 5), which is what the page's difficulty now does instead. The
armour and the rest are unchanged: they are the simulation's, a career's too.

**Built.** `instant_action::build` takes an `EnemySkill`: **`Page`, the default**, gives the enemy lance's copy in
group `n` the generator's row for the page's difficulty, `first_skill_row(difficulty) + n - 1`, bounded to 8
(EASY 6 then 7, MEDIUM 5 then 6, HARD 1 then 2); `Game(level)` is the original's and the flown build's, every group
on row 7, 6 or 5 for the game's level. The lever **`MERCS_INSTANT_ACTION_DIFFICULTY=original`** puts the original's
back (and the page's old note). The rows go through the shell's writer (`0x10052540`, the five slots as
tabulated), not the generator's (which bounds slots 0 and 4 to 1..=5): the two differ only on row 7, EASY's
second group, whose slots 0 and 4 are 6 here and would be 5 in the generator's own Mechs. Only the enemy stars
change with the difficulty: the same seed and choices at the same difficulty are the same mission (the
behaviour test, `mercs-session/tests/instant_action.rs`), and a career's contracts are untouched (their call never
reaches this; the generator's draws are the same, `first_skill_row` moved out of it as it was). The page's line
under the difficulty: "The enemy pilots' skill: how often they fire, how far they engage, how well they aim. Their
armour follows the game's difficulty (Options)." A departure from the original (whose difficulty changes nothing
that flies), in both presets on his word, and Instant Action's own behaviour: no rule, no ruleset byte.

**The same seed at each difficulty** (seed 717212, the page's defaults: the Timber Wolf against three random points;
the instrument `ia_difficulty_table`, lane notes `wr13-ia2.md`): the mission drew year 3047, Search and destroy on
Glen Garry, the enemy lance `tre00std`, `cat00std`, `crb00std` in two groups, every other resource the same at all
four. What differs is the enemy's pilots, by group:

| | rows (group 1, 2) | fires on one draw in | far range | skill byte | precise, torso, elite | aim error kept a tick |
|---|---|---|---|---|---|---|
| EASY (as built by wr13-ia2; since wr13-ia3, 7 and 8, below) | 6, 7 | 6, 7 | 350 m, 300 m | 4, 6 | no/yes/no, no/no/no | 0.9837, 0.9945 |
| MEDIUM | 5, 6 | 5, 6 | 450 m, 350 m | 3, 4 | yes/yes/no, no/yes/no | 0.9784, 0.9837 |
| HARD | 1, 2 | 2, 3 | 850 m, 700 m | 1, 2 | yes/yes/yes, yes/yes/no | 0.9676, 0.9730 |
| the original's (game MEDIUM), any page difficulty | 6, 6 | 6, 6 | 350 m | 4 | no/yes/no | 0.9837 |

**In a fight** (the instrument `ia_difficulty_fight`, headless, the session's start as the client's; Enhanced;
seeds 1 to 12; every enemy Mech put at one range from the player, facing him, the player standing still for 90
seconds; 1 to 6 enemy Mechs a seed, the same at each difficulty). Damage to the player a second, mean of 12, and
how many of the 12 he died in:

| enemies placed at | EASY | MEDIUM | HARD | the original's (game MEDIUM) |
|---|---|---|---|---|
| 300 m | 6.6, 5 deaths | 6.9, 5 deaths | 20.7, 9 deaths | 4.9, 5 deaths |
| 600 m | 0.6, 0 deaths | 1.4, 1 death | 11.5, 8 deaths | 0.6, 0 deaths |

HARD is the strongest by far at both ranges. EASY and MEDIUM are near each other when the enemy stands inside both
rows' ranges (300 m): their rows differ by one step of cadence, aim and skill; at 600 m, where range counts,
they order as wanted. A staged fight (the enemy placed by the instrument, not by the mission), one chassis for the
player, no player fire: a measure of the order, not of a flown mission's difficulty.

### The page is INSTANT ACTION's default (both presets)

The title's INSTANT ACTION opens the page unless **`MERCS_INSTANT_ACTION=bet1scn1`**, which flies `bet1scn1` as
before; `MERCS_INSTANT_ACTION=setup` is still accepted (it opens the page, as any other value does). **There is
no Classic shell look** (seen: the title and its pages, `title_screen.rs` and `menu_pages.rs`, draw the same
controls under either preset; the preset is the shell's ruleset, which the title's Options set), so Classic's page
is the same page. It lists what Classic can fly, which is what Enhanced can: the roster is the archive's `MEK` group
among the 62 chassis, with nothing preset-dependent in it. It flies under the shell's ruleset, so under Classic's
when Options say Classic, and its strap says which ("..., CLASSIC RULES: NO PAY, NO SAVE"). The mixed seed is both
pages'. The client's launch line now names the rules and each enemy Mech's five slots. With `MERCS_TOUCH_SHELL` the
touch title's INSTANT ACTION opens this desktop page too, as the lever did (the touch page is another lane's).

### NONE for the enemy's points two and three

Built (it was small): `EnemyPick::Empty`; ENEMY 2 and ENEMY 3 cycle RANDOM, NONE and the Mechs, ENEMY 1 RANDOM and
the Mechs. An empty point stays empty, and a later random point still takes its own member of the generator's
first group (point `k`, member `k`, as `0x10053192` reads it). A lance of no Mech is refused, as before.

### The remade sheets in a generated world (Enhanced)

`world_assets::default_of` lists the generated scenes, `ran0scn1` to `ran9scn1` (Instant Action's and a career's
random contracts'), beside `REMADE_SCENES`: a game played, single player, with the packages found, draws the
remade world there by default. Classic leaves them out: its look refuses remade sheets and structures, drawn and
collided (`SheetDraw`, W10 and W11), as it does on the 50 listed scenes. **`MERCS_WORLD_ASSETS_GENERATED=original`**
(or `classic`, `archive`) leaves the generated scenes out, as flown. A generated world mixes remade sheets (17 of
its 28 sheet keys have a package) with the archive's structures (none of 133 has one), which he has seen and
accepted for now. **The launcher sets `MERCS_WORLD_ASSETS` itself** (`original` for `-Scene bet1scn1 -Title`, its
dry run), and that lever outranks any default: under that command the generated world still draws the archive's
unless the flight passes `MERCS_WORLD_ASSETS='remade'`.

### Measured (lane notes `wr13-ia2.md`; logs in the lane's scratch, `<lane-scratch>\world-remake-13\ia2`)

- **A career builds what it built**: `ia_career_hashes`, 3,000 seeds, `f033a4605eac8d22` and `f8a7b5f2d075f255`, 0
  refusals, as before the change.
- **Every record assembles, in both presets**: `ia_setup_census` with the page's skill, under Enhanced and under
  Classic (`IA_PRESET=classic`): 25,600 records each, all built and assembled, each the same twice, 400 through the
  session's whole start with the player's lance seated, no refusal. The enemy's slot 0 by the page's difficulty:
  EASY 5 and 6, MEDIUM (and 0) 4 and 5, HARD 1 and 2, by group.
- **The shell walk** (`the_instant_action_setup_page_builds_launches_and_goes_back`): LAUNCH hands exactly
  `build(.., EnemySkill::Page, ..)`'s launch, which differs from the game's; NONE on the enemy's second point;
  under Classic's preset the same record launches under Classic's ruleset; the two levers' words.
- **The shell's pictures** (`--selftest-shell`, 1920 x 1080) against the flown build `wr12-1-f1420375`, with this
  lane's three levers at their flown values and unset: 46 equal, the known 10 that differ between any two runs,
  and the page's own picture (its strap, its note, and the turning preview's frame); and a new picture, the page
  under Classic, `shell-title-instant-action-classic.png`. The page is unreachable from the title under
  `MERCS_INSTANT_ACTION=bet1scn1`: the selftest draws it directly.
- **Launched from the page, headless** (the build's client at the title, the launcher's dry-run environment for
  `-Scene bet1scn1 -Title` but its `MERCS_WORLD_ASSETS`, both controller levers off, the pad pressing INSTANT ACTION
  and then START): with no lever, `scene ran0scn1 rules Enhanced seed 535172 year 3050`, the random enemy
  `nga00std`, `aro00std` (a Stuka, as kept) and `ktf00std` on MEDIUM's row `[4, 450, 1, 450, 3]`, "ran0scn1 draws
  the remade world by default", and four remade mountain sheets collided at five placements; flown 25 seconds
  after the launch line. With `MERCS_INSTANT_ACTION_DIFFICULTY=original` and `MERCS_WORLD_ASSETS_GENERATED=original`:
  the enemy on the game's MEDIUM row `[5, 350, 1, 350, 4]` and the archive's world. With those two and
  `MERCS_INSTANT_ACTION=bet1scn1`: the button flew `bet1scn1`, as the flown build. **Not launched from Classic's page
  in the client**: the shell walk and the census carry Classic (the pad's walk through Options was not traced).
- **The client's suite** (16 threads): 1,704 passed, none failed. The replays and the soak: 11 of 11 matched every
  checkpoint, the soak's fingerprint `0x59a0704d2ca632d2` unchanged.

## The preview's glass, remade Mechs in it, and EASY's row (lane wr13-ia3, 2026-12-12)

His words (checklist 10, question 6, above): "The canopy glass on the mech previews is a bit scuffed though and may
need to be fixed. Can we display the remade mechs in that preview window if they are available also (when enhanced
mode is selected, specifically)?" Both are mends he asked for: defaults, with one lever,
**`MERCS_MECH_PREVIEW=flown`**, that puts the preview back as he flew it (the archive's Mech, the old glass, the
package read on the frame).

### The scuffed glass (both presets)

**What it is** (seen, in the code and in the review's crops). The page stands on the title with no room behind
it, so its preview is the **software** preview (`bay_detail::draw_model`'s CPU arm, `hangar::MechPreview::render`),
the same one the Hangar draws when no room is up (`--selftest-shell` draws it so); the MechLab draws its own from
the same `MechPreview`, so it takes the glass too (it still reads the package on the frame: not this lane's). Every chassis's windscreen faces name the animated sky channel, the mission's 64 by 64 cloud sheet; the
preview draws it unkeyed (`canopy_reflection`) and held still, so at the preview's size it is a patch of coarse
grey cloud with near-black blotches where the sheet is clear (a clear texel keeps its stored colour, which is
dark). In a mission the sheet is flattened onto the sky first (`main.rs`, `sky_arena`); in the Hangar's room the
canopy is the room's own dark glass (`shell_model::canopy_material`); the software preview did neither. **The
Hangar's room preview does not have the fault; the Hangar's software preview (and the MechLab's) does, and gets
the mend.** Seen on the MechLab's and the Hangar's self-test pictures.

**The mend** (`hangar::preview_glass`): the sheet flattened onto a pale sky, blurred until no texel stands out, laid
at 30 % over a dark blue-grey, at the sheet's own size so the faces map as before; the canopy faces point at it in
the preview's own copy of the scene. The room draws the canopy by its channel, not this image, so it is unmoved.
Archive Mechs only (a remade Mech's glass is its own part). Both presets: the archive's Mech is Classic's too.

### Remade Mechs in the preview (Enhanced)

**Which**: the mission's own test, through `MechPreview`'s (`remake::enabled`, the page's preset, under
`MERCS_MECHS`; then a package for the chassis read by `remake::dressed`), dressed for the market as the Hangar dresses
a Mech nobody owns. Variants share their chassis's package. Classic, and a chassis with none (all but nine), draw
the archive's. An owned Mech in a software preview (the Hangar with its room down) keeps the archive's: its livery
is the room's.

**Off the frame** (`hangar::remade_soft`): the software preview now builds the archive's Mech alone on the frame
(`MechPreview::build_archive`; before, under Enhanced, `MechPreview::build` read the whole package on the frame and
then drew the archive's anyway) and starts a thread for the remade one; the archive's Mech shows until it is ready,
then the remade one takes its place. The last three are kept. The room's draw is unchanged (it still reads the
package with the model).

**Drawn** through the same stage, lights and turn as the archive's Mech in the same preview: the dressed albedo
brought to 512 on each triangle, lit flat; its glass the preview's dark glass in the coating's tint. Not the room's
materials (normals, roughness, metal, the reflection probe): the software device has none. Framed by its own drawn
bounds, feet on the floor, the view drawn back where a wide Mech would leave the frame as it turns.

### Measured (lane notes `wr13-ia3.md`; scratch `<lane-scratch>\world-remake-13\ia3`)

- **The review** (`hangar::mech_preview_tests::review_the_software_preview`, on this machine's CPU; the packages of
  `src-wr12-1`): every one of the 52 chassis the missions spawn front on, before and after the glass, 50 of them with canopy faces; the nine
  packaged chassis (Atlas, Catapult, Centurion, Commando, Crab, Jenner, Kit Fox, Panther, Timber Wolf) archive beside
  remade at four turns: no remade turn touches the frame's edge. **The stall, stepping through the chassis**: the
  flown build read a package on the frame, 201 to 263 ms cold; now the frame does the archive's build (34 ms at
  worst, the Crab, as before) and the archive geometry for the thread (2.5 ms at worst); the package (201 to 263
  ms) and the faces and albedo (165 to 231 ms) are off it. Drawing the remade Mech costs 6 to 15 ms a frame while it
  turns (the archive's 1.5 to 3.7 ms); a paused preview draws once. **Memory**: 5 to 10 MB a remade Mech in the
  preview, three kept (30 MB at most); each package's maps, 112 to 128 MB, sit in `remake::package`'s cache for the
  life of the process, as they do once the Hangar's room or a mission has read them.
- **The pictures** (`--selftest-shell`, 1920 x 1080): the page under Enhanced shows the remade Timber Wolf
  (`remade preview: timbrwlf ready off the frame in 418 ms`), under Classic the archive's with the new glass. With
  `MERCS_MECH_PREVIEW=flown` and wr13-ia2's three levers at their flown values, against wr13-ia2's build (the
  base, itself equal to the flown build but for its page): 46 pictures equal, and the same 12 differ between two
  runs of this one build (the known 10 and the two page pictures, whose turning preview stands at another angle
  each run); the page pictures differ only inside the preview's rectangle. Unset: the MechLab's and the Hangar's
  software previews take the new glass (seen on their pictures). Not proved with the rotation paused.

### EASY's row (both presets)

The question put to this lane: the 12-seed table above had EASY and MEDIUM level at 300 m. **That was the 12 seeds'
noise.** With 36 seeds (the same instrument, `ia_difficulty_fight`, seeds 1 to 36), EASY on rows 6 and 7 was already
below MEDIUM at both ranges, by 1.6 a second (standard error 0.4) at 300 m and 0.8 (0.2) at 600 m, paired by seed.
Rows tried for EASY (`IA_FIGHT_ROWS`, `EnemySkill::Rows`), damage to the player a second, mean of 36, at 300 m and
600 m, and in how many of the 36 at 300 m the enemy walked off past 500 m without touching him (MEDIUM: 5):

| EASY's rows (group 1, later) | 300 m | 600 m | walked off at 300 m |
|---|---|---|---|
| 6, 7 (as wr13-ia2 built it) | 4.8 | 0.5 | 5 |
| **7, 8 (built)** | **4.1** | **0.6** | 7 |
| 8, 8 | 1.3 | 0.4 | 11 |
| MEDIUM (5, 6) | 6.5 | 1.3 | 5 |

Row 8 for every group is the lowest, but its enemy breaks off without a shot in 11 of 36: it stops fighting. **EASY
now starts at row 7** (`instant_action::PAGE_EASY_ROW`; 7, then 8), the original's own EASY row: the lowest first row
whose enemy still closes. Its gain over 6 is within the noise (0.7 a second at 300 m, standard error 0.6; none at
600 m): say so plainly, it is a small step. MEDIUM and HARD are unchanged, the generator's `first_skill_row` is
unchanged (a career's contracts build what they built: `ia_career_hashes`, 3,000 seeds, `f033a4605eac8d22` and
`f8a7b5f2d075f255`, 0 refusals), and `MERCS_INSTANT_ACTION_DIFFICULTY=original` still gives the game's rows. The
table again, 36 seeds, the page's rows as built:

| enemies placed at | EASY | MEDIUM | HARD | the original's (game MEDIUM) |
|---|---|---|---|---|
| 300 m | 4.1, 10 deaths | 6.5, 17 deaths | 17.3, 27 deaths | 3.5, 9 deaths |
| 600 m | 0.6, 0 deaths | 1.3, 3 deaths | 10.3, 26 deaths | 0.5, 0 deaths |


## Generated planet presentation (checklist 11, E7 and E8c)

On the owner's runs `fleet-title-e-bet1scn1-20261212-112042` and
`fleet-title-e-bet1scn1-20261212-112420`, the client reported no dressing,
no weather table row and no weather record for `ran0scn1`. The dome already
came from the generated world's planet, but the lighting, sky colour, scroll
and fog got the generic `ran0` parameter row.

The client now resolves the included planet once for an Instant Action
launch. It uses the planet's `<env>scn1` sky and weather rows in both presets.
Classic draws the original planet dome and the planet's original `WTHR`
falls. Enhanced draws its modern sky, falls and rain lightning. The generated
world still supplies the dome images and geometry, floor extent and simulation
data. The seven environments with a fall have an archive record, covering rain
on `wol1` and `wol2`, snow on `iva1`, `iva2` and `iva4`, and ash on
`mcc3` and `mcc6`. `MERCS_INSTANT_ACTION_WEATHER=off` restores the flown sky
and weather.

Enhanced also draws its existing terrain scatter, with the generated floor
class used for density and the planet's biome supplying its dressing. Grass,
sand and snow choose their own families when the generated floor differs from
the planet's campaign map. Placements use the stored mission seed and the
generated mission's own masks, terrain and structures. The existing Graphics
world-dressing switch and density still apply, and
`MERCS_INSTANT_ACTION_DRESSING=off` restores the bare generated terrain.
Classic uses the original world presentation.

The presentation is reconstructed from the saved launch when replaying.
Career contracts, including random contracts with an owned Mech, keep their
existing scene presentation. No launch, generator, simulation or replay
format changes are required. The launcher already enables terrain dressing
in its Enhanced title environment. Its own `MERCS_WORLD_ASSETS=original`
override is independent of these options.

## Reviewing generated terrain after checklist 11

`MERCS_INSTANT_ACTION_SEED` supplies the visible seed field's value each time
the page is opened from the main menu, as an unsigned decimal integer. Typing
and ROLL still work. The page
uses the clock when this value is absent or invalid. Generation and the seed
mix are unchanged. This makes a flight comparison repeatable from the title.

`MERCS_INSTANT_ACTION_SHEETS` names an optional pilot directory. For an
Enhanced Instant Action launch, the planet's actual floor class selects a
package folder under that directory. The generated scene name alone would
pick the same folder on every planet. Drawing and collision read the same
ordered folders. Campaign and network launches skip the pilot directory.
See [the mesa review](../world-assets/instant-action-mesas.md).

## The preview at the lane's own pixels, under its own lights (2026-12-20)

His words: "3D mech preview in instant action and Multiplayer is quite low-resolution at the moment, lets fix
that, also improve it's lighting in the preview." A presentation change on the software preview of a page's lane
(`bay_detail::turn_lane`, `turn_lane_dressed`: Instant Action, multiplayer, and the touch Hangar's drag lane). The
desktop Hangar's software preview, the MechLab's and the room's draw are unchanged.

**Where the softness came from** (traced with `MERCS_PREVIEW_TRACE=1` on both pages' self-tests): every lane's
Mech was rendered 480 wide whatever the lane, one sample a pixel with the nearest texel, and the toolkit stretched
it over the lane with a bilinear filter. Instant Action's lane is 962 points square (193, 65), the multiplayer
page's 921 (141, 71), both 339 on the touch frame at 2.455 pixels a point: 1.73 to 2.67 screen pixels a texel, so
blurred, with stair-stepped edges blurred again.

**Now** (`bay_detail::preview_size`, `preview_samples`): the lane's points times the display's scale (962, 1283
and 832 pixels for Instant Action at 1080p, 1440p and on touch; 921, 1228 and 832 for multiplayer), two samples a
side averaged by coverage (`resolve`), within 7,000,000 samples a picture (about 63 MB while it is drawn, on the
CPU; the texture the GPU is given is the target, 6.6 MB at most at 1440p, 14.8 MB on a 4K display, where the
bound leaves one sample a side). One texel a screen pixel.

**Off the frame and paced**: a lane's picture is made on one worker thread and the page draws the last one until
the next is in (the newest request replaces one not begun; a picture of a look the pilot stepped past is dropped).
While the Mech turns, the samples a side give way to a budget of 40 ms a picture by the cost the last pictures
measured (`samples_within`; `MERCS_PREVIEW_BUDGET_MS`); once it holds still, the whole picture is asked for. A
self-test's still is made on the frame at every sample.

**The lights** (`hangar::preview_light`, all numbers there): ambient 0.24; a warm key 0.92 at 40 degrees to the
viewer's left, 35 up; a cool fill 0.36 at 60 to the right, 5 up; a rim 0.85 from behind at 155, 30 up; drawn as
one-sided point lights far off with boxes wide enough to hold the Mech, so each falls as a parallel light, and
turned with the camera. The hall's sun is off for these pictures. Levers: `MERCS_PREVIEW_AMBIENT`,
`MERCS_PREVIEW_KEY`, `MERCS_PREVIEW_FILL`, `MERCS_PREVIEW_RIM` (intensity,azimuth,elevation),
`MERCS_PREVIEW_LIGHTS=before` (the hall's light), `MERCS_PREVIEW_TARGET=before` (480 wide, one sample),
`MERCS_PREVIEW_SAMPLES` (1 to 4), `MERCS_PREVIEW_WORKER=off` (on the frame).

**Measured** (`bay_detail::tests::preview_render_cost_by_size`, a Ryzen 7 5800X shared with other checks, the
Timber Wolf, median and most of 20 turns, the whole picture with its resolve): before, 480 wide, archive 1.2 to
2.1 ms (2.6 at most), remade 7.7 to 11.9 (15.2); now at two samples, Instant Action 1080p archive 16.4 (19.4),
remade 28.9 (34.4); 1440p 30.5 (32.2) and 44.8 (51.6); multiplayer 1080p 16.0 (20.7) and 27.2 (29.9); 1440p 27.5
to 43.7 (44.6) and 43.0 to 66.0 (67.5); touch 13.1 to 18.7 (21.6) and 23.6 to 34.9 (41.7). The page pays none of
it. A CPU about half as quick (a Ryzen 5 1600, an i7-6700T) turns the 1080p and 1440p lanes at one sample a side
(about 15 to 35 ms a picture) and makes the two-sample picture, about 50 to 120 ms, when the turn stops.

## The variant lists: standard configurations, then the player's saved designs (2026-12-21)

A presentation choice of ours about what the page's lists offer; nothing that flies, saves or crosses the wire
changes, and both presets are the same. Seen in Instant Action: the Timber Wolf's variants included `tbr00trn`,
`tbr01trn`, `tbr50std` and `tbrfastd`, and the player's saved designs could be reached only through CHANGE MECH.

**What the original's list held** (the read `ia-read.md`, line 41, and the shell's strings): a chassis's archive
configurations formatted `%s%02dstd`, `00` to `49`, then the Instant Action MechLab's own designs
(`mek\%s??usr.mek`). So it never offered a training, `fastd` or `50std` configuration, and it did list the
player's designs among the variants.

**The census** (every `MEK` configuration of the 62 chassis, compared field by field with its chassis's `00std`,
and searched for by name in every `BWD` resource and every file of the install tree): 219 configurations, of
which 127 are `00std` to `49std` (148 was printed here first: the count the lists offered after the first rule).

| Kind | Chassis | What it is | Where the game names it |
| --- | --- | --- | --- |
| `NNtrn` (11) | Fire Moth (3), Kit Fox (2), the Clan Jenner (`jnr`), Mad Dog (3), Timber Wolf (2) | "TRAINING CONFIG" (two read "PRIMARY CONFIG"): five carry no weapon, the rest a training load | nowhere by name |
| `fastd` (30) | 30 Inner Sphere and Clan chassis | the `00std` again: 5 identical in every field, 18 apart only in the record's trailer or slot layout, 6 in their heat sinks; the Assassin's is an ASN-101 with three more weapons | nowhere by name |
| `50std` (30) | the same 30 | a campaign opponent's lighter load (the Timber Wolf's 10 t of armour, 22 t of weapons; the UrbanMech's weighs 1 t) | 27 campaign definitions (`mas6cam1` for the Timber Wolf) |
| `51std` to `53std` (9) | Commando, Jenner, Panther | stripped loads, as `50std` (the Jenner's `51std` has no armour and no weapons) | 4 campaign definitions |
| `fbstd` to `fdstd` (9) | Commando, Jenner, Panther | the `00std` again, as `fastd` | nowhere by name |
| `01afu` (2) | Fire Moth, Kit Fox | movement 0: unfinished records | nowhere by name |
| `00spc` (1) | Elemental | two weapons to the `00std`'s three, "PRIMARY CONFIG" | nowhere by name |

**Built**: `mercs_shell::instant_action::offered(configuration)`, one rule on the name after the chassis's three
letters, for every chassis: not `NNtrn`, not `fastd`, not `50std`. The page's lists (the previous and next buttons
on desktop and touch, the arrow keys, the pad's steps to the same buttons, the selector's stock rows and
`cycle_variant`) offer what it accepts; 71 configurations on 33 chassis go (the Timber Wolf's four; the Fire
Moth's five; the Kit Fox's, Jenner IIC's and Mad Dog's training ones; each of the other 28 its `50std` and
`fastd`), and the Timber Wolf's list is `tbr00std` to `tbr04std`. A random enemy point is the generator's `xxx00std`
as before; an add-on's variant is still offered. The kinds the census found and the owner did not name
(`51std` to `53std`, `fbstd` to `fdstd`, `01afu`, `00spc`: 21 configurations on six chassis) **stay offered, for his
word**; the original offered none of them, and the rule's one line would take them out. A configuration left out
stays a point's base when a saved design was built on it (`ChassisChoice::unlisted`, `SetupPage::point_of`): the
lab could copy one before today.

**The owner's decision on the other four kinds** (2026-12-21, later): leave them out. The rule is now stated as
what the original's own list offered: a configuration is offered when the name after the chassis's three letters
is `NNstd` with `NN` from `00` to `49`, or `z` and four characters (an add-on's variant, `mercs_addons`' alias).
On the archive this is exactly the first rule less the 21 configurations of the four kinds; nothing else changes
state, since every configuration the 62 chassis hold is either `00std` to `49std` or one of the seven kinds above.
Left out by this change: `cmd51std`, `cmd52std`, `cmd53std`, `cmdfbstd`, `cmdfcstd`, `cmdfdstd`, the same six of
`jen` and `pnt`, `frm01afu`, `ktf01afu` and `ele00spc`. No chassis goes: the Commando, Jenner and Panther keep
their `00std` alone, the Fire Moth and Kit Fox `00std` to `04std`, the Elemental `ele00std` to `ele02std`, so no
configuration was kept as a chassis's only entry. **Final counts**: 62 chassis, 127 configurations offered, 92
left out (on 34 chassis), of the 219 held. A configuration left out is still a saved design's base, and a random
enemy point is still the generator's `xxx00std`; an enemy point set by hand steps through the same list.

**The player's saved designs** (`design_bay::cycled`): after each chassis's offered variants, every design saved
on that chassis that flies (read with the lab's rules done again, within its tonnage, no refit unfinished), by
name as the selector lists them, named as the selector names them. A step onto one puts it in the seat as the
selector's USE FOR does: the preview shows it, LAUNCH flies its configuration, fire modes and paint. One that
does not fly is not reached and stays in the selector, marked why. The folder is read at each press, so a design
saved or deleted while the page is open is reached, or passed over, on the next press. The page's previous and
next step through every chassis in turn (item 31's single cycle), so left from a chassis's first variant is the
previous chassis's last saved design, and the whole list wraps at its two ends. Career lists, multiplayer lists
(ADR 0298) and a scene's own seats are unchanged.

## Where a saved design is kept, and Android (2026-12-21)

A saved design is a `.omd` file in the designs folder, `designs` beside the controls file: in the folder of
`MERCS_CONTROLS` where that is set, else `Mercs/designs` in the data folder (`APPDATA` on Windows,
`XDG_DATA_HOME` or `~/.local/share` elsewhere), beside `Mercs/saves`. The desktop's folder is as it was. On
Android the start-up sets `XDG_DATA_HOME` to `files/data` in the app's private storage, so the folder is
`/data/user/0/<package>/files/data/Mercs/designs` for both the review and the released app. Until this date
SAVE AS failed there with "Permission denied (os error 13)": a new design was written beside its name and
hard-linked into place, and Android refuses every app a hard link. A new design is now created under its own
name, which is never taken from another file, and written in place (a failed write removes it); a confirmed
replacement is still written beside and renamed over the old file. No design could be saved on a phone before,
so none is moved. A design that cannot be written says which, where and why in the dialog's one sentence.

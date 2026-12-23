# ADR 0019: One ruleset switch over the individual settings

- Status: **Built**, 2026-09-11, in the campaign plan's milestone 3:
  `mercs_shell::ruleset` resolves the preset in one place with the
  environment's overrides beneath it, the shell's options page presents
  both groups and moves a touched preset to Custom, the career save
  records the ruleset, and a flight takes its four simulation switches
  from the resolved ruleset rather than from four environment readers.
  Proposed 2026-09-10; the design is the owner's and is taken. The shell will present it, so it is settled
  before the campaign chooses what a career records. **Amended the same day**
  with a presentation group, which the damage appearance needed and which the
  original text had asked for by name; its first entry has a lever and a
  question for the owner.
- Answers the open item in [ADR 0000](0000-open-decisions.md): *Classic is a
  separately selectable reference ruleset* and Enhanced changes must be *named
  and versioned*, which the project has never introduced.
- Governs [ADR 0011](0011-sound-device.md), [ADR 0013](0013-leg-loss-survival-roll.md),
  [ADR 0014](0014-durability-scale.md), [ADR 0016](0016-armour-facing-follows-the-torso.md)
  and [ADR 0018](0018-weapon-convergence.md), each of which introduced one
  environment variable of its own.

## Context

Five ADRs have each departed from a recovered rule and each left behind one
environment variable to restore it: `MERCS_AUDIO_PAN`, `MERCS_LEG_LOSS`,
`MERCS_DURABILITY`, `MERCS_ARMOUR_FACING`, and `MERCS_CONVERGENCE` when it
lands. A player who wants the original's rules has to know all five and set
them together.

That was fine while the only user was the owner at a command line. It stops
being fine at the shell, which has to present this as a choice, and at the
campaign, which has to record what a career was played under.

## Decision

**A single preset over individually adjustable settings, in an options section
called *Ruleset*.**

- **The preset has three states: Classic, Enhanced and Custom.** Choosing
  Classic or Enhanced sets every setting below it. Enhanced is the default.
- **Touching any individual setting moves the preset to Custom.** It does not
  silently continue to read *Enhanced*, because then the page would be lying
  about what is running and a flight report naming a preset would be worthless.
- **Custom is a first-class state**, recorded in the career save with the
  settings it stands for, so a career can say what it was played under.
- **The section is called *Ruleset*.** Not *Enhancements*: some entries restore
  the original rather than improve on it, and the project's own fidelity
  contract already uses this word.
- **The environment variables stay** as the overrides underneath, which is what
  makes a headless run and a bisect possible.

### The presets

| Setting | Classic | Enhanced | ADR |
| --- | --- | --- | --- |
| Armour and structure, an extra factor over the difficulty | authored | authored (doubled before `RULE` version 39; the stepper is Custom's; any career's 2.0 stored before version 40 loads 1.0) | [0014](0014-durability-scale.md), [0061](0061-the-original-s-difficulty.md), [0062](0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md) |
| A leg emptied of structure | the per-hit draw | holds once, then goes | [0013](0013-leg-loss-survival-roll.md) |
| Armour facings follow | the legs | the torso | [0016](0016-armour-facing-follows-the-torso.md) |
| Weapons | fire parallel | converge on the crosshair | [0018](0018-weapon-convergence.md) |
| An AI's aim | fixed, per opportunity | closes on its target | [0018](0018-weapon-convergence.md) |
| An AI with a wall in the way | fires into it | holds fire | [0035](0035-ai-holds-fire-when-the-world-is-in-the-way.md) |
| An AI Mech in a burning wreck's blast | stands where its orders put it | walks out | [0036](0036-ai-mechs-keep-clear-of-burning-wrecks.md) |
| A flying craft over a Mech or a vehicle | pushes it into the ground and strikes it | passes over it harmlessly | [0041](0041-flying-craft-give-way-to-the-ground.md) |
| `q` on a structure without a contact bit | refused once after a target cycle | taken on the first press | [0038](0038-one-press-takes-the-target-at-the-reticle.md) |
| A missile lock | earned only while a guided weapon is selected | earned for any guided launcher aboard, whatever is selected | [0051](0051-a-lock-for-any-launcher.md) |
| A guided missile's seeker (since `RULE` version 100) | steers at where its target is, so it passes behind a Mech crossing its line faster than about 7 m/s | steers at where its target will be when it arrives, every guided shot, the AI's too | `MERCS_MISSILE_LEAD=pursuit` or `lead`, [0199](0199-locked-lrms-against-dumbfired.md) |
| Launchers fired together (since `RULE` version 101) | share one crowd of bursts: a fourth within 5 m is refused whoever fired it and splashes nothing, so a volley splashes less than its launchers' sum | each launcher's splash is what it would be fired alone and a volley's the sum, the picture the original's | `MERCS_SPLASH_CROWD=shared` or `launcher`, [0204](0204-launchers-fired-together-add-up.md) |
| An actor with no surface within 10 m under it (since `RULE` version 105) | stands over the plane at `y = 0`, so one coming down over a relief basin more than 9 m deep is caught on the plane over the ground | stands over the relief's own height under it and falls to the ground, every actor; Classic has no relief | `MERCS_ACTOR_GROUND=plane` or `relief`, [0212](0212-an-actor-over-a-relief-basin-lands-on-the-relief.md) |
| A shot under the floor plane with no surface within 10 m of it (since `RULE` version 104) | strikes the plane at `y = 0`, so one fired from a relief basin more than 10 m deep bursts at the tubes | meets the relief's own height under it, every shot, the AI's too; Classic has no relief | `MERCS_SHOT_GROUND=plane` or `relief`, [0210](0210-a-shot-in-a-relief-basin-meets-the-relief.md) |
| A weapon's pace (since `RULE` version 81; its value 3 since 103) | the records: LRMs every 9.2 to 15.2 s with no firing heat, SRMs and Streaks every 6.5 to 10.0 s, PPCs 10 a bolt (the Clan ER PPC 15), Gauss and PPC at their own speed, autocannons four to five shots a second | the range pass over the balance pass: the LRMs and SRMs on the records' cycles, the LRMs at tabletop's heat and the LRM 15 and 10 rippled as the LRM 20, the SRMs at tabletop's heat, the PPCs at the record's bolt; the balance pass's autocannons, Gauss rifles, machine guns and pulse lasers, Gauss and PPC three times as fast | `MERCS_WEAPON_PACE=recovered`, `retimed`, `rebalanced` or `ranged`, [0105](0105-enhanced-retimes-gauss-ppc-and-autocannons.md), [0176](0176-enhanced-weapons-rebalanced-record-by-record.md), [0205](0205-weapons-paced-by-their-range.md) |
| A machine gun's unit of ammunition (since `RULE` version 138) | one round | three rounds, 20 ticks apart, a third of the unit's damage each, each round's critical attempts gated so a unit's chance of one is the one round's | `MERCS_MG_ROUNDS=one` or `three`, [0276](0276-a-machine-gun-fires-three-rounds-a-unit.md) |
| A disable objective (rog1scn1's "Disable Rogue Mech") | granted when the living target misses a waypoint leg's deadline | also the moment it loses a leg | [0056](0056-a-disable-objective-on-a-lost-leg.md) |
| The ground | the original's flat floor | the relief at strength 20 (since `RULE` version 29, the owner's T1), ridges, troughs and hills in the play area too under the current recipe; any strength the rules carry | [0048](0048-ground-relief.md) |
| The AI over the relief | the recovered rules: a crest holds an attacking actor's fire for as long as its manoeuvre lasts | an attacking actor whose fire the relief has held for two seconds closes on its target | [0048](0048-ground-relief.md) |
| The AI's avoidance probe on a slope (since `RULE` version 37) | the recovered probe, level from the actor's feet: climbing a walkable face it meets that face first and stops, so a wall further up is never probed | where the recovered probe stops on walkable ground, a second ray along the ground underfoot (two metres up, tilted by the slope) finds a face too steep to walk, and the recovered avoidance steers round it (the owner's Q10 of stage 6) | `MERCS_AI_PROBE=level` or `ground`; [0048](0048-ground-relief.md) section 17 |
| The AI's steering round an obstacle (since `RULE` version 50) | the recovered pass: a quarter throttle on every refresh the way ahead is blocked, the turn toward the obstacle's clear side (since `RULE` version 54) and the course held while the goal is behind the obstacle (since `RULE` version 56), and a short actor's probe past its size (since `RULE` version 57), corrections in both presets (the owner's Q11 of stage 9 and his answer on R11's numbers; both builds' turn toward its centre, `MERCS_AI_SIDE=centre`, and hand-back as soon as the way ahead clears, `MERCS_AI_HOLD=handed`, before) | the recovered pass with its probes reaching the actor's own size further, a new obstacle's side the clear one, the crawl only where the turn at speed cannot be made, the course held while the goal's line is blocked, and the ground-following ray where the level cast meets nothing (the owner's Q12 and Q21 of stage 7) | `MERCS_AI_STEERING=recovered` or `round`, `MERCS_AI_SIDE=centre` or `clear`, `MERCS_AI_HOLD=handed` or `held`, `MERCS_AI_REACH=centre` or `short`; [0068](0068-the-ai-steers-round-an-obstacle-at-its-speed.md), [0080](0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md) (placeholders) |
| Sound panning | soft (hard over before `RULE` version 36: the owner's Q19 of stage 6 made the soft law a correction in both) | soft | [0011](0011-sound-device.md), [0058](0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md) |
| bet2's friendly tank (since `RULE` version 79, the owner's tuning; both columns the armed drive at x4 from 75 to 78) | its fight as authored, half its built rounds back on its way, its rear as its front at x1.75 | its fight split between two LBTs at half its rounds, none back on its way, x5.25 | [0093](0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md) section 10 |

**Classic sets durability to one, and that is the point of a preset.** Doubled
armour exists to answer three repairs that made shots land more often; under
Classic rules those repairs are still in place, so the doubling would make
fights interminable rather than faithful. The interaction is exactly the sort
that individual switches get wrong and a preset gets right.

### The presentation group

**A second section, beside the ruleset and not inside it**, added 2026-09-10
when the damage appearance turned up the first entry that needed one. A player
may well want the original's rules with a modern picture, or the reverse, so
these do not move when the ruleset preset does.

| Setting | Classic | Enhanced | Where |
| --- | --- | --- | --- |
| Texture filtering | linear (nearest until 2026-10-14) | linear | `MERCS_TEXTURE_FILTER=nearest` for the original's, hardware only; the machine's Graphics row |
| Palette fades | the authored lookup | arithmetic | `MERCS_FADES` |
| The eight-bit look | on | off | `MERCS_EIGHT_BIT`, software only |
| A hurt section's shade | grades down to black on every map (the map's own arm until 2026-10-14) | grades down to black on every map | `MERCS_DAMAGE_SHADE=classic` for the map's own arm: white on 21 maps, black at once on 47 |
| An effect's depth | sorted against the world (in front of it until 2026-10-14) | sorted against it | `MERCS_EFFECT_DEPTH=classic` for in front of the whole world |
| The death explosion's card | faces the camera (fixed, edge-on from the side, until round nine, 2026-11-06) | faces the camera | `MERCS_DEATH_CARD=classic` for the original's fixed card, [0039](0039-the-death-explosion-faces-the-camera.md) |
| The sprite tool's corner marks | a faint dot at each corner of 121 sprite images | cleared at load | `MERCS_CORNER_MARKS=classic`, [0042](0042-the-sprite-corner-marks-are-cleared.md) |
| Mech models | the archive's, and with them the archive's cockpit (the review launcher's Classic flights and a restart as Classic too, since B12) | the remade wherever a chassis has a package, and with it the Catapult's remade cockpit, the archive's elsewhere (since B13, `RULE` version 51; the archive's before) | `MERCS_MECHS=remade` or `archive`, hardware only, [0043](0043-remade-mechs.md), [0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md), [0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md) |
| The cockpit view as the torso tilts | level, the reticle riding the tilt | follows the aim, the reticle centred | `MERCS_VIEW_PITCH=level` or `centred`, [0044](0044-the-pilot-sits-inside-the-remade-mech.md) |
| The HUD | the original's, and the cockpit screens' stand-ins; its target box unfloored, a far target's corners meeting as both builds draw them (since B8) | the Enhanced HUD over the original's, the elements it replaces left out, and the cockpit screens' pages; a target box at least eight pixels either side (this client's floor) | `MERCS_ENHANCED_HUD=1` or `0`, PLAN_ENHANCED_HUD E8; the box's floor `MERCS_TARGET_BOX_FLOOR=none` or `8` |
| The HUD in a headset (follows the HUD row above; the machine's, not stored in a career) | the original's on one plane ahead at the head HUD's distance and width, fixed in the cockpit or held to the horizon, its reticle, target box and lock-on flourish drawn in each eye at the world's depth (since B9), the panes' pictures (the target's, a camera pane's) rendered into the plane as the desktop renders them (since B10) | the Enhanced HUD's headset layout, fixed in the cockpit by default (since B9), its lower panels and the Quiet cockpit's console raised clear of the dash's displays (B9, B10), the console then lowered to 9 degrees and pitched forward to a 24 degree face tilt (B11), then 40 (B12, the tilt he flew) | `MERCS_VR_CLASSIC_HUD=cockpit`, `horizon` or `off`, `graphics.json`'s `vr_hud.classic`; `MERCS_VR_CLASSIC_PANES`; `MERCS_VR_HUD_LAYOUT`, `MERCS_VR_HUD_LIFT`, `MERCS_VR_HUD_CONSOLE_LIFT`, `MERCS_VR_HUD_CONSOLE_TILT`; [0046](0046-vr-through-openxr.md) sections 24 to 27 |
| A cut face whose texels are not one affine map, on the GPU world renderer | the original's fan of what the clip leaves | the face's own triangles | `MERCS_WORLD_FAN=original` or `faces`, GPU world renderer only, [0045](0045-the-resident-world-renderer.md) |
| How far a missile's, a shot's or an explosion's light reaches | its whole box, at full | fades with distance to nothing at its radius | `MERCS_LIGHT_FALLOFF=off` or `on`, [0052](0052-point-lights-fall-off.md) |
| The smoke and fire cards the 8-bit build's map libraries bind | drawn as it binds and animates them | left out, and lit particle plumes of smoke and fire stand where they stood, each fire lighting the ground round it (since item 9, 2026-10-25) | `MERCS_WORLD_EFFECT_CARDS=recovered` or `off`, [0054](0054-effect-cards-and-scenery-images.md); the plumes `MERCS_PLUMES=off`, hardware only, [0100](0100-enhanced-plumes-of-smoke-and-fire.md) |
| The sky over a planet's dome | the original's dome | the modern sky: the mission's own light and fog, three cloud layers, the weather table, the ring's skyline as distant spires | `MERCS_SKY=original`, `remade` or `modern`, hardware only, [0047](0047-remade-textures.md) decision 23 |
| A helicopter's rotor disc | the 8-bit build's keyed blur flipbook, `A9HELE01`-`09` on the registry clock (since V11; a grey disc before) | the disc spun about its hub, four motion-blurred blades over a faint disc, a wreck's still (since V11) | `MERCS_ROTOR=flipbook`, `spun` or `blur`, [0058](0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md) |
| The thermal view (`l`, light amplification) | the whole picture read back through its palette, the cockpit with it, as the original's display | under the remade cockpit's interior, the world seen through its glass alone, the interior lit by a glow in proportion to what the glass shows (since B12; the whole picture where no interior is drawn), at strength 1.5 (since B13; 0.6 before) | `MERCS_THERMAL=whole` or `glass`, `MERCS_THERMAL_GLOW=<strength>`, hardware only, [0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md), [0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md) |
| What falls round the eye where a mission's `WTHR` record asks (rain, snow, ash), and lightning on the rain maps | the original's falls, nine cells round the camera, as both builds draw them (a correction since W7) | a modern near-field pass of rain, snow or ash about the eye, and lightning lighting the sky, scene and cockpit on the rain maps | `MERCS_FALLS=none`, `recovered` or `modern`; `MERCS_LIGHTNING=off`; [0047](0047-remade-textures.md) decision 24 |

**The Mech models were the exception: both presets drew the archive's** until
every chassis had a remade package (the owner's answer 2 to ADR 0043), so a
player who turned them on was Custom; **since version 51 Enhanced's column
is the remade** (below). `RULE` version 9 stores the setting, and
version 10 the cockpit view's pitch (the owner's call, 2026-09-27: the
original's for Classic, the modern way for Enhanced), and version 11 the HUD
(2026-09-30: the original's for Classic, the Enhanced HUD for Enhanced; an
older save takes its preset's column, so an Enhanced career opens on the
Enhanced HUD), and version 13 the GPU world's fan (the owner's answer 2 of
wave 1, 2026-10-03: the original's for Classic, the faces' own triangles
for Enhanced; an older save takes its preset's column). Version 12 between
them is the ground relief's, a rule ([0048](0048-ground-relief.md)), and 14
the missile lock's, another ([0051](0051-a-lock-for-any-launcher.md)).
Version 15 stores the point lights' law (the owner's choice after flying
both, 2026-10-12: the box for Classic, the falloff for Enhanced; an older
save takes its preset's column; [0052](0052-point-lights-fall-off.md)).
Version 16 (wave 5's A5)
stores where a mis-authored hull stands, `Rules::hull_alignment`: a
correction of a Titanium data bug, realigned in **both** columns, so no
preset differs by it and it has no row above. It is a rule only so a
recording says which world it flew: a recording that predates it replays
with the hull's volumes where the archive put them, and
`MERCS_WORLD_REALIGN=off` (Titanium's placement) makes a flight Custom.
See [ADR 0049](0049-world-assets-remade.md)'s N02 section and its A5
addendum. Version 18 (wave 5's F5) stores the lock's sight line,
`Rules::missile_sight`, then an Enhanced rule: an older save takes its
preset's column, and a recording that predates it replays with the
original's lock through anything
([0051](0051-a-lock-for-any-launcher.md)'s sight-line section). Version 19
(wave 5's E5) stores the smoke and fire cards,
`Presentation::effect_cards` (the owner's answer to Q2, 2026-10-12:
recovered for Classic; for Enhanced omitted until its effects stream
recreates them; an older save takes its preset's column;
[0054](0054-effect-cards-and-scenery-images.md)). Version 20 (wave 5's
C6) stores whether Mechs pass through the nuke markers,
`Rules::nuke_markers`. Like the hull, it is a correction in **both**
columns (the owner, 2026-10-14), with no row above. A recording that
predates it replays with the markers solid, and
`MERCS_NUKE_MARKERS=solid` makes a flight Custom. See ADR 0041's addendum.
Version 21 (wave 5's F6) **moves the sight line into Classic's column
too** (the owner's Q14,
2026-10-14: "Yes, classic too."), so it has no row above any more and is a
correction like the hull's: a Classic career saved before it takes it and
keeps its preset, and a recording that predates it replays as flown,
Classic's through anything. And it stores the NARC beacon,
`Rules::narc_beacon`, the original's rule built late, planted in both
columns: a recording that predates it replays with none planted
([0051](0051-a-lock-for-any-launcher.md)'s F6 section). Version 22
(wave 5, stage 2's K6) appends nothing: it marks the presentation's first
bytes as written under the Classic column that takes three corrections
(*Classic takes three corrections*, below). Version 23 (wave 5, stage 2b's
A6) stores where a wreck's parts hang, `Rules::wreck_parts`: `V_BAPRTA`'s
stray part gathered into the truck, a correction in **both** columns (the
owner's Q23, "correct it."), with no row above. A thrown part is struck and
splashed, so a recording that predates it replays with the part where the
archive hangs it, and `MERCS_WRECK_PARTS=authored` makes a flight Custom.
See ADR 0049's A6 addendum. Version 24 (wave 5's S7) stores the sky,
`Presentation::sky` (the owner chose to roll the modern sky in, 2026-10-14:
the original's for Classic, the modern for Enhanced, the remade selectable;
an older career takes its preset's column, a Classic one with the remade
music included, and a recording that predates it replays under the
original's sky, as flown; [0047](0047-remade-textures.md) decision 23).
Version 25 (wave 5, stage 2b's M6) stores what a guided shot steers at and
what its arrival delivers, `Rules::missile_aim`: **the original's in
Classic, the sphere's centre in Enhanced** (the owner's Q8 of stage 2, "Yes,
lets do that.", then his option 3 after MC7's comparison, 2026-10-15). A
career saved before it takes its preset's column; a recording that predates
it replays steering at the sphere's centre with no arrival; any other rule
in a column (`MERCS_MISSILE_AIM=original`, `sphere` or `strike`) makes a
flight Custom. See
[0051](0051-a-lock-for-any-launcher.md)'s M6 section. Version 26 (wave 5's
W7) stores the falls, `Presentation::falls` (the owner's Q62 and Q64: the
recovered falls for Classic, a correction, the modern near field and the
rain maps' lightning for Enhanced; an older career takes its preset's
column, the music and the sky set aside, and a recording that predates it
replays with nothing falling, as flown; [0047](0047-remade-textures.md)
decision 24). Version 27 (wave 5, stage 3's A7; a placeholder until
integration) stores what becomes of a section a loadout authors empty,
`Rules::empty_sections`: **standing until struck in both columns**, the
original's (the owner's Q24 of stage 2b: sig2scn1's turrets "remain until
the player fires upon them"), with no row above. Neither build has the
catch-all sweep that took such a section on the first tick here
([damage resolution](../behavior/damage-resolution.md), *Sections a
loadout authors empty*). The two turrets then fight, so a recording that
predates it replays with them lost on the first tick, as flown, and
`MERCS_EMPTY_SECTIONS=lost` makes a flight Custom. Version 28 (wave 5,
stage 4's A8; a placeholder until integration) stores when a disable
objective is granted, `Rules::disable_on_leg`: **the original's in
Classic, at a missed waypoint leg's deadline; also on the target's lost leg
in Enhanced** (the owner, 2026-10-16: "let's add an enhanced rule to grant
it as soon as the rogue loses a leg"). A career saved before it takes its
preset's column; a recording that predates it replays under the original's,
as flown; `MERCS_DISABLE_ON_LEG=deadline` or `leg` against the column makes
a flight Custom. See [0056](0056-a-disable-objective-on-a-lost-leg.md).
Version 29 (wave 5, the terrain's R8; a placeholder until integration)
**moves Enhanced's column onto the relief at strength 20** (the owner's T1,
2026-10-16: "Yes."), whose switch and strength version 12 already stores,
and appends what the AI does about the relief, `Rules::relief_ai`: **the
recovered rules in Classic, Enhanced's in Enhanced** (his T3: "it might
require some improvements to the AI so that it knows how to navigate those
changes also. We'll keep this as an enhanced-only change."). Classic keeps
the original's flat floor. A career saved before it takes its column: the
AI's rule, and the relief on at 20 where it stored the relief as both
columns had it then, off at strength 1, and its rules are not Classic's;
one that set the relief itself keeps it (`take_corrections`). A recording
that predates it replays as flown, on the relief it stored and under the
recovered AI. `MERCS_RELIEF=off` and `MERCS_RELIEF_AI=recovered` (or
`aware`) against the column make a flight Custom. See
[0048](0048-ground-relief.md)'s recipe 5 section.
Version 30 (wave 5, stage 5's V9; a placeholder until integration) stores
three settings, each **the same in both columns**, so none has a row above:
the actor sweep's pair frame, `Rules::pair_frame`, **both actors' origins
for a pair with a vehicle in it** (the original's in both builds, a
recovery; the owner's note of 2026-10-18, walking well beneath a helicopter
bumped it; two Mechs stay at their positions until he chooses the full
form); the flyer class ADR 0041's
give-way reads, `Rules::flyer_class`, **by where the model is drawn**, which
takes in `AIRCRFTA` (only Enhanced's give-way reads it); and what a head
kill does with the head, `Rules::head_throw`, **thrown** (the original's in
both builds, a recovery). A career saved before it takes them and keeps its
preset. A recording that predates it replays as flown: the pair test at the
positions, the flyers by their rest height and the head kept.
`MERCS_PAIR_FRAME=positions` (or `origins`, the full form),
`MERCS_FLYER_CLASS=rest` and `MERCS_HEAD_THROW=kept` make a flight Custom.
See [0041](0041-flying-craft-give-way-to-the-ground.md)'s V9 addendum.
Version 31 (wave 5,
stage 5's W10; a placeholder until integration) stores where a structure the
archive places off the ground stands, `Rules::structure_footing`:
`sig2scn1`'s two cooling towers and its transformer, with their stubs,
wrecks and smoke cards, settled onto the floor from 1.42 m up, a correction
in **both** columns (the owner, 2026-10-18: "we should fix it and have them
properly settled on the ground", "yes, they should be fixed for classic
too."), with no row above. Their colliders, support and bodies move, so a
recording that predates it replays with them where the archive places them,
and `MERCS_WORLD_SETTLE=authored` makes a flight Custom. See ADR 0049's W10
section.
Version 32 (wave 5, stage 6's V10; a placeholder until integration) stores
two settings, each **the same in both columns**, so neither has a row above:
what becomes of a flyer killed in the air, `Rules::flyer_wrecks`, **it
falls** whole and comes apart where it lands, a correction (the owner's Q14
of stage 5: "Enhanced and classic. A dead helicopter should not be left
hanging in the air ... we'll treat it as a bug fix across the board", and
his option (a)); and whether the ground-follow band holds a Mech to a
cliff's face, `Rules::walk_off`, **it falls** by the map's gravity off any
descent steeper than 45 degrees, both builds' fall off an edge (his Q3:
"the speed with which the mech falls over the side should stem from standard
gravity for the map"). A career saved before it takes them and keeps its
preset. A recording that predates it replays as flown: the wreck hovering
where it died and the band on the face. `MERCS_FLYER_WRECKS=hover` and
`MERCS_WALK_OFF=follow` make a flight Custom. See
[0057](0057-a-flyer-killed-in-the-air-falls.md).
Version 33 (wave 5, stage 6's W11; numbered at integration, after V10's 32) appends no
byte: version 31's footing takes a third value, **every structure the
table names settled** (`StructureFooting::SettledAll`), both columns'
again, with no row above (the owner's Q20 of stage 5, "check through the
maps to find any other floating structures and properly settle them upon
the ground also", and his Q4, buz1's headquarters and power supply, "in
both classic and enhanced modes"): the stage 6 census's 68 roots in sixteen
more resources, buz1's two among them. A career saved before it that
stored 1 (settled, the column of then) takes the column, so its preset is
unchanged; a recording that predates it and stored 1 replays with
`sig2scn1`'s plant alone settled, every other structure where the archive
places it, since their colliders, support and bodies move.
`MERCS_WORLD_SETTLE=sig2` (that recording's world) and `authored` make a
flight Custom. See ADR 0049's W11 section.
Version 34 (wave 5, stage 6's W12; a placeholder until integration) stores
where `buz1scn1`'s mesa stands, `Rules::buz1_mesa`, **lowered** in both
columns, so it has no row above: both archives author the play area as the
flat top of a mesa 1,859 m tall, and the owner's departure brings it to
100 m with everything on and over its top lowered with it (his Q4 of stage
5 and his words after the research: "making it just a hundred or so meters
high ... lets make it both. I know it's technically not a change that's
true to the 'classic' but I think that original choice made little sense
with broader view distances considered as they are in our engine ... I'll
own that choice."). The top's support, its structures, the paths, the
markers, the actors and the class 2 craft's held height move, so a career
saved before it takes the column and keeps its preset, and a recording that
predates it replays on the tall mesa. `MERCS_BUZ1_MESA=authored` makes a
flight Custom. See ADR 0049's W12 section.
Version 35 (wave 5, stage 7's W13; a placeholder until integration)
appends nothing: version 31's footing takes a fourth value, 3, **every
structure the table names settled with `wol1scn1`'s, `wol3scn1`'s and
`wol5scn1`'s trees and `gra1scn1`'s boat** (`StructureFooting::SettledDoubtful`),
both columns', with no row above (the owner's Q14 of stage 6, of the
census's doubtful rows: "yes, the wol trees and gra1's boat need to be
settled."). The trees stood 1.76 m (wol1) and 11.76 m (wol3, wol5) over
their marsh sheets and the boat 73 cm over gra1's dry seabed. A career saved
before it that stored 2 (the column of then) takes the column, so its
preset is unchanged; a recording that predates it and stored 2 replays with
the census's table alone (`SettledAll`), the trees and the boat where the
archive places them, since their colliders, support and bodies move.
`MERCS_WORLD_SETTLE=census` (that recording's world), `sig2` and `authored`
make a flight Custom. See ADR 0049's W13 section.
Version 36 (wave 5, stage 7's V11; numbered at integration, after W13's
35) stores three
settings. Two are rules **the same in both columns**, so neither has a row
above: where a splash measures an actor from, `Rules::splash_centre`, **the
object's origin**, both builds' (the owner, after the stage 7 research:
"Agreed."); and where a wreck's fire burns, `Rules::wreck_burn`, **at every
wreck's origin on every update**, both builds' burn (his Q3 of stage 6, "yes,
lets recover that for every wreck."), a falling flyer's held until it lands
(his Q2, "Yes, burn until it lands.", a correction). The third is the
presentation group's rotor, `Presentation::rotor`, in the table above: the
8-bit build's flipbook for Classic, the spun blades for Enhanced. A career
saved before it takes the columns and keeps its preset (the rotor its look's
column); a recording that predates it replays from the position with V10's
fire. `MERCS_SPLASH_CENTRE=position` and `MERCS_WRECK_BURN=at-death` make a
flight Custom. The same version moves Classic's **sound pan** to the soft law
(his Q19, a correction; no byte): a Classic career saved before it, which
stored the hard pan as its column, takes it (`save::take_corrections`). See
[0058](0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md).
Version 37 (wave 5, stage 7's L10; numbered at integration, after W13's
35 and V11's 36) stores how an AI actor's avoidance probe meets a slope,
`Rules::ai_probe`: **level** from its feet in Classic's column, the probe
both original builds run (`0x1006484C`), and **following the ground** in
Enhanced's: where the level probe stops on walkable ground, a second ray two
metres up and tilted by the grade underfoot looks for a wall further up the
slope (the owner's Q10 of stage 6: "Sgt Unther (Dead-Eye) gets stuck on
some of the geometry on tra3 along the way to Nav Alpha, so we'll likely
either want to correct his routing there or smooth that edge"; replayed,
Dead-Eye pressed into `TLADUNI`'s 47.3 degree face, which the recovered
probe, stopped by the walkable slope under it, never saw). A career saved
before it takes its column and keeps its preset; a recording that predates
it replays with the level probe, since every AI actor's route over a slope
moves. `MERCS_AI_PROBE=level` (or `ground`) against the column makes a
flight Custom. See [0048](0048-ground-relief.md) section 17.
Version 38 (wave 5, stage 7's G8; kept at integration, after W13's 35,
V11's 36 and L10's 37) stores the path tasks' corrections,
`Rules::path_repairs`, **corrected** in both columns, so it has no row
above: a `rotate` segment climbing more than the divisor pitched by `atan2`
(spa2's carrier, not a number in both builds), the fly-on departure measured
in the runtime frame (it flew spa2's JumpShip off its harpoons), and spa2's
three cages letting go of their Merc Mechs as they rise (the drop period
frame steps gave and a one-tick step never does). The owner's words, under
stage 6's Q11: "if the recovery turns up that we aren't doing anything
wrong, we will still need to fix these issues as they are bugs regardless".
The carrier's colliders, the fly-on objects and the dropped Mechs move, so a
career saved before it takes the column and keeps its preset, and a
recording that predates it replays as before. `MERCS_PATH_REPAIRS=before`
makes a flight Custom. See ADR 0060.
Version 39 (wave 5, stage 7's D6; numbered at integration, after G8's 38)
stores **the original's
difficulty**, `Rules::difficulty`: 0 EASY, 1 MEDIUM, 2 HARD (the original's
`mw2dif.cfg` byte `+5`), 3 none (this project before it). It is **MEDIUM in
both columns**, so it has no row above, and **it is not part of a preset's
identity**: `Rules::preset` compares everything else, and choosing a preset
keeps the level, so Classic at HARD is still Classic. At MEDIUM the player's
front and rear armour is x4, friendly actors' x3 and everyone else's x3
(EASY x4/x3/x1, HARD x4 for all), structure never, the player's heat
dissipation x1.4/x1.0/x0.9, and EASY clears every AI actor's pilot record:
the owner's option 1 after the stage 7 research ("medium as the default,
old Enhanced careers' 2.0 becoming 1.0, and the setting per career. is fine
with me."). The same version sets **Enhanced's durability scale to 1.0**,
the row above. A career saved before it takes MEDIUM; an Enhanced career
that stored 2.0 takes 1.0 with it, a correction (`save::take_corrections`),
so armour never stacks to x6; a Custom career keeps the factor it stored. A
recording that predates it replays with no multiplier and its own stored
durability. The level is kept per career, where the original keeps one
global file. `MERCS_DIFFICULTY=easy|medium|hard` (or `none`) sets it; the
Gameplay page's EASY / MEDIUM / HARD segment is the career's level, or a new
career's with none open. See [0061](0061-the-original-s-difficulty.md).
Version 43 (wave 5, stage 8's G9; a placeholder, D7, B12 and V12 holding 40
to 42) stores two bytes, **the same in both columns**, so neither has a row
above. `Rules::actor_gravity`, **the map's**: every AI actor runs on its
map's gravity and climb divisor, as both builds give every actor (16-bit
`0x10038545`, 8-bit `0x10028EEB`), where this project's assembly had left
every AI actor on the compiled 1.0 since August; it reaches every AI actor
on the 47 maps whose multiplier is not 1.0, and it brings spa2's fighters to
the fight at their own 21.98 units a tick instead of 6.59 (the owner's Q20
of stage 7: "The last two aerotech fighters also take a very long time to
get to the fight"). `Rules::spa2_repairs`, **corrected**: a Merc Mech
spa2's cage let go is shown to the player once it lands (bit `0x0800`
cleared, which neither build ever does: his "Show them once they land" and
"Yes, classic gets the merc mechs on radar as well"), and spa2's carrier
leaves level (its steep climb's sine clamped to one, the 8-bit build's own
`asin`, which the authored 90 cancels) at its own cruise speed (his "a very
strange angle and then flying
off at an impossible speed"). A career saved before it takes the column and
keeps its preset; a recording that predates it replays as flown, since
every AI actor on such a map moves. `MERCS_ACTOR_GRAVITY=standard` and
`MERCS_SPA2_REPAIRS=before` make a flight Custom. See
[0065](0065-spa2s-drop-finished-and-the-ai-on-its-map-s-gravity.md).
Version 46 (wave 5, stage 8's G10; a placeholder, W14 and P10 holding 44
and 45, which append nothing in G10's branch) stores **what a spawn above
its ground does**, `Rules::spawn_drop`: **set down on its support** before
its first update, every ground actor and the player, in both columns, so it
has no row above (the owner's note 1 of stage 7: "On gra1scn1 all enemy
mechs and vehicles fall out of the sky at mission start, about 300 m up. Is
this a bug? we should fix this either way, and for any other missions that
exhibit this behaviour also"; the coordinator's call, a correction in both
presets, to be confirmed by him). Both builds' placement writes the
marker's height and asks for no ground (16-bit `0x10040733` into
`0x1002A44B`, 8-bit `0x1002E5C0` into `0x1001DFE0`), and Titanium raised
gra1's, gra2's, gra4's, iva3's and mou1's enemy markers 200 to 300 m, so
the original drops 148 actors and players more than 3 m in 63 scenes; each
now stands where its fall would have landed it. A career saved before it
takes the column and keeps its preset; a recording that predates it replays
with the drop. `MERCS_SPAWN_DROP=fall` makes a flight Custom. See
[0067](0067-spawns-set-on-their-ground.md).
Version 49 (wave 5, stage 9's G11; a placeholder; 47 and 48 append
nothing: D8 took no `RULE`, and R10's 47 became 50) stores **which actors the
manoeuvre selection's jump gate asks about**, `Rules::manoeuvre_gate`: **a
Mech alone** in both columns, so it has no row above, as both builds' one
class test gates the forced unstick and the gate behind it (16-bit
`0x10062B46`, 8-bit `0x10049193`), where this project asked the gate of
every class and so sent an aircraft attacking a static object into
manoeuvre 0 and its unstick (the owner's Q10 of stage 8, spa2's fighters
circling the station and ramming each other to death: "yes"). A career
saved before it takes the column and keeps its preset; a recording that
predates it replays with every class asked. `MERCS_MANOEUVRE_GATE=every`
makes a flight Custom. See
[0070](0070-spa2s-fighters-as-aircraft-and-buz1s-dropship-unseen-until-it-moves.md).
Version 51 (wave 5, stage 9's B13; its placeholder 50, renumbered at the
pick after R10's 50) **appends nothing**: it moves
**Enhanced's Mech models to the remade** wherever a chassis has a package,
the archive's elsewhere (`MechModels::Remade`, which already fell back per
chassis), so a player without the review launcher flies them (the owner's
Q13 of stage 8: "yes"); Classic's stays the archive's. Version 9's byte
keeps its two values, as version 22 moved Classic's column and appended
nothing. **A career on Enhanced's column moves with it** (B14, the owner's
Q22 of stage 9: "yes"; B13 had kept what it stored): a career saved at 9
to 50 whose presentation is Enhanced's in every setting but the archive's
Mechs, Enhanced's column then, loads with the remade and reads as Enhanced
(`save::take_corrections`, the presentation answering for itself, its
rules not entering). A presentation Custom when saved, a Classic one, and
anything saved at 51 or later keep what they stored; one saved before 9
stored nothing and takes its preset's column. A recording made before
version 9 replays with the archive's Mechs, which every column drew then;
a later one keeps what it stored. `MERCS_MECHS` still decides a flight
where it is set. See
[0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md)
and [0083](0083-older-enhanced-careers-take-the-remade-mechs-and-packages-beside-the-exe.md)
(placeholders).
Version 52 (wave 5, stage 10's G12; a placeholder) stores **whether the
mission tables' repairs apply**, `Rules::objective_repairs`: **repaired** in
both columns, so it has no row above, a correction of both builds (the
owner's note on mcc1scn1 in stage 9: the mission not ending with both
primary objectives done when the optional meeting at Nav Alpha was not
made, and "So classic needs the fix too."). Both builds hold the end on
every record authored mandatory (the requirement byte `== 'M'`, 16-bit
`0x1003FF49`, 8-bit `0x1002E108`), and mcc1's "Rendezvous with Rebel Mech
at Nav Beta" is mandatory and shown only after the optional meeting; the
repair takes it as optional (`mercs_sim::objective_repairs::REPAIRS`, that
record alone). A career saved before it takes the column and keeps its
preset; a recording that predates it replays with the tables as authored,
since its mission may end where it did not. `MERCS_OBJECTIVE_REPAIRS=authored`
makes a flight Custom. See
[0078](0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md)
(a placeholder).
Version 54 (wave 5, stage 10's R11; a placeholder; 53 appends nothing)
stores two bytes, **each the same in both columns** since R11's follow-up
moved Classic's column of the first (a column change, no byte), so neither
has a row of its own above. **Where an actor authored inside a building
starts**,
`Rules::spawn_placement`: **beside the building**, at the nearest clear spot
facing as authored, where both builds' placement tests no collider (16-bit
`0x1002A44B`, 8-bit `0x1001DFE0`) and the first step's swept query pushes it
out through a wall; five actors in four scenes (bet2's Jenner, bet3's and
bet5's Panther, bet4's Armored Scout and SRM Carrier), none authored to wait
hidden (the owner's Q10 of stage 9, "Start beside them under enhanced.",
then "lets fix it for classic too as it does sound like a bug to me").
**Which side of a new obstacle the recovered avoidance pass turns to**,
`Rules::obstacle_side`: **the clear side**, a correction of both builds'
turn toward the obstacle's centre (16-bit `0x10064A18`, 8-bit `0x1004A860`;
his Q11, "we'll treat this as a bug fix for Classic as well"), chosen as
R10's rule chooses it at the recovered probe's length; Enhanced's round
steering takes the clear side itself. A career saved before it takes both
and keeps its preset; a recording that predates it replays with the
authored start and the centre's side. `MERCS_SPAWN_PLACEMENT=authored` and
`MERCS_AI_SIDE=centre` make a flight Custom. See
[0080](0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md)
(a placeholder).

Version 50 (wave 5, stage 9's R10; its placeholder 47, renumbered at the
pick after G11's 49) stores **how an AI actor
steers round an obstacle**, `Rules::ai_steering`: **the recovered pass** in
Classic's column, both builds' (`0x100643E1`, 8-bit `0x1004A330`), and
**round it at speed** in Enhanced's (the owner's Q12 of stage 7: "Dead-Eye
still slows down and struggles a bit at the lip that had him stuck
previously. Navigating around it while maintaining full speed would be much
better"; his Q21: "the hostile vehicles within the city are terrible at
navigating around the buildings currently"). Under it the recovered pass
runs with its probes cast the actor's collision radius further, a new
obstacle's side the clear diagonal (else away from its centre), the crawl
only where the straight probe meets the obstacle within the actor's turning
radius, the course held where a hand-back's line to the goal is still
blocked, and L10's ground-following ray also where the level cast met
nothing. A career saved before it takes its column and keeps its preset; a
recording that predates it replays with the recovered pass, since every AI
actor that meets an obstacle steers differently. `MERCS_AI_STEERING=recovered`
(or `round`) against the column makes a flight Custom. See
[0068](0068-the-ai-steers-round-an-obstacle-at-its-speed.md) (a
placeholder).

Version 55 (wave 5, stage 10's W15; its placeholder 53, renumbered at the
pick after G12's 52 and R11's 54; 53 appends nothing) stores **what the world's collision
takes**, `Rules::world_collision`: **both builds'** in both columns, so it
has no row above: a destroyed static is gone from the swept query and the
support, as both builds' removal deletes its node from the lists they walk
(16-bit `0x1005F301`, 8-bit `0x10046630`), and a polygon holds an actor up
only where its plane faces up, as both builds' support descent takes a face
(16-bit `0x1001AED5`, 8-bit `0x1001321D`). The owner's notes to stage 9's
Q19 ("destroyed wall sections of the base on mcc1scn1 continue to block the
player (and other mechs) from traversing even once they are gone") and Q18
(spa3's cave walls pushed through, and an AI that "some times shifts to the
platform above the cave"), both presets ("So classic needs the fix too.").
A career saved before it takes the column and keeps its preset; a
recording that predates it replays with a destroyed static still swept and
stood on and an overhang stood on. `MERCS_WORLD_COLLISION=before` makes a
flight Custom. See
[0079](0079-a-destroyed-static-is-gone-and-a-polygon-is-stood-on-from-above.md)
(a placeholder).
Version 56 (wave 5, stage 10's R11 follow-up; a placeholder, appended after
W15's 55) stores **whether the recovered avoidance pass holds its course
while its goal is behind the obstacle**, `Rules::ai_hold`: **held** in both
columns, so it has no row of its own above (the AI steering row's Classic
column names it): R10's item 4 taken into the recovered pass, where both
builds hand the steering back to the pursuit as soon as the way ahead
clears with the obstacle still cached (the owner on R11's numbers: "Lets
see how classic goes with R10's 'hold the course while the goal is
blocked' as well. ideally we want to resolve most of the poor behaviour if
we can."); the crawl stays the recovered one, and R10's probe past the
actor's size was measured and left out. Enhanced's round steering holds its
course itself. A career saved before it takes the column and keeps its
preset; a recording that predates it replays with the hand-back.
`MERCS_AI_HOLD=handed` makes a flight Custom. See
[0080](0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md)
section 4 (a placeholder).
Version 57 (wave 5, stage 10's R11 second follow-up; a placeholder,
appended after 56's) stores **how far the recovered avoidance pass's probes
reach**, `Rules::ai_reach`: **past a ground actor's size where its probe is
short of it**, in both columns, so it has no row of its own above (the AI
steering row's Classic column names it): R10's item 1 for an actor whose
collision radius reaches the probe the pass casts (bet4's Armored Scout and
its chassis elsewhere, nine actors in four scenes), every other actor's
probe the recovered one, where both builds cast every probe from the actor's
centre (the owner: "if it's proving to give a better result then yes").
Enhanced's column holds the same; its round steering reaches past every
actor's size itself. A career saved before it takes the column and keeps
its preset; a recording that predates it replays with every probe from the
centre. `MERCS_AI_REACH=centre` makes a flight Custom. See
[0080](0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md)
section 5 (a placeholder).
Version 59 (wave 5, stage 11's D9; a placeholder, appended after 57's; 58
appends nothing here) stores **what a splash does
with its record's heat**, `Rules::splash_heat`: **unread** in both
columns, so it has no row of its own above: both builds' sweep adds a
splash's heat to the struck Mech's `+0xDC8`, which nothing reads, so the
persistent fire a flamer's or an inferno's shot sets heats nobody and a
flamer heats its target by its projectiles' 3 each, once (the owner's
flamer note of 2026-10-22). This project delivered it to the struck Mech's
heat, 14.1 over each fire's life, so one trigger pull of a flamer heated
its target by about 143 rather than 30. A career saved before it takes the
column and keeps its preset; a recording that predates it replays with the
heat delivered. `MERCS_SPLASH_HEAT=delivered` makes a flight Custom. See
[0085](0085-a-splash-s-heat-reaches-no-mech.md) (a placeholder).
Version 60 (wave 5, stage 11's R12; a placeholder, appended after D9's 59;
58 appends nothing here) stores **which starts
the first step moves clear**, `Rules::spawn_clear`: **any geometry** in both
columns, so it has no row of its own above: a start under a polygon surface
it is behind, more than the support's band over its feet, is put at the
nearest spot clear of every collider, on its ground, facing as authored,
where both builds' placement tests nothing (16-bit `0x1002A44B`, 8-bit
`0x1001DFE0`) and Titanium's marker stands sig3's player 13.1 m inside a
hill (the owner's Q4 of stage 10, "Yes, classic too."; seven AI actors
elsewhere; a hollow it can stand in, gra3's shipwreck, is left); and a start leaving a building's box stands out in the middle
of the road in front of the face it leaves by, at most 30 m out (his Q15,
bet3's Panther "out on a main road"). R11's rule, a box alone and a metre
beside it, is the other value. A career saved before it takes the column
and keeps its preset; a recording that predates it replays with R11's rule.
`MERCS_SPAWN_PLACEMENT=beside` makes a flight Custom. See
[0086](0086-a-start-inside-any-geometry-begins-clear-of-it-out-in-the-road.md)
(a placeholder).
Version 61 (wave 5, stage 11's G13; a placeholder, appended after R12's
60; 58 appends nothing here) stores **how a mission record that bound no
target is answered**,
`Rules::unbound_targets`: **corrected** in both columns, so it has no row
above: answered on its first evaluation, success for every kind, as both
builds' evaluator does with a bound count of zero (its target flag starts
at 1 and no per-target loop runs; 16-bit `0x1004154A`, 8-bit
`0x1002F230`), **but a protect**, which both builds fail there and which
here waits as one with nothing lost (the owner: "probably a safe bet that
optional objectives shouldn't be failing at tick 1"), and with mcc7's two
POW Barracks protects bound to the camp's three barracks, as the 8-bit
archive binds them. This project kept
such a record pending for good. The owner's Q8 and Q15 of stage 10
(spa3scn1 and bet3scn1 never ending with their hostiles dead), both
presets. Values: 0 pending, 1 both builds', 2 corrected. A career saved
before it takes the column and keeps its preset; a recording that predates
it replays with the record kept pending. `MERCS_UNBOUND_TARGETS=pending`
or `recovered` makes a flight Custom. See
[0084](0084-a-record-that-bound-nothing-is-answered-spa3-and-bet3-end.md)
(a placeholder).
Version 62 (wave 5, stage 11's R12 follow-up; a placeholder, appended
after G13's 61) stores **where an AI jump may carry
the actor**, `Rules::jump_landing`: **not into a gap it cannot turn in**
in both columns, so it has no row of its own above: a directional jet
whose push would drop the actor at a building's foot in a corridor
narrower than its diameter and a metre each side is not latched, where
both builds' jump arms push it wherever the jet points (manoeuvre 5's
`0x10064D0F`; the owner on bet3's Panther, "Yes, I think that makes sense
also."). A career saved before it takes the column and keeps its preset; a
recording that predates it replays with the push anywhere.
`MERCS_AI_JUMP=anywhere` makes a flight Custom. See
[0086](0086-a-start-inside-any-geometry-begins-clear-of-it-out-in-the-road.md)
section 8 (a placeholder).
Version 63 (wave 5, stage 11's R13; a placeholder, three bytes appended
after R12's 62; 61 is G13's) stores **the
flying craft**, each the same in both columns, so none has a row of its own
above (the owner's Q4 and Q5 of stage 10, and "Yes, classic too"):
`Rules::craft_climb`, **at its rate**: a class 8 craft's height moves toward
what its controller aims at no faster than its full speed at the
controller's ten degrees, where both builds clamp the step at 300 units an
update, which this project took per tick (27 m in 50 ms, the fighters'
jumps); `Rules::craft_patrol`, **the aerodynes too** (`2`): a fighter
waiting in the air flies 200 m round where it stood until it is sent, and so
does a DropShip shaped for atmospheric flight (`DROPA`, `DROPZ`) on a circle
sized for its speed where the ground under it is clear, where both builds
leave each standing still (`1` is the fighters alone, `0` both builds');
`Rules::craft_course`, **prompt**: a flying craft re-probes
its way at the player's cadence, 10 ticks, where both builds' 90 (or 181)
let a DropShip at 74 m/s swing 40 degrees past its clear heading at every
refresh (sig3's and sig4's weave). A career saved before it takes the column
and keeps its preset; a recording that predates it replays under the three
rules before. `MERCS_CRAFT_CLIMB=update`, `MERCS_CRAFT_PATROL=held` (or
`fighters`) and `MERCS_CRAFT_COURSE=cached` each make a flight Custom. See
[0087](0087-the-flying-craft-climb-at-their-rate-circle-while-they-wait-and-fly-their-course.md)
(a placeholder).

Version 64 (wave 5, stage 11's R14; a placeholder, one byte appended
after R13's 63) stores **which frame a formation slot is turned in**,
`Rules::formation_frame`, **the scene's** in both columns, so it has no
row above (the owner, told of the misread: "I agree. Lets fix it now as
it's own lane before the flight build."): the slot is taken into the
scene's frame with its marker (its `X` negated, its heading `s` to
`180 - s`), so every formation member stands at its authored side and
faces its authored heading, where both builds put it. Since `3383afee`
(2026-09-12) the marker went into the scene's frame and the slot did not:
137 members in 51 scenes stood mirrored across their group's facing, 142
faced otherwise, and every campaign wingman sat in a mirrored seat
(gra3's DL Flashman 1,200 m east, outside the wreck's other half it
stands in). A correction of this project's misread, in both presets. A
career saved before it takes the column and keeps its preset; a recording
that predates it replays with every slot unconverted.
`MERCS_FORMATION_FRAME=before` makes a flight Custom. See
[0091](0091-every-formation-member-at-its-authored-side-and-heading.md)
(a placeholder).

Version 65 (wave 5, stage 12's D10; a placeholder, one byte appended
after R14's 64) stores **how high a flamer may bring a struck Mech's
heat**, `Rules::flamer_heat_cap`: **90** in both columns, so it has no row
above (the owner's Q1 of stage 11: "we should set a maximum cap of 90 for
how high a flamer is able to bring another mech's heat. if the mech being
hit is at or above a heat level of 90, no additional heat may be added by
the flamer", and "Yes, classic too for the flamer's 90 cap."): a flamer's
projectile adds its 3 only up to 90 on the heat the cockpit shows (the
internal heat itself), and none at or above it, whoever fired it and
whoever it strikes, where both builds add it whole at any heat. A
departure from both builds, in both presets. The byte is 0 for uncapped
and otherwise the cap in whole heat. A career saved before it takes the
column and keeps its preset; a recording that predates it replays
uncapped. `MERCS_FLAMER_HEAT_CAP=off` (or a cap from 1 to 255) makes a
flight Custom. **The same byte covers the PPCs since D10b** (the owner:
"Yes, cap them at 90 if so also. The nuke, no"; the rule was not yet
flown, so no new version): a PPC bolt's 3.5 is held to 90 the same way,
the nuke's 50 stays whole, and `MERCS_TARGET_HEAT_CAP` is the lever's name
that says so. See
[0092](0092-a-flamer-brings-a-mech-s-heat-no-higher-than-90.md) (a
placeholder).

Version 66 (wave 5, stage 12's R15; a placeholder, above D10's 65) gives
**62's byte a third value**, 2:
`Rules::jump_landing` **by the cheap test** in both columns (the owner's
Q7 of stage 11: "A cheaper version is preferable. The math can be crude,
as long as it gets the job done"): each jet's landing read off a straight
line, its speed and heading, and the gap there by the forecast's probes;
1 stays R12's three-second forecast, so a recording at 62 to 65 replays
exact, and a career saved before 66 that stored the forecast (both
columns' then) takes the probe. It appends **two bytes** after D10's 65,
each the same in both columns, so neither has a row above (his Q6c,
bet2's friendly tank, and "Both."): `Rules::tank_drive`, **fighting**:
bet2's tank takes a go-direct order as it comes, its saved excursion
cleared, where both builds' record change (`0x1000AE8F`) leaves it in the
fight it turned to until it is out of it, and on its way its turret
(turning all the way round) fires at its attacker, where both builds hold
fire in go-direct (R15s; the byte is 0 held, 1 ordered and silent, R15's,
2 fighting); and `Rules::tank_armour`, **its rear as its front, four
times** (R15s; R15's first build doubled it, R15r's took it twenty times):
every section's rear armour set to its front's and both four times, where
both builds give it its own (Classic too, as he confirmed). The byte is 0
its own, 1 doubled, 3 to 127 that many times, 128 + k its rear as its
front k times; 2 and 128 are no value. Four is one step above the least
that let a pilot at his pace reach it and complete its secondary
objective in both presets (3). A career saved before
it takes the columns and keeps its preset; a recording that predates it
replays with the tank held and on its own armour.
`MERCS_AI_JUMP=exact` (or `anywhere`), `MERCS_TANK_DRIVE=held` and
`MERCS_TANK_ARMOUR=authored` each make a flight Custom. See
[0093](0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md) (a
placeholder).

Version 67 (wave 5, stage 12's R16; a placeholder, two bytes appended
after R15's 66) stores two departures, each the same in both
columns, so neither has a row of its own above (the owner on lut4's
ravine: "Yes, I'm quite sure that they should", and on wol1's helicopter:
"I think that they should, but only if they're not already engaging the
player", Classic too): `Rules::held_wake`, **sighted**: lut4scn1's ravine
group (a Timber Wolf and two Hellbringers) is held as a `0x400` hold,
waking when a hostile comes inside its 400 m, where both builds hold it as
`0x800`, which only its 100-second record or an attack wakes; and
`Rules::craft_defence`, **engaged**: each of wol1scn1's defenders that is
not engaging sights the rescue helicopter inside its own sighting range
(400 m at Nav Alpha, 500 m at Beta and Gamma) and goes after it, letting
it go outside that range, where both builds send only Nav Alpha's pair,
by the table's order, once the player is within 500 m of them. R16r
widens both values in place, on the owner's answers ("2. Yes", and "the
helicopter should be a low priority target"): the held wake covers lut4's
two other dormant groups and lut2's and lut5's timed holds too, and a
defender sights the helicopter only while no hostile is inside its range
and turns from it on one that comes inside; no new byte or value. A career
saved before it takes the column and keeps its preset; a recording that
predates it replays under both builds' rules. `MERCS_HELD_WAKE=authored`
and `MERCS_CRAFT_DEFENCE=authored` each make a flight Custom. See
[0095](0095-lut4s-ravine-group-wakes-on-sight-wol1s-defenders-engage-the-helicopter.md)
(a placeholder).

Version 68 (wave 5, stage 12's G15r; a placeholder, one byte appended
after R16's 67) stores **whether the mission tables' dependency
repairs apply**, `Rules::dependency_repairs`: **corrected** in both
columns, so it has no row above, a correction of both builds' table (the
owner of gra3scn1's bribe: "if returning to the dropship at nav alpha
without destroying the two DC mechs doesn't successfully end the mission
(with an alternative outcome) that seems like either something we haven't
recovered properly, or an oversight on the developers part, in which case
we may need to author it anyway", then "Yes, fix the hole."). Both builds'
gra3 table ends nothing when a deserter reaches Nav Alpha with the
Draconis Mechs alive; the repair has group 0's record 10 ("Destroy
Draconis Support", a reach of Nav Alpha) wait on record 4 (the turn back)
in place of the two Draconis deaths, so record 11 fails the group there
(outcome 3, the bribe's debrief and award B), and appends a record 20 that
fails record 10 once the ship is cleared, so a deserter who clears it
after all still wins (`mercs_sim::objective_repairs::REWIRES`, that row
alone). The byte is 0 for the tables as authored and 1 corrected. A career
saved before it takes the column and keeps its preset; a recording that
predates it replays with the tables as authored, since its mission may
end where it did not. `MERCS_DEPENDENCY_REPAIRS=authored` makes a flight
Custom. See
[0094](0094-a-missions-end-written-down-and-its-verdict-shown-gra3s-two-endings-read.md)
(a placeholder), *gra3's bribe taken at the DropShip*.

Version 69 (wave 5, stage 12's R17; a placeholder, one byte appended
after G15r's 68) stores **how fast spa3's actors move**,
`Rules::spa3_pace`: **the ground maps' pace** in both columns, so it has
no row above (the owner's Q2 of stage 11: "a rule
change exception for both enhanced and classic modes on that particular
map"). Both builds divide every actor's movement by the map's gravity at
spawn, so on the three stations (0.3 g) everything walks, runs and jets
3.33 times as fast as on a 1 g map, this project with them; on spa3scn1
alone every actor's movement is divided by 1.0 g instead, so it moves at
0.3 of both builds' speed (the Catapult 40 to 12 m/s), its fall and a
jump's rise still the station's 0.3 g. A departure from both builds, in
both presets; spa1 and spa2 keep both builds' pace. The byte is 0 for
both builds', 1 for the ground's and 2 to 99 for that share of both
builds' speed in hundredths (a lever's trial). A career saved before it
takes the column and keeps its preset; a recording that predates it
replays at both builds' pace. `MERCS_SPA3_PACE=original` (or a share)
makes a flight Custom. See
[0097](0097-spa3s-cave-at-the-ground-maps-pace.md) (a placeholder).

Version 70 (wave 5, stage 12's R18; a placeholder, its byte after R17's
69) gives
**63's patrol byte a fourth value**, 3: `Rules::craft_patrol` **the clear
ring** in both columns (the owner, of the DropShips' clearance check for
the fighters: "ensuring that they fly above the standing height of the
dropshop on the map? if that's what you mean then yes"): a waiting fighter
circles only where it stands its own size over the ground and scenery in
its band under its whole circle, climbing straight up to it first, where
R13's rule circled it from the ground and through dow2's crashed
DropShip; 2 stays
R13's aerodynes, so a recording at 63 to 69 replays exact, and a career
saved before 70 that stored 2, both columns' then, takes 3. It appends
**one byte** after R17's 69, the same in both columns, so it has no row
above (his Q8 of stage 11): `Rules::craft_trail`, **the engines**: a class
8 craft's smoke leaves from the model's own `(0, 0, -1000)`, behind its
root, as both builds carry it through the model node's matrix, where this
project read the model as facing `-Z` and shed it at the nose. Not drawing
alone: the shed draws from the random stream within the viewer's reach. A
career saved before it takes the column and keeps its preset; a recording
that predates it replays with the smoke at the nose.
`MERCS_CRAFT_TRAIL=nose` and `MERCS_CRAFT_PATROL=aerodynes` (or `held`,
`fighters`) each make a flight Custom. See
[0098](0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md)
(a placeholder).

Version 71 (wave 5, stage 12's R19; a placeholder, one byte appended
after R18's 70) stores **when the player
counts as attacking an actor**, `Rules::player_attack`, **both builds'** in
both columns, so it has no row above (the owner, told both builds count it
when his shot hits a Mech or he touches it: "Yes."): the actor his shot
last struck, or the opposing actor he last touched, until another or his
own death, which is what the reactive acquisition turns an asleep or busy
actor on him by (16-bit `0x1000B392` from `0x10011638` and `0x100084CE`,
8-bit `0x100079F0`). This project stood in with what lay under his reticle
on a tick he fired, for that tick. A recovery in both presets. The byte is
0 the stand-in, 1 both builds'; under 1 (R19r) entering `flee` also writes
the actor's order flags to 1, as both builds' entry and withdrawal do, so a
fleeing actor is not turned back on its attacker. A career saved before
it takes the column and keeps its preset; a recording that predates it replays with the
stand-in. `MERCS_PLAYER_ATTACK=aimed` makes a flight Custom. See
[0099](0099-the-player-attacks-what-his-shot-strikes-or-he-touches.md) (a
placeholder).

Version 72 (wave 5, stage 13's R15t; a placeholder, one byte appended
after R19's 71) stores **whether bet2's three LBTs may withdraw into
flee**, `Rules::lbt_flee`, **never** in both columns, so it has no row
above (the owner's Q3 and 3b of stage 12: "We need these three hostiles to
not flee under any cirumstances, else they botch the mission."). No `AIT`
table enters `flee` in either archive; both builds' one way there for these
LBTs is the withdrawal on the manoeuvre dispatch's tail, drawn once an
actor has weapons and none of them can fire (16-bit `0x1006263C`, 8-bit
`0x10048E8F`), which for a vehicle always asks the withdrawal. Under never
bet2scn1's group 2 does not draw it and stays in its fight, disarmed. A
departure from both builds, in both presets, on bet2 alone. The byte is 0
the authored withdrawal, 1 never. A career saved before it takes the column
and keeps its preset; a recording that predates it replays with the
withdrawal. `MERCS_LBT_FLEE=authored` makes a flight Custom. See
[0093](0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md) section 8 (a
placeholder).

Version 73 (wave 5, stage 13's R18b; a placeholder, appending nothing
after R15t's 72) gives **63's patrol byte a fifth value**, 4:
`Rules::craft_patrol` **the climb out** in both columns (the owner's Q15 of
stage 12, of the fighters' straight lift-off: "they should probably climb
out as they're not VTOL designs"): a waiting fighter keeps 70's clear ring
and floor but climbs out along its ring at its climb rate, straight up first
only as far as that climb needs to clear what is under it, and a craft a path
task holds over its ring (big1's DropShip over fighter 5) raises its floor
over that craft. 3 stays R18's straight climb, so a recording at 70 to 72
replays exact, and a career saved before 73 that stored 3, both columns'
then, takes 4 (one saved before 70 on 2 takes 3, then 4).
`MERCS_CRAFT_PATROL=clear` (or `aerodynes`, `held`, `fighters`) makes a
flight Custom. See
[0098](0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md),
section 3 (a placeholder).

Version 74 (wave 5, stage 13's R17b; a placeholder, one byte appended
after R15t's 72, R18b's 73 appending none) stores **how a debris
mover throws and falls**, `Rules::debris_gravity`, **the map's gravity**
in both columns, so it has no row above (the owner's Q14b of stage 12,
told both builds throw a card 1/g as fast and let it fall at the map's
gravity: "Follow both originals."): each velocity draw over `1024 ×` the
map's multiplier (16-bit `0x10014C12`, 8-bit `0x1000EB66`), the fall the
map's gravity stamped into the mover (16-bit `0x10014BCA`, 8-bit
`0x1000EB03`), and a card's mover carrying it hidden past its slot's
1,810 ticks, as both builds never free it there. This project threw and
dropped every card as at 1 g and dropped its mover with its slot. A
correction in both presets, on the 47 scenes not at multiplier one. Not
drawing alone: the movers draw from the simulation's stream. The byte is 0
the 1 g throw, 1 the map's. A career saved before it takes the column and
keeps its preset; a recording that predates it replays with the 1 g
throw. `MERCS_DEBRIS_GRAVITY=one` makes a flight Custom. See
[0101](0101-debris-thrown-and-falling-at-the-map-s-gravity.md) (a
placeholder).

Version 75 (wave 5, stage 13's R15u; a placeholder; after R18b's 73,
which appends nothing, and R17b's 74, one byte) appends nothing: **66's
tank drive byte takes a fourth value, 3, the armed drive**,
`TankDrive::Armed`, in both columns (the owner on
bet2's tank: "It has a turret, so it should be aiming that at the
hostiles and fighting back while moving in the player's direction"). The
fighting drive's turret (2, R15s) has fired nothing on its way since R19r's
flee (71) holds a disarmed LBT in flee: the tank's fight spends all 20 of
its AC10's rounds by about 18 s and its small laser does not reach the LBTs
trailing it. Under 3 each go-direct order fills its bins back to the
rounds it was built with as it breaks off; its fight is untouched. A
departure from both builds, in both presets, on bet2 alone. A career saved
before it that stored 2, both columns' then, takes 3 and keeps its preset;
a recording made at 66 to 74 replays the 2 it stored.
`MERCS_TANK_DRIVE=fighting` makes a flight Custom. The same version
counts the tank's rear-as-front armour in quarters (the owner: "test it at
1.5x armour perhaps"): 66's armour byte keeps `128 + k`, k whole times,
for k 1 to 31 at every version, and its 160 to 255, whole factors 32 to
127 before 75, are `159 + q` from it, q quarters (x0.25 to x24); and its
drive byte's 4 to 6 are a rationed refill (a quarter, half or three
quarters of its built rounds), in no column, `MERCS_TANK_DRIVE=armed:<f>`.
Both columns keep four times armed. See
[0093](0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md) sections 9
and 9b (a placeholder).

Version 76 (wave 5, stage 13's R18d; a placeholder, appending nothing
after R15u's 75, which appends nothing either) gives
**60's spawn clear byte a third value**, 2: `Rules::spawn_clear` **the
fighters' start clear** in both columns (the owner on R18c's moves for
big1's fighter 4, which both originals start inside the plant building
`S_BNUCBA`: "option B is fine as long as the craft has enough clearance
between the buildings to take off cleanly without hitting anything. If
furhter repositioning is required to achieve that outcome, do it."): R12's
starts clear, and a fighter that starts inside a box or under a surface on
the nearest ground from which its whole take-off is clean
(`mercs_sim::fighter_start`). A departure in both presets. 1 stays R12's
rule with the fighters as authored, so a recording at 60 to 75 replays
exact, and a career saved before 76 that stored 1, both columns' then,
takes 2. `MERCS_FIGHTER_START=authored` (or `MERCS_SPAWN_PLACEMENT=clear`)
makes a flight Custom. See
[0098](0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md),
section 4 (a placeholder).
Version 77 (wave 5, stage 13's R19s; a placeholder, one byte appended
after R17b's 74, R15u's 75 and R18d's 76 appending nothing) stores
**whether the state entry makes both builds' two other writes of the order
flags**, `Rules::entry_flags`, **both builds'** in both columns, so it has
no row above (the owner, asked whether to build the two writes R19r left
out: "Yes, build those too as a recovery."). Both builds' state change
writes the flags whole to 1 on entering state 11 (16-bit `0x1000A78E`,
8-bit `0x10007130`), as `flee`'s entry does under 71, so a lancemate the
player orders to shut down holds `0x13` and stays deaf to the reactive
acquisition until ordered again; and it trims a member of the player's
group to the flags' low two bits on entering any state but `attack`
(16-bit `0x1000A642`, 8-bit `0x1000704C`), bits no reader in this project
reads. This project made neither write. A recovery in both presets. The
byte is 0 neither, 1 both. A career saved before it takes the column and
keeps its preset; a recording that predates it replays with neither.
`MERCS_ENTRY_FLAGS=before` makes a flight Custom. See
[0099](0099-the-player-attacks-what-his-shot-strikes-or-he-touches.md),
section 6 (a placeholder amendment).

Version 78 (wave 5, stage 13's R17c; a placeholder, one byte appended
after R19s's 77) stores **whether a rising debris mover bounces off the
underside of scenery**, `Rules::debris_roof`, **bouncing** in both
columns, so it has no row above (the owner, told both builds let a card
rise through spa3's cave roof, the mean card 100 m and a few over a
kilometre: "Agreed, stop cards at the roof, but do so for both enhanced
and classic, as it reads as a bug otherwise."; then "Bounce actually."). A
card, a thrown part or a wreck's piece rising into a face of the scenery
that points down is reflected off it, its velocity mirrored about the
face's normal and halved along it, nothing drawn, and falls at the map's
gravity; neither build asks what lies above a mover (the 16-bit tick's
one world query is the support, `0x100186B1`, while falling). A departure
in both presets. Not drawing alone: a bounced card lands at other ticks,
and each landing tosses the simulation's coin. The byte is 0 through, 1
bounced. A career saved before it takes the column
and keeps its preset; a recording that predates it replays with debris
rising through. `MERCS_DEBRIS_ROOF=through` makes a flight Custom. See
[0101](0101-debris-thrown-and-falling-at-the-map-s-gravity.md), section 6
(a placeholder amendment).

Version 79 (the owner's tuning of bet2's tank, 2026-10-25; nothing
appended) gives **66's tank drive byte a value 7, the split**,
`TankDrive::Split`: its fight turns on a second LBT once half its built
rounds are spent, and it takes none back on its way. **The columns part
here**, the row above: Classic half its rounds back (5) at x1.75,
Enhanced the split at x5.25, so ignored it dies at about 155 to 160 s,
alive when he arrives, never winning alone. A career saved before it that
stored both columns' armed drive at four times takes its column's,
Classic's when the career is Classic and Enhanced's otherwise; a
recording that predates it replays as flown. `MERCS_TANK_DRIVE` and
`MERCS_TANK_ARMOUR` against the column make a flight Custom. See
[0093](0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md), section 10.

Version 80 (the owner, 2026-10-25, on two Mechs bumping as both builds
do: "Classic too"; nothing appended) gives **30's pair frame byte 2 in
both columns**, `PairFrame::Origins`: every pair, two Mechs included, at
its two origins, as both builds compare them, where 30 to 79 took the
origins only for a pair with a vehicle in it. A recovery in both presets,
so it has no row above. It moves Mech pairs only at the edge of their
reach (71 of 612,080 pair tests over the corpus) and lets a toppled Mech's
sphere follow its body. A career saved before it that stored the narrow
form takes the full one and keeps its preset; a recording that predates it
replays as flown. `MERCS_PAIR_FRAME=vehicles` or `positions` makes a
flight Custom. See [0041](0041-flying-craft-give-way-to-the-ground.md)'s
pair frame addendum.

Version 81 (the owner, 2026-10-26; a placeholder, one byte after 78's)
stores **how a mounted weapon class is paced**, `Rules::weapon_pace`:
**the columns part here**, Classic the records as recovered, Enhanced
retimed (the owner: "3x faster, same range" for the Gauss, "Faster under
Enhanced" for the PPC, then MechWarrior 5's tier-1 autocannon cooldowns).
Retimed, a Gauss rifle or PPC flies three times as fast over a third of
its lifetime, and an autocannon's full cycle is 0.6, 1.5, 3.0 or 4.8 s by
calibre. The byte is 0 recovered, 1 retimed. A career saved before it
takes its column's value and keeps its preset; a recording that predates
it replays recovered. `MERCS_WEAPON_PACE=recovered` makes a flight
Custom. See [0105](0105-enhanced-retimes-gauss-ppc-and-autocannons.md).

Version 82 (the owner, 2026-10-28; one byte after 81's) stores **the city
roofs' tiers**, `Rules::roof_tiers`: **the columns part here**, Classic
bare, Enhanced raised (the owner: raised blocks on the roofs of bet1, bet2
and bet4, "the player needs to be able to stand on top of the blocks").
Raised, each tier of `mercs_terrain::roofs` (`TIER_VERSION` 1) is a support
box and a boxed scenery target, joined to the building under it. The byte
is 0 bare, 1 the tiers of `TIER_VERSION` 1. A career saved before it takes
its column's value and keeps its preset; a recording that predates it
replays bare. `MERCS_ROOF_TIERS=bare` makes a flight Custom. See
[0108](0108-enhanced-raises-solid-tiers-on-city-roofs.md).

Version 84 (the multiplayer plan's phase 1, 2026-10-31; one byte after
83's, [0109](0109-enhanced-plants-a-mechs-feet.md)'s Mech gait) stores
**whose random stream the cosmetic draws take**, `Rules::cosmetic_draws`:
**the simulation's in both columns**, the original's draws, so it has no
row above. Only a net game takes the presentation's
(`mercs_session::net_game::MatchSettings::ruleset`); no preset, option or
lever sets it. Under the presentation's, the trail clouds (a missile's, a
debris card's) draw from a stream of the effect pool's own, and a pool
with no viewer, a server's, places none, a tracer's included, so where a
player's camera stands no longer moves the simulation every player shares.
It is not part of a preset's identity: `Rules::preset` sets it aside as it
does the difficulty, so a net game on Enhanced's rules is Enhanced. The
byte is 0 the simulation's, 1 the presentation's. A career saved before it
and a recording that predates it take the simulation's. See
[0111](0111-the-simulations-session.md).

Version 93 (the owner, 2026-11-02; one byte after 89's; 85 to 88 and 90 to 92 being
other branches' numbers) stores **whether a slow walk-off is pushed out
from the face it left**, `Rules::walkoff_push`: **the columns part here**,
Classic the original's drop, Enhanced the push (the owner: "a small outward
push so it lands clear of the wall"). Pushed, on the update an actor walks
off an edge it takes the least outward speed, along the edge's normal, that
lands its collision radius clear of the face, and none above the speed that
already does. The byte is 0 the drop, 1 the push. A career saved before it
takes its column's value and keeps its preset; a recording that predates it
replays the drop. `MERCS_WALKOFF_PUSH=recovered` makes a flight Custom. See
[0128](0128-enhanced-pushes-a-slow-walk-off-clear-of-the-wall.md).

Version 94 (the owner, 2026-11-06, round nine; one byte after 93's, before
95's) stores **whether a missile that has passed its target lets go of
it**, `Rules::missile_let_go`: **the columns part here**, Classic both
builds' crawl, Enhanced the let-go (the owner: "a miss lets go"). Under the
let-go a guided shot whose target is more than 90 degrees off its flight
drops the lock, as a dead target's missile does in both builds, and flies
on straight at the velocity it had, unguided, until it strikes something,
the ground, or its life ends; under the crawl the seeker turns it round
and it hangs, under a unit a tick, for the rest of its life. The byte is
0 the crawl, 1 the let-go. A career saved before it takes its column's
value and keeps its preset; a recording that predates it replays the
crawl. `MERCS_MISSILE_LET_GO=crawl|let-go` makes a flight Custom against
the other column. See
[0163](0163-a-missed-missile-lets-go-enhanced.md).

Version 95 (round nine; one byte after 94's) stores **how a body hit picks
its torso**, `Rules::torso_draw`: both builds' draw off the shared stream
in both columns, so it has no row above. The byte is 0 the roll this
project salted from the tick, 1 the draw. A career saved before it takes
the draw; a recording that predates it replays the salted roll.
`MERCS_TORSO_DRAW=salted` makes a flight Custom. See
[0167](0167-a-body-hits-torso-drawn-from-the-shared-stream.md).
Its **second byte** (round nine's vehicle-muzzles; 95 was released
nowhere, so the owner's second answer took no number of its own) stores
**whether a weapon whose muzzle hangs under a thrown part fires on**,
`Rules::thrown_muzzles`: destroyed with the part in both columns (the
owner's word, 2026-11-06), so it has no row above. The byte is 0 both
builds' rule (the weapon fires on from where the part was), 1 the
destruction. A career saved before 95 takes the destruction; a recording
that predates 95 replays the weapon firing on.
`MERCS_THROWN_MUZZLES=fire` makes a flight Custom. See 0167, *A thrown
part takes the weapons whose muzzles hang under it*.

Version 98 (the owner, 2026-11-07, round eleven: "Yes."; one byte after
97's, before 99's, which landed first and held 98 as a zero-byte
placeholder) stores **which body location a weapon is mounted in**,
`Rules::mek_join`: both original builds' `MEK` join in both columns (the
last location whose critical codes hold the weapon's, a leg weapon stored
as its side torso), so it has no row above. Five of the archive's 1,370
weapon records move, and their shots leave another muzzle: the Naga
Prime's two Arrow IVs and the CPLT-C3's left one from the arm, the
ASN-101 Assassin's two small lasers from the side torso. The byte is 0 the
first location holding the code (this project before it), 1 the
original's join. A career saved before it takes the original's join and
keeps its preset; a recording that predates it replays the first match.
`MERCS_MEK_JOIN=first` makes a flight Custom. The net game carries it in
the welcome's ruleset, so the protocol stays 22. See
[0178](0178-the-originals-mek-join.md).

Version 99 (the owner, 2026-11-07, round eleven: "Yes for both Enhanced
and Classic."; one byte after 98's) stores **whether the drive feels the
slope it walks on**, `Rules::slope_pull`: gravity's pull along the
heading's slope, fought by the drive's half-second response, in both
columns, so it has no row above. Past the original's limit (7.18 degrees,
or the planet's where it sets one) a Mech's drive settles on its
throttle's command less `g * s * 90.5` uphill and more downhill, the same
for every chassis and throttle, and never past zero: 58.7 HUD kph level
against 52.9 up and 64.9 down for an Atlas on iva1scn1's ramp. The byte is
0 level (this project before it, as the 8-bit build's term rounds to zero
at every playable frame rate), 1 the pull. A career saved before it takes
the pull and keeps its preset; a recording that predates it replays level.
`MERCS_SLOPE_PULL=level` makes a flight Custom. The net game carries it in
the welcome's ruleset, so the protocol stays 22. See
[0174](0174-a-slope-pull-free-of-the-frame-rate.md).

Version 100 (the owner, 2026-11-13, round twenty-two: "Enhanced leads the
target"; one byte after 99's) stores **whether a guided missile leads its
target**, `Rules::missile_lead`: **the columns part here**, Classic both
builds' pursuit, Enhanced the lead. Under the lead every guided shot (the
player's, an AI's, another pilot's) steers at where the actor it carries
will be when it arrives: the point it steered at before (the column's
`MissileAim`) plus the actor's velocity times the missile's range over its
closing speed, refreshed each update; the seeker's pull and the let-go
are unchanged, and a target standing still is aimed at exactly as before.
Under the pursuit a locked LRM lands every missile up to about 7 m/s
across the line and none from 14.5 m/s. The byte is 0 the pursuit, 1 the
lead. A career saved before it takes its column's value and keeps its
preset; a recording that predates it replays the pursuit.
`MERCS_MISSILE_LEAD=pursuit|lead` makes a flight Custom against the other
column. The net game carries it in the welcome's ruleset, so the protocol
is unchanged. See [0199](0199-locked-lrms-against-dumbfired.md).

Version 101 (the owner, 2026-11-13, round twenty-two: "Several launchers
fired together should actually stack up correctly, not do less than their
sum in enhanced mode"; one byte after 100's) stores **whose bursts the
effect spawner's crowd counts for the splash**, `Rules::splash_crowd`:
**the columns part here**, Classic both builds' one crowd, Enhanced each
launcher's own. Both builds refuse a fourth live burst of an effect within
5 m whoever fired it, and a refused burst splashes nothing, so launchers
fired together did less than their sum. Under each launcher's own crowd a
shot's impact still goes to the original's spawner, so what is drawn, lit
and heard is the original's, and its splash is decided by the spawner's
two tests (the crowd and the index's slots) against that launcher's own
splashes alone (a launcher is the shot's source and weapon slot): every
launcher alone is unchanged to the bit and a volley splashes the sum of
its launchers. The byte is 0 the shared crowd, 1 each launcher's. A
career saved before it takes its column's value and keeps its preset; a
recording that predates it replays the shared crowd.
`MERCS_SPLASH_CROWD=shared|launcher` makes a flight Custom against the
other column. The net game carries it in the welcome's ruleset, so the
protocol is unchanged. See [0204](0204-launchers-fired-together-add-up.md).

Version 102 (the owner, 2026-11-13, round twenty-two: "Classic too", "Yes,
the campaign too" and, after the census, "Standing 26 now, moving later";
one byte after 101's) stores **how a standing box collider turned off the
world's axes is measured**, `Rules::turned_boxes`: its own frame's box in
both columns, so it has no row above. Both builds box a kind-0 or kind-1
node by its turned vertices' world box, so a piece turned off the world's
axes stops shots and holds a Mech up over the whole axis-aligned box round
it: FREB's turned bridge decks up to 29.5 m beside them, the campaign's 26
standing turned pieces in 8 scenes 1 to 15 m. Under the own frame such a
piece collides as the box along its own axes, the piece it draws, and holds
a Mech up by that box's upward faces within its world box's footprint. A
box a path task moves (the campaign's other 24) keeps its world box under
either value. The byte is 0 the world box, 1 the own frame. A career saved
before it takes the own frame and keeps its preset; a recording that
predates it replays the world box. `MERCS_TURNED_BOXES=world` makes a
flight Custom. The net game's turned boxes are its ruleset's, which carries
the byte in the welcome, so the protocol stays 24. See
[0203](0203-a-turned-box-collides-as-it-is-drawn-on-a-mercnet-map.md).

Version 103 (the owner, 2026-11-14, checklist 22: "L-B.", "S-A.", "P-B.",
"G-A.", and of the LRM 5 "Keep it."; no byte appended) gives **81's weapon
pace byte its value 3**, `WeaponPace::Ranged`, Enhanced's column: the
balance pass (96's value 2, ADR 0176) with the range pass laid over it,
record by record. Every LRM on the original's cycle with the balance pass's
heat, the LRM 15's and 10's missiles rippled as the LRM 20's; every SRM and
Streak on the original's cycle at tabletop's heat a salvo; the PPCs at the
recovered bolt. Classic keeps the records as recovered. A career saved
before it that stored the balance pass, Enhanced's column then, takes the
range pass and keeps its preset; a recording that predates it replays the
balance pass. `MERCS_WEAPON_PACE=rebalanced` makes a flight Custom. The net
game carries it in the welcome's ruleset, so the protocol stays 24. See
[0205](0205-weapons-paced-by-their-range.md).

Version 104 (the owner, 2026-11-15, round twenty-five: "Enhanced only,
RULE 104"; one byte after 102's, 103 having appended none) stores **what a
shot under the floor plane meets where no surface is within the support's
band**, `Rules::shot_ground`: **the columns part here**, Classic both
builds' plane, Enhanced the relief. Both builds' ground test asks the
banded support query under a shot below `y = 0` and, with nothing within
10 m of it, takes the plane at 0; under the relief a Mech in a basin more
than 10 m deep fires from tubes under the plane and more than 10 m over the
ground, and the shot struck the plane a tick or a few after launch. Under
the relief rule the test takes the relief's own height under the shot
there; with a surface in band, a flat relief cell or no relief, the answer
is the banded query's. Classic has no relief, so its column changes
nothing there. The byte is 0 the plane, 1 the relief. A career saved
before it takes its column's value and keeps its preset; a recording that
predates it replays the plane. `MERCS_SHOT_GROUND=plane|relief` makes a
flight Custom against the other column. The net game carries it in the
welcome's ruleset, so the protocol stays 24. See
[0210](0210-a-shot-in-a-relief-basin-meets-the-relief.md).

Version 105 (the owner's checklist 25 note of 2026-11-21 on `out4scn1`'s
"strange vertical offset state", and his "a fix that changes what a
flight's rules do is a new RULE"; one byte after 104's) stores **what an
actor's ground is where no surface is within the support's band of it**,
`Rules::actor_ground`: **the columns part here**, Classic both builds'
plane, Enhanced the relief. Both builds' physical update asks the banded
support query under an actor at its own height and, with nothing within
10 m of it, takes the plane at 0; under the relief an actor in the air
over a basin more than 9 m deep was caught standing on the plane, 9 to
15 m over the drawn ground. Under the relief rule its ground there is the
relief's own height under it, so it falls to the ground; with a surface in
band, a flat relief cell or no relief, the answer is the banded query's.
Classic has no relief, so its column changes nothing there. The byte is 0
the plane, 1 the relief. A career saved before it takes its column's value
and keeps its preset; a recording that predates it replays the plane.
`MERCS_ACTOR_GROUND=plane|relief` makes a flight Custom against the other
column. The net game carries it in the welcome's ruleset, so the protocol
stays 24. See
[0212](0212-an-actor-over-a-relief-basin-lands-on-the-relief.md).

Version 106 (the owner, 2026-11-22: "TURRETE can be moved to it's origin,
classic too"; one byte after 105's) stores **where a chassis's root stands
over its own origin in plan**, `Rules::chassis_roots`: the DropShip
emplacement's on its origin in both columns. The archive authors
`TURRETE`'s root 93 m from its own origin, so the "DC Dropship" of
`out3scn1` and `out4scn1` stood that far from where it is spawned, marked
and locked; under the rule its hull, its volume and its muzzles stand on
the origin. No other chassis is moved. The byte is 0 as authored, 1 on the
origin. A career saved before it takes its column's value, on the origin,
and keeps its preset; a recording that predates it replays the archive's
placement. `MERCS_CHASSIS_ROOTS=authored` makes a flight Custom. The net
game carries it in the welcome's ruleset, so the protocol stays 24. See
[0213](0213-the-dropship-emplacement-stands-on-its-origin.md).

Version 107 (the owner's checklist 27, 2026-11-22: `myb1scn1`'s escort
"stands still and doesn't proceed to the next nav point"; one byte after
106's) stores **what a rule-taken AI state entry does**,
`Rules::state_entry`: both builds' entry in both columns. Read again from
both builds, the original's entry clears the actor's saved excursion (the
evaluator passes it a fourth argument of 0) and expands the selector
`0x2100` to the asking group's home, in every shipped mission its start
marker. This project kept the saved slot and read `0x2100` as a marker that
names nothing, so an actor attacked in a fight refused its next order for
good and a recon leader that won a fight stood where it was. The byte is 0
held, as this project ran, and 1 recovered. A career saved before it takes
its column's value, recovered, and keeps its preset; a recording that
predates it replays held. `MERCS_AI_ENTRY=held` makes a flight Custom. The
net game carries it in the welcome's ruleset, so the protocol stays 24. See
[0214](0214-a-rule-taken-state-entry-clears-the-saved-slot.md).

Version 111 (the owner, 2026-12-04: guided missiles a Mech on its jets can
juke, "Enhanced only", "All except for Streak SRMs"; one byte after 110's)
stores **how sharply a guided missile turns**, `Rules::missile_agility`:
**the columns part here**, Classic both builds' seeker, Enhanced sluggish.
Under it every guided shot but a Streak's has the seeker's pull scaled to
0.35 once it is within a second of the point it steers at (its range over
its own speed), after the seeker, the let-go and the lead have run; the
seeker itself is untouched. The byte is 0 recovered, 1 sluggish. A career
saved before it takes its column's value and keeps its preset; a recording
that predates it replays recovered. `MERCS_MISSILE_AGILITY=recovered|sluggish`
makes a flight Custom against the other column. The net game carries it in
the welcome's ruleset and the client damps others' drawn missiles the same
way, so the protocol is unchanged. (Versions 108 to 110 are described in
their own ADRs, 0215, 0220 and 0221.) See
[0226](0226-a-guided-missile-turns-less-sharply-enhanced.md).

Version 112 (the owner, 2026-12-04: "recover the AMS behaviour for as the
original does it, (classic and enhanced) and tune for enhanced"; one byte
after 111's) stores **the anti-missile system**, `Rules::anti_missile`:
**the columns part here, and neither is the rule before**. Classic's is both
builds' interceptor (an `AMS` slot opens its cycle on a missile closing from
another side within 500 m, and each fire call rolls every missile once for a
distance inside which it is shot down, 75 to pass), Enhanced's the same with
the owner's odds (an Arrow IV 99, an LRM or SRM 50). The byte is 0 absent
(this project's before: an `AMS` fired as a gun that stops nothing), 1
recovered, 2 tuned. A career saved before it takes its column's value and
keeps its preset; a recording that predates it replays absent.
`MERCS_AMS=absent|recovered|tuned` makes a flight Custom against the
column. The net game carries it in the welcome's ruleset, so the protocol is
unchanged. See [0227](0227-the-anti-missile-system.md).

Version 113 (the owner, 2026-12-06, after flying `mou1scn1`: the dish's
arms "a bit janky", fixed "for enhanced and classic"; one byte after 112's)
stores **how a standing slender box collider is measured**,
`Rules::slender_boxes`: **drawn in both columns**. A kind-0 or kind-1 piece
whose closed drawn mesh's convex hull fills less than 4 per cent of its box
(the census: `mou1scn1`'s four dish arms and nothing else) collides as its
drawn triangles and is stood on by its upward ones, where both builds take
the box round its vertices; so does a closed piece such pieces alone carry,
resting on neither the ground nor another collider (the dish's mount; his
"Change it too"). The byte is 0 boxed, 1 drawn. A career saved
before it takes its column's value, drawn, and keeps its preset; a recording
that predates it replays boxed. `MERCS_SLENDER_BOXES=boxed` makes a flight
Custom. The net game carries it in the welcome's ruleset, so the protocol is
unchanged. See [0234](0234-a-slender-box-collides-as-it-is-drawn.md).

Version 114 (the owner's checklist of 2026-12-06, of `bet2scn1`: the
armoured cars "always sit on top of the terrain relief, not on the original
ground-plane layer"; one byte after 113's) stores **whether a scripted
ground vehicle rests on the relief**, `Rules::path_ground`: **the path in
Classic's column, the relief in Enhanced's**. A path task that never rises
10 m over the plane and has a solid collider, where its node rides the open
plane (no surface of the world's own in band under it or over it), is
raised to the relief and pitched and rolled to its slope; both builds write
the path's point on the plane under it. The byte is 0 authored, 1 on the
relief. A career saved before it takes its column's value and keeps its
preset; a recording that predates it replays authored.
`MERCS_PATH_GROUND=authored` in Enhanced, or `relief` in Classic, makes a
flight Custom. The net game carries it in the welcome's ruleset, so the
protocol is unchanged. See
[0235](0235-a-scripted-ground-vehicle-rests-on-the-relief.md).

Version 115 (the owner's checklist of 2026-12-06, of `mou1scn1`: the missile
trackers "either over or undershoot" a target walking up or down a slope;
one byte after 114's) stores **whether a guided missile's lead takes the
ground's rise under a walker**, `Rules::lead_rise`: **level in Classic's
column, the ground in Enhanced's**. An actor on the ground (supported, no
climb of its own, not a flyer or a height-pinned craft) is led by its
horizontal velocity carried along the face it stands on, no steeper than 45
degrees, where both builds' velocity has no vertical part for it; the HUD's
lead marker reads the same. Classic's seeker is the original's pursuit and
reads no velocity. The byte is 0 level, 1 the ground. A career saved before
it takes its column's value and keeps its preset; a recording that predates
it replays level. `MERCS_LEAD_RISE=level` in Enhanced, or `ground` in
Classic, makes a flight Custom. The net game carries it in the welcome's
ruleset, so the protocol is unchanged. See
[0236](0236-a-guided-missile-leads-a-walker-up-and-down-a-slope.md).

Version 116 (the owner's checklist of 2026-12-06, of `tra3scn1`: Dead-Eye
should not "trample and walk on top of the trucks as he's destroying them";
one byte after 115's) stores **whether an AI Mech keeps off the path of a
ground vehicle it attacks**, `Rules::path_keep_off`: **beside it in both
columns**. For an AI Mech whose working target is a static a path task
carries along the ground, arm 0 asks for no unstick and the legs walk to a
place 40 m off the vehicle's line on the Mech's side while the torso fires.
The byte is 0 the charge, 1 beside. A career saved before it takes its
column's value and keeps its preset; a recording that predates it replays
the charge. `MERCS_PATH_KEEP_OFF=charge` makes a flight Custom. The net game
carries it in the welcome's ruleset, so the protocol is unchanged. See
[0237](0237-an-ai-mech-keeps-off-a-ground-vehicles-path.md).

Version 117 (the owner's checklist of 2026-12-06, of `rec1scn1`: "the
hitbox of a destroyed mech can still be present and block shots aimed at a
mech behind the position of the destroyed mech, despite it being long gone";
one byte after 116's) stores **whether a destroyed Mech with nothing left on
it is a target**, `Rules::stripped_wreck`: **no target in both columns**. A
destroyed actor whose scatter list is wholly thrown is passed by shots, the
aim ray, the AI's line test and the net's hit views; the movers' sweep, the
splash and the AI's avoidance still meet it. The byte is 0 the whole box, 1
no target. A career saved before it takes its column's value and keeps its
preset; a recording that predates it replays the whole box.
`MERCS_STRIPPED_WRECK=box` makes a flight Custom. The net game carries it in
the welcome's ruleset, so the protocol is unchanged. See
[0238](0238-a-wreck-with-nothing-left-on-it-stops-no-shot.md).

Version 118 (the owner's checklist 3, "Yes", to "the AI does not lead its
guns at all"; one byte after 117's) stores **whether an AI pilot of the
leading kind leads its target**, `Rules::ai_lead`, a recovery in both
columns: a pilot of records 6 and 8 runs the original's leading aim routine
(`0x100053AF`): the lead from the seated slot's class, the torso's pan by the
led bearing, a one-degree window. **Classic's column is the 16-bit build's**
(the tilt by the target's own pitch), **Enhanced's the 8-bit build's** (the
tilt by the led pitch). The byte is 0 unled, 1 the bearing, 2 the bearing and
the pitch. A career saved before it takes its column's value and keeps its
preset; a recording that predates it replays unled. `MERCS_AI_LEAD=off` (or
the other column's word) makes a flight Custom. The net game carries it in
the welcome's ruleset, so the protocol is unchanged. See
[0240](0240-a-leading-pilot-leads-its-target.md).

Version 119 (the owner's checklist 3 of `tra3scn1`: Dead-Eye "never fires his
medium lasers"; one byte after 118's) stores **whether an AI pilot whose
record has a mode fires through the group trigger**, `Rules::ai_group_fire`:
**the group in both columns**, a recovery. Such a pilot (records 2, 3 and 4,
the ones the alpha strike's weapon routine serves) presses the original's
`+0x27`, and every ready weapon of the cursor's group opens its cycle
(`0x1006D4F2`) where the cursor's slot alone did. The byte is 0 the cursor's
slot, 1 the group. A career saved before it takes its column's value and
keeps its preset; a recording that predates it replays the cursor's slot.
`MERCS_AI_GROUP_FIRE=cursor` makes a flight Custom. See
[0241](0241-an-ai-pilot-with-a-mode-fires-its-whole-group.md).

Version 120 (the owner, of the boxes that hold floor with nothing drawn over
it: "Alright, we'll set that up as a task for later", and "Yes" on checklist
3; one byte after 119's) stores **how a standing boxed piece whose drawn
shells are sealed is measured**, `Rules::sealed_boxes`: **its drawn
triangles in both columns** for a piece whose every shell is sealed and whose
box holds at least 5,000 m2 of free floor (the eight standing DropShips, two
mounds, two hanging DropShips). The byte is 0 the box, 1 drawn. A career
saved before it takes its column's value and keeps its preset; a recording
that predates it replays boxed. `MERCS_SEALED_BOXES=boxed` makes a flight
Custom. It reaches the world's assembly (`world_repair::options`), so a net
game takes it from the match's ruleset. See
[0242](0242-a-sealed-box-collides-as-it-is-drawn.md).

Version 121 (the owner's "Yes" on checklist 3 to the shot-down pieces that
rest under the relief, found where a player sees it in `rec2scn1`'s
DropShips; one byte after 120's) stores **whether a scripted craft that
lands comes to rest on the ground**, `Rules::landing`: **where its task
ended in Classic's column, on the ground in Enhanced's**. A one-shot path
task that does not drive, with a body, whose last stretch comes down and
whose body at its last point stands within 10 m over and 60 m under the
ground is held out of the ground on its last stretch and, once its task has
ended, goes on down at its last stretch's descent, eased over the last
metre, until its lowest point meets the highest ground under it (the relief
or the plane, or a terrain sheet; not a box). Both builds end it 4.4 to 4.9
m short of its last point. The byte is 0 hover, 1 on the ground. A career
saved before it takes its column's value and keeps its preset; a recording
that predates it replays hovering. `MERCS_LANDING=hover` in Enhanced, or
`ground` in Classic, makes a flight Custom. The net game carries it in the
welcome's ruleset, so the protocol is unchanged. See
[0243](0243-a-scripted-craft-that-lands-comes-to-rest-on-the-ground.md).

Version 122 (the owner, of `RULE` 120's next step on checklist 4: "Go on."; one
byte after 121's) stores **how wide a floor a sealed piece's box must hold to
collide as it is drawn**, `Rules::sealed_floor`: **1,000 m2 in both columns**
where `RULE` 120 asked 5,000 (`out1scn1`'s `S_BCNTR`, `iva1scn1`'s `S_BWNDPR`
and `gra1scn1`'s `S_1BOATB` join its twelve). The byte is 0 `RULE` 120's floor,
1 lowered. A career saved before it takes its column's value and keeps its
preset; a recording that predates it replays at 5,000 m2.
`MERCS_SEALED_BOXES=5000` makes a flight Custom. It reaches the world's
assembly, so a net game takes it from the match's ruleset. See
[0244](0244-a-sealed-box-s-floor-lowered.md).

Version 123 (the same words; one byte after 122's) stores **how a standing
boxed piece with an opening in the air is measured**, `Rules::open_boxes`:
**its drawn triangles in both columns**, each of an open shell from either
side, for a piece whose openings are all in the air, whose box is taller than
6.30 m and holds at least 2,000 m2 of free floor, and over that floor nothing a
Mech walking or jumping under is stood on (the two families of tank on legs in
iva2, iva4, mcc4 and mcc7). The byte is 0 the box, 1 drawn. A career saved
before it takes its column's value and keeps its preset; a recording that
predates it replays boxed. `MERCS_OPEN_BOXES=boxed` makes a flight Custom. It
reaches the world's assembly, so a net game takes it from the match's ruleset.
See [0245](0245-an-open-box-collides-from-both-sides.md).

Version 124 (the owner's checklist 4 of `sig2scn1`: "the kit fox seems to
charge directly into the player's mech"; one byte after 123's) stores
**whether an AI actor's drive reverses while its manoeuvre holds the reverse
byte**, `Rules::ai_backoff`: **reverse in both columns**, a recovery. Arms 8
and 10 (the charge and the unstick) set the drive's byte `+0x30` and both
builds' Mech then walks backward from its target at half speed, facing it,
where this project drove forward at it. The byte is 0 forward, 1 reverse. A
career saved before it takes its column's value and keeps its preset; a
recording that predates it replays forward. `MERCS_AI_BACKOFF=forward` makes
a flight Custom. See
[0246](0246-an-ai-mech-backs-away-in-the-charge-and-the-unstick.md).

Version 125 (with 124; one byte after 124's) stores **what an AI actor's
arm 0 closes to**, `Rules::ai_standoff`: **the pilot record's distance in
both columns**, a recovery (15,000 where the record gives 0; records 1 and 5
200 and 250 m), where this project closed every actor to 15,000. The byte is
0 flat, 1 the record. A career saved before it takes its column's value and
keeps its preset; a recording that predates it replays flat.
`MERCS_AI_STANDOFF=flat` makes a flight Custom. See
[0247](0247-arm-0-stands-off-by-the-pilot-record.md).

Version 126 (the owner on checklist 4 of `sig3scn1`'s pirate DropShip:
"get it to fly a bit higher and properly in the middle of the canyon on it's
way to Nav Alpha"; one byte after 125's) stores **whether a flying craft
named in the route table flies its leg through the table's waypoints**,
`Rules::craft_routes`: **straight at its goal in Classic's column, through
the waypoints in Enhanced's**. A row names the scene, the craft by AI slot and
chassis (checked at load; a wrong row is refused), the leg by the marker its
go-direct order drives at, the waypoints and a lift; the pursuit is handed
each waypoint's bearing in turn, and a class 8 craft with a lift holds its
own cruise that much higher while the leg is flown. `sig3scn1`'s and
`sig4scn1`'s DropShip (slot 1, `dropz`, marker 14) fly the middle of the
canyon, `sig4scn1`'s 7 m higher. The byte is 0 straight, 1 routed. A career
saved before it takes its column's value and keeps its preset; a recording
that predates it replays straight. `MERCS_CRAFT_ROUTES=straight` in
Enhanced, or `routed` in Classic, makes a flight Custom. The net game carries
it in the welcome's ruleset, so the protocol is unchanged. See
[0248](0248-a-named-craft-flies-its-leg-through-the-route-tables-waypoints.md).

Version 127 (the owner on checklist 4, D1: "Yes, the 8-bit build's tilt is
good if that's what you recommend, that's what we'll do") appends nothing:
**Classic's column of 118's byte moves to the 8-bit build's led tilt** (2,
Enhanced's value), so `Rules::ai_lead` is the bearing and the pitch in both
columns. It stays a recovery (the 8-bit build is the original); no `classic_*`
function changes. A Classic career saved before it, which stored the 16-bit
build's tilt (1) as its column, takes the led one and stays Classic
(`save::take_corrections`, as 21's sight line and 36's pan moved theirs); a
career whose other rules are not Classic's keeps what it stored. A recording
replays as flown: a Classic one made from 118 to 126 with the 16-bit tilt.
`MERCS_AI_LEAD=bearing` (or `classic`, which keeps the meaning it had, the
16-bit tilt) flies Classic before 127, as a Custom flight; the review
launcher's Classic block and `preset_restart`'s Classic list no longer set
the lever. See [0240](0240-a-leading-pilot-leads-its-target.md).

Version 128 (the owner on checklist 4, D12, whether Classic should land the
craft as Enhanced does: "Yes") appends nothing: **Classic's column of 121's
byte moves to the landing** (1, Enhanced's value), so `Rules::landing` is on
the ground in both columns, a departure he chose for Classic in words. A
Classic career saved before it, which stored both builds' end (0) as its
column, takes the landing and stays Classic; a recording replays as flown.
`MERCS_LANDING=hover` (or `classic`, its meaning kept) flies Classic before
128, as a Custom flight; the launcher's Classic block and `preset_restart`'s
list no longer set it. See
[0243](0243-a-scripted-craft-that-lands-comes-to-rest-on-the-ground.md).

Version 129 (the owner on checklist 4, D4: "Sounds like we should change
it"; one byte after 126's) stores **whether the player's group keys, `;` and
the trigger promoted under group fire sweep every ready weapon of the
group**, `Rules::group_keys`: **the sweep in Classic's column, the walk in
Enhanced's**. The sweep is both builds': a group key selects into its group,
every member whose slot is ready opens its cycle, a held key re-fires only
the repeating classes, and the release steps the cursor; the walk is what
the port flew before under both presets (one weapon a press, the cursor
stepped on the press, `MERCS_GROUP_FIRE`'s volley under group fire). The
byte is 0 the walk, 1 the sweep. A career saved before it takes its column's
value and keeps its preset; a recording that predates it replays the walk.
`MERCS_GROUP_KEYS=walk` in Classic, or `sweep` in Enhanced, makes a flight
Custom. The net game carries it in the welcome's ruleset, so the protocol is
unchanged. See [0241](0241-an-ai-pilot-with-a-mode-fires-its-whole-group.md),
its amendment of 2026-12-08.

Version 130 (the owner on checklist 5, D3, of RULE 124: "Seems to be good,
but we should recover that if we can also"; no byte) gives 124's byte the
value 2, **an AI Mech's reverse following its walk cycle**,
`AiBackoff::Cycle`, **both columns**, a recovery: the drive reverses once the
Mech's walk cycle reaches its reverse node and holds until the reverse loop
exits, as both builds' does; an actor whose resource has no reverse node
does not reverse. 1 is now RULE 124 as built, the reverse at once. A career
saved before it that stored 1, both columns' then, takes 2 and keeps its
preset; a recording that predates it replays as flown.
`MERCS_AI_BACKOFF=at-once` (or `forward`) makes a flight Custom. See
[0256](0256-an-ai-mechs-reverse-follows-its-walk-cycle.md).

Version 131 (the owner on checklist 5, D5, of `RULE` 123's next families: "Go
on."; one byte after 129's) stores **how wide a floor a piece with an opening
in the air must hold to collide as it is drawn**, `Rules::open_floor`:
**1,000 m2 in both columns** where `RULE` 123 asked 2,000, its lift and jump
then measured from the piece's highest foot rather than its box's floor
(`gra1scn1`'s `S_1PIERB` joins the ten; `S_1PIERA`, on the shore's slope,
stays boxed). The byte is 0 `RULE` 123's floor, 1 lowered. A career saved
before it takes its column's value and keeps its preset; a recording that
predates it replays at 2,000 m2. `MERCS_OPEN_BOXES=2000` makes a flight
Custom. It reaches the world's assembly, so a net game takes it from the
match's ruleset. See [0257](0257-an-open-box-s-floor-lowered.md).

Version 132 (lane tanks-ai's finding under `RULE` 123; one byte after 131's)
stores **what the AI's avoidance probes at a piece drawn open**,
`Rules::open_probe`: **its old box in Classic's column, the drawn piece in
Enhanced's**. The byte is 0 drawn, 1 the box. A career saved before it takes
its column's value and keeps its preset; a recording that predates it replays
the drawn probe. `MERCS_OPEN_PROBE=drawn` in Classic, or `boxed` in Enhanced,
makes a flight Custom. The net game carries it in the welcome's ruleset, so
the protocol is unchanged. See
[0258](0258-classic-s-ai-probes-an-open-piece-as-its-box.md).

Version 133 (the owner on checklist 6, D3: "Recover it in classic."; D4: "One
cursor under classic only is fine I think, we'll see how it lands and then
decide."; no byte) gives 129's byte the value 2, `GroupKeys::Cursor`, **the
sweep with the original's chain trigger and one weapon cursor, Classic's
column**: a trigger press fires the cursor's weapon only if it is ready at
the press (a press on one that is not opens nothing however long it is held
and plays `WEPNBUSY`, `0x15D`), the trigger shares the Mech's fire latch with
the group keys, and its release steps the cursor; the simulation's cursor is
the one the trigger fires, the group keys select, the number keys and Tab
write and every HUD reads. 1 is now RULE 129's Classic, the sweep beside the
number keys' cursor. A Classic career saved at 129 to 132, which stored 1 as
its column, takes 2 and reads as Classic; a recording that predates it replays
as flown. `MERCS_GROUP_KEYS=sweep` makes a Classic flight Custom (129's
Classic); `cursor`, `classic` and `original` give 2. **A net game flies 1**:
the match's ruleset takes the sweep in place of 2, because no message carries
the cursor (the protocol is unchanged). **The cursor starts on slot 0**
(amended 2026-12-08 before 133 flew, no version: the original's Mech init
stores 0), so the first trigger press fires weapon 1; a group key naming a
group with no selectable weapon leaves the cursor where it is. Under Enhanced
and 129's sweep the same start is the client's first input, a recorded
`SelectWeapon(Some(0))`, not a rule (`MERCS_START_WEAPON=none` for none). See
[0260](0260-classic-s-chain-trigger-and-one-weapon-cursor.md).

Version 134 (the owner on checklist 8, block 1: "one weapon is fired at a
time and marched through with each click of that weapon group's fire button,
they should only fire together in group fire mode."; no byte) gives 129's
byte the value 3, `GroupKeys::Toggle`, **133's trigger and one cursor with a
group key following the chain fire toggle, Classic's column**: under chain
fire a group key selects into its group and then acts as 133's trigger on it
(the cursor's weapon if it is ready, else the busy sound; the release steps
the cursor), one weapon a press marched through the group; under group fire
it sweeps, as 129's. `;` and the trigger are 133's. In the original the group
keys sweep under either state and the trigger follows the toggle (lane
read-chain): a departure only in which button carries it, his fire buttons
here being the group keys. 2 is now 133's Classic. A Classic career saved at
129 to 133, which stored 1 or 2 as its column, takes 3 and reads as Classic;
a recording that predates it replays as flown. `MERCS_GROUP_KEYS=cursor` (or
`original`) makes a Classic flight Custom (133's Classic as flown on checklist
8); `toggle`, `march`, `chain`, `classic` and `on` give 3. **A net game under
Classic flies 0, the walk**: one weapon a press under chain fire and the
group's volley under group fire, two cursors, the nearest thing to his words
with no message carrying the cursor (the protocol is unchanged). See
[0266](0266-classic-s-group-keys-follow-the-chain-fire-toggle.md).

Version 135 (the owner, 2026-12-09, of 134: "could we have a key for
fire-mode toggle of the selected group and have it reflected in the weapon
group selection number squares as it is in Mechwarrior 5 perhaps? That would
be a good solution for enhanced mode."; no byte) gives 129's byte the value
4, `GroupKeys::Groups`, **the walk with each weapon group in chain fire or
group fire by itself, Enhanced's column**: the toggle (`\`, the pad's and
the stick's) flips the selected weapon's group and names it on the bar
("Group 2: group fire"); a group key follows its own group's mode (the walk
under chain fire, the volley under group fire), the trigger the selected
weapon's group's; the Enhanced HUD's group square is outlined for a group in
chain fire and lit for one in group fire. Every group starts in chain fire.
An Enhanced career saved at 129 to 134, which stored 0 as its column, takes 4
and reads as Enhanced; a recording that predates it replays as flown (one
toggle for the whole Mech). `MERCS_GROUP_KEYS=walk` (or `mech`) gives 0, the
whole Mech's toggle (a Custom flight); `groups`, `group`, `each` and `mw5`
give 4. Classic's column is unchanged. **A net game under Enhanced flew 0**
until protocol 30, when no message carried a group's mode to a client; from
protocol 30 (tester feedback item 32) it flies the ruleset's own value, each
pilot told his groups' modes in his own status. See
[0267](0267-enhanced-s-weapon-groups-each-have-a-fire-mode.md).

Version 136 (the owner on checklist 8, item 32: "perhaps they should
prioritize players over other bots if a player opens fire on them"; one byte
after 132's) stores **whether a net game's bot turns on a human pilot who
hits it**, `Rules::bot_react`: **the turn in both columns**. The byte is 0 the
bot keeps its target (the rule before), 1 it turns on the pilot, for 10 s
after his last hit that lands, then chooses its nearest as before. A career
saved before it takes its column's; a recording that predates it replays the
bot that keeps its target. `MERCS_BOT_REACT=off` makes a flight Custom; a
server takes it as `--bot-react off`, the match then Custom. A single-player
mission is not touched. See
[0268](0268-a-net-game-s-bot-turns-on-the-pilot-who-hits-it.md).

Version 137 (the owner on checklist 9, block 8: "weapon group 1 should
continue firing and weapon group 2 (in either group fire or chain fire mode,
as it is currently set) should then also fire"; no byte) gives 129's byte the
value 5, `GroupKeys::Together`, **135's modes with every held group key
firing its own group, Enhanced's column**: each key has its own press and
hold, so a key pressed while another is held fires its group in that group's
mode (the volley and its sustain under group fire, the walk's press and held
weapon under chain fire); the trigger and `;` act as with no key held. The
client carries every held key in a new input field, `fire_groups` (0 in a
recording made before it, which replays as flown). An Enhanced career saved
at 135 or 136, which stored 4 as its column, takes 5 and reads as Enhanced; a
recording that predates it replays as flown (one group key's press at a
time). `MERCS_GROUP_KEYS=groups` gives 4 (135 as flown, a Custom flight);
`together`, `both`, `held` and `all` give 5. Classic's column is unchanged.
**A net game under Enhanced flew 0**, as at 135, until protocol 30, when the
wire carried one group a tick; from protocol 30 (item 32) the input carries
every held key and a net game flies 5. See
[0272](0272-enhanced-s-held-group-keys-each-fire-their-own-group.md).

Version 138 (the owner on checklist 10, line 7.2: "could we perhaps have three
tracers leave the MG barrel for each unit of ammo spent to align with the
audio of the weapon fire for clan MGs and regular MGs?") appends one byte
after 136's: **whether a machine gun fires three rounds for each unit of its
ammunition**, `Rules::machine_gun_rounds`, 0 one round (`One`, Classic's
column), 1 three (`Three`, **Enhanced's column**). One trigger event, one unit
and one recycle a cycle as before; the cycle's projectile is the unit's first
round and two more leave 20 and 40 ticks after it, each a third of the unit's
damage (the last the remainder, so the three sum to the unit), each round's
critical attempts gated so a unit's chance of one is the one round's. A save
that predates it takes its column's and keeps its preset; a recording that
predates it replays as flown (one round). `MERCS_MG_ROUNDS=one` (or `single`,
`off`, `before`, `classic`, `original`) gives one, a Custom flight under
Enhanced; `three` (or `tracers`, `triple`, `on`) three. A net game fires as
its column says: each round is its own fire event, and the wire is
unchanged. See [0276](0276-a-machine-gun-fires-three-rounds-a-unit.md).

Version 139, from checklist 11 E2, adds value 2 (`Cycle`) to the byte introduced
in 138. Classic uses this value for three rounds spaced a third of the mounted
cycle apart, rounded down. `MERCS_MG_ROUNDS=classic` now selects this column.
The earlier `one` and `three` values remain available, including in recordings.
A version 138 career with the former Classic rules moves to the new column.
The version advances without appending any bytes. See [0276](0276-a-machine-gun-fires-three-rounds-a-unit.md).

Version 140, from checklist 12 items 2 and 3, restores the single round and original unit counter to Classic.
Enhanced keeps its three rounds and shared counter. The Options preset
and the `classic` override both select `One`. See ADR 0276 for replay
timing and the career migration.

Version 141 (the tester batch's item 27, the artillery on Crystal Storm)
appends one byte after 138's: **how an AI actor in `target` aims its
torso**, `Rules::target_aim`, 0 its legs (`Legs`: a plain pilot's torso not
asked and its window taken against its legs, this project before 141), 1
**every pilot's torso asked for the pan its legs are short by and its window
taken against the torso** (`Torso`, **both columns**), as the original's
two aim routines do (`0x10005633`, `0x100053AF`). A recovery: an emplacement
in `target`, whose legs never turn, turns its guns. A save that predates it
takes its column's; a recording that predates it replays as flown (the
legs). No lever. See [0281](0281-an-ai-actor-in-target-turns-its-torso-onto-its-target.md).

Version 142 (the tester batch's item 29, a weapon in several groups, set from a grid; no byte) gives 129's byte
the value 6, `GroupKeys::Shared`, **137's keys with a weapon in several groups or in none, Enhanced's column**:
a weapon's groups are a set of five, seeded from its mount's one group; a cell cursor (weapon, group) the
arrows move and Right Ctrl toggles; `\` flips the cursor's group; the trigger fires the selected weapon's group
(the cursor's when it is in several, none when it is in none). The client carries the grid's presses in a new
input field, `group_grid` (0 in a recording made before it, which replays as flown). An Enhanced career saved at
137 to 141, which stored 5 as its column, takes 6 and reads as Enhanced; a recording that predates it replays as
flown (one group a weapon). `MERCS_GROUP_KEYS=together` gives 5 (137 as flown, a Custom flight); `shared`,
`sets`, `grid` and `mwo` give 6. Classic's column is unchanged. A net game under Enhanced flies 6 on protocol
30. See [0282](0282-enhanced-s-weapons-may-be-in-several-groups.md).

Version 143 (the tester batch's item 30, strafing in the Pegasus) appends one byte after 141's: **whether a
hovercraft seat strafes**, `Rules::hover_strafe`, 0 none (`Off`, the original's, Classic's column), 1 a pilot
seated in a hovercraft (the Pegasus `sig2scn1` authors, and its co-op copies) has a sideways drive (`Strafe`,
**Enhanced's column**): A and D and the pad's left stick strafe, the look controls turn the hull. A departure. A
save that predates it takes its column's (a career the older corrections make Classic, Classic's); a recording
that predates it replays as flown (none). `MERCS_HOVER_STRAFE=off` or `classic` gives 0, `strafe` or `on` 1.
The client carries the demand in a new input field, `strafe` (written only where it is held). Its speed and
build-up are stand-ins set by the session's levers `MERCS_STRAFE_SPEED`, `MERCS_STRAFE_BUILD` and
`MERCS_STRAFE_TOTAL`. See [0283](0283-a-hovercraft-seat-strafes.md).

Version 144 (the tester batch's item 46, gra5scn1 never completing; no byte) gives 52's byte the value 2,
`ObjectiveRepairs::Closed`, **the tables repaired and gra5's protect closed, both columns** (built for
Enhanced's; the owner's "Yes, Classic too for GRA5" moved Classic's the same day, before 144 shipped, so no new
version): a control appended to `gra5scn1`'s group 0 marks its hidden, deadline-less protect of the building
successful once the building is identified and the three Mechs destroyed
(`mercs_sim::objective_repairs::CLOSERS`). A departure; the original runs on. A Classic or Enhanced career saved
at 52 to 143, which stored 1 as its column, takes 2 and reads as its preset; a Custom career keeps what it stored;
a save from before 52 takes its column's; a recording that predates it replays as flown (gra5 runs on).
`MERCS_OBJECTIVE_REPAIRS=closed`, `classic` or `enhanced` gives 2. See
[0293](0293-gra5s-protect-is-closed-once-its-work-is-done.md).

Version 145 (the tester batch's item 48, spa2scn1's two fighters flying on top of each other) appends one byte
after 143's: **whether craft of one flight keep their distance**, `Rules::craft_spacing`, 0 none (`Off`, the
original's, Classic's column), 1 a fighter gives way to another of its group within the spacing distance, by a
turn (`Kept`, **Enhanced's column**). A departure. A save that predates it takes its column's; a recording that
predates it replays as flown (none). `MERCS_CRAFT_SPACING=off` or `classic` gives 0, `kept` or `on` 1. The
distance, 60 m, is a stand-in set by the session's lever `MERCS_CRAFT_SPACING_DISTANCE` (metres). See
[0288](0288-craft-of-one-flight-keep-their-distance.md).

Version 146 (the tester feedback's item 99, lut1scn1's dummy Atlases going up and taking nobody with them) appends
one byte after 145's: **where lut1scn1's two Boom groups stand and what their nukes damage**,
`Rules::trap_markers`, 0 their own markers, 1,300 m east of the bait (`Windows`, both Windows releases' placement),
1 the bait's markers with the nukes' 100 m sweep alone dealing damage, the nuke effect's spreading fire withheld
(`Dos`), 2 the bait's markers with the whole effect (`DosFull`, the DOS release as it is, a lever's only). **Both
columns 1**: the DOS release's placement and a departure from every release on the fire, by the owner's two words
for both presets. A save that predates it takes its column's; a recording that predates it replays as flown (the
Windows markers). `MERCS_TRAP_MARKERS=windows` gives 0, `dos` 1, `full` 2. See
[0309](0309-lut1s-trap-goes-off-on-its-bait.md).

Version 147 (the owner, 23 December 2026: "Get MASC working in-game") appends one byte after 146's: **whether a
pilot's MASC works**, `Rules::masc`, 0 the equipment does nothing (`Absent`, **Classic's column** until the owner says
otherwise), 1 the original's as recovered (`Original`, **Enhanced's column**). A recovery. A save that predates it
takes its column's; a recording that predates it replays as flown (none). `MERCS_MASC=off` gives 0, `original` or
`on` 1. See [0319](0319-a-pilots-masc-is-the-originals.md).

Version 148 (the owner, the same day, after flying it) appends nothing: **147's byte gains the value 2, MechWarrior
Online's MASC** (`Online`, **Enhanced's column**), a departure, and **Classic's column is 1**, the original's ("Yes,
classic gets MASC too"). A Classic career saved at 147, which stored 0 as its column, takes 1, and an Enhanced one, which
stored 1, takes 2; a Custom career keeps what it stored; a recording replays what it stored. `MERCS_MASC=online` (or
`on`, `mwo`) gives 2, `original` 1, `off` 0, `classic` Classic's column. See
[0320](0320-enhanceds-masc-is-mechwarrior-onlines.md).

Version 149 (the owner, 23 December 2026: "Build the original's fighter with its faults fixed, single player first")
appends one byte: **whether a hired aerotech pilot flies**, `Rules::hired_fighter`, 0 he stays behind (`Absent`,
**Classic's column**), 1 he flies (`Flown`, **Enhanced's column**). A recovery with its faults mended. A save that
predates it takes its column's; a recording that predates it replays as flown (without him).
`MERCS_HIRED_FIGHTER=off` gives 0, `flown` or `on` 1. See
[0321](0321-a-hired-aerotech-flies-with-the-lance.md).

Version 150 (the owner, the same day: "yes to all") appends one byte: **what a hired fighter does while he has no
order**, `Rules::hired_conduct`, 0 he circles the player and answers nobody (`Escort`, **Classic's column**), 1 he
answers an aircraft or a DropShip that comes after him (`Defends`), 2 he flies at the player as the
original's (`Direct`), 3 he answers as 1 and gets away from anything else that shoots at him (`Evades`, **Enhanced's
column**). **The same byte holds the fighter he flies**, `Rules::hired_model`: 4 more is the one his record names
(`Own`, **both columns**; the owner, the same day: "Yes. With hit areas and flames to match."), 0 to 3 the Stuka
(`Stuka`). And **Classic's column in 149's byte is 1**, he flies: a Classic career saved at 149, which
stored 0 as its column, takes 1. A save that predates it takes its column's; a recording that predates it replays as
flown (0, the Stuka, and 149's byte as stored). `MERCS_HIRED_CONDUCT=escort` gives 0, `defends` 1, `direct` 2, `evades` or `on` 3, `classic` Classic's
column; `MERCS_HIRED_FIGHTER_MODEL=stuka` the Stuka, `own` or `on` his own. See [0322](0322-the-hired-fighter-answers-craft-and-flies-in-classic.md).

Version 151 (the owner, the same day) appends one byte: **whose rules send an actor to its group's leader where they
name him**, `Rules::leader_selector`, 0 nobody's, so that he walks to world slot 1 (`WorldSlot`), 1 the player's group's
(`PlayersGroup`, **both columns**), 2 every group's, the original's (`EveryGroup`). A save that predates it takes its
column's; a recording that predates it replays as flown (0). `MERCS_LEADER_SELECTOR=slot` gives 0, `lance` 1, `every`
2. See [0323](0323-a-wingman-comes-back-to-the-player.md).

Version 152 (a player's report of `SIG1CAM1`, 23 December 2026) appends one byte: **whether an order that waits for a
lost DropShip goes on**, `Rules::craft_arrivals`, 0 it waits for good (`Awaited`, **Classic's column**, both builds'),
1 it goes on when the DropShip would have arrived (`Granted`, **Enhanced's column**). A save that predates it takes its
column's; a recording that predates it replays as flown (it waits). `MERCS_CRAFT_ARRIVALS=awaited` gives 0, `granted` 1.
See [0324](0324-a-mission-goes-on-when-its-dropship-is-lost.md).

Version 153 (a player's report of a "Pirate Aerotech", 23 December 2026) appends one byte: **what a fighter or
a helicopter without its engines does**, `Rules::engine_loss`, 0 it hangs where it lost them (`Hovers`, **Classic's column**, both
builds'), 1 it falls and is destroyed where it lands, in an atmosphere (`Crashes`, **Enhanced's column**). A save that
predates it takes its column's; a recording that predates it replays as flown (it hangs). `MERCS_ENGINE_LOSS=hovers`
gives 0, `crashes` 1. See [0325](0325-a-fighter-without-its-engines-comes-down.md).

Version 154 (a player's report of the first Solaris mission, 23 December 2026) appends one byte: **where sol1scn1's
three champions start**, `Rules::arena_starts`, 0 the 16-bit Titanium archive's markers, together in the middle of the
arena (`Titanium`), 1 the DOS release's and the 8-bit Titanium's, each in its cave (`Dos`). **Both columns 1.** A save
that predates it takes its column's; a recording that predates it replays as flown (the middle).
`MERCS_ARENA_STARTS=titanium` gives 0, `dos` 1. See [0328](0328-sol1s-champions-start-in-their-caves.md).

Version 155 (a player's report of `MAS6CAM1`, 23 December 2026) appends one byte: **which chassis a Clan Jenner stands
on**, `Rules::clan_jenner`, 0 the Inner Sphere Jenner's, as every release has dom1scn1's (`InnerSphere`), 1 the Jenner
IIC's own (`Iic`). **Both columns 1.** A save that predates it takes its column's; a recording that predates it replays
as flown. `MERCS_CLAN_JENNER=isjenner` gives 0, `iic` 1. See [0329](0329-the-clans-jenner-is-the-jenner-iic.md).

Version 156 (a player's report of `MAS7CAM1`, 23 December 2026) appends one byte: **whether a scene that loads no
formations has the archive's standard ones**, `Rules::scene_formations`, 0 no, as every release has wou1scn1, its lance
inside the player (`Authored`), 1 yes (`Standard`). **Both columns 1.** A save that predates it takes its column's; a
recording that predates it replays as flown. `MERCS_SCENE_FORMATIONS=authored` gives 0, `standard` 1. See
[0330](0330-a-mission-takes-the-lancemates-its-briefing-allows.md).

Version 157 (a report of `iva1scn1`'s Savannah Masters, 24 December 2026) appends one byte: **what an AI ground actor
does that drives and gets nowhere**, `Rules::way_out`, 0 it presses on (`Presses`, **Classic's column**, both builds'),
1 it backs off and goes round (`BacksOff`, **Enhanced's column**). A save that predates it takes its column's; a
recording that predates it replays as flown (it presses on). `MERCS_WAY_OUT=presses` gives 0, `backs-off` 1. See
[0331](0331-an-ai-actor-that-gets-nowhere-backs-off-and-goes-round.md).

Version 158 (a report of sleeping Mechs destroyed from far back on `lut2scn1`, 24 December 2026) appends one byte:
**whether the held Mechs near one that is hit wake with it**, `Rules::wake_together`, 0 each for itself (`Alone`,
**Classic's column**, both builds'), 1 those within 600 m on the Luthien missions (`Together`, **Enhanced's column**). A
save that predates it takes its column's; a recording that predates it replays as flown (each for itself).
`MERCS_WAKE_TOGETHER=alone` gives 0, `together` 1. See
[0334](0334-held-mechs-wake-together-and-start-quickly.md).

Version 159 (the same report) appends one byte: **how long a parked Mech woken by an attack takes to start up**,
`Rules::quick_start`, 0 six to eight seconds, as any start-up (`Cold`, **Classic's column**, both builds'), 1 three
(`Quick`, **Enhanced's column**). A save that predates it takes its column's; a recording that predates it replays as
flown (from cold). `MERCS_QUICK_START=cold` gives 0, `quick` 1. See
[0334](0334-held-mechs-wake-together-and-start-quickly.md).

Version 160 (the same report) appends one byte: **whether a shot does less damage past its listed range**,
`Rules::range_falloff`, 0 all of it to the end of its flight (`Whole`, **Classic's column**, both builds'), 1 a straight
line from the listed range to nothing at twice it, a PPC's splash with it and a missile's not (`Falls`, **Enhanced's
column**). A save that predates it takes its column's; a recording that predates it replays as flown (whole).
`MERCS_RANGE_FALLOFF=whole` gives 0, `falls` 1. See
[0335](0335-damage-falls-off-with-distance-and-the-ai-answers.md).

Version 161 (the same report) appends one byte: **whether an AI pilot fires past his weapons' listed range at who
attacked him**, `Rules::long_fire`, 0 never (`Listed`, **Classic's column**, both builds'), 1 with lasers, PPCs and Gauss
rifles, to where a quarter of the damage is left (`Long`, **Enhanced's column**). A save that predates it takes its
column's; a recording that predates it replays as flown (inside the listed range alone). `MERCS_LONG_FIRE=listed` gives
0, `long` 1. See
[0335](0335-damage-falls-off-with-distance-and-the-ai-answers.md).

Version 40 (wave 5, stage 8's D7; a placeholder) stores **how far a splash
reaches**, `Rules::splash_sphere`: **the effect model's stored sphere** in
both columns, the farthest vertex from the middle of the box round its
vertices, as both builds reach (`[[node]+0x6C]+0x40`), so it has no row
above (the owner's Q4 of stage 7: "Yes, with the original's measure.");
this project reached by the farthest corner from the model's origin, 893
units for a missile's impact against the stored 564. A career saved before
it takes the column and keeps its preset; a recording that predates it
replays with the corner from the origin. `MERCS_SPLASH_SPHERE=origin` makes
a flight Custom. **The same version moves every career that stored 2.0 to
1.0** (his Q2: "Yes, the same as enhanced."): a correction at load
(`save::take_corrections`) that widens version 39's from an Enhanced career
to any, a Custom one, one saved at 39 and one otherwise Classic (which then
loads Classic) included; any other factor, and a career saved at 40, keeps
what it stores. And a landing is credited to the last unit that damaged the
Mech, else nobody, in both presets (his Q5), which no byte records: the
credit moves no state a recording replays. See
[0062](0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md).

Version 41 (wave 5, stage 8's B12; a placeholder, D7 holding 40) stores
the presentation group's **thermal view**, `Presentation::thermal`, in the
table above: the whole picture for Classic, through the remade cockpit's
glass for Enhanced (the owner's note 3 of stage 7, and of Classic "Agreed,
Enhanced only"). A career or recording saved before it takes its look's
column, as the rotor does. `MERCS_THERMAL=whole` (or `glass`) against the
column makes a flight Custom. See
[0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md).
Version 44 (wave 5, stage 8's W14; a placeholder, V12 and G9 holding 42
and 43) appends nothing: version 34's byte takes a third value, 2,
**`buz1scn1`'s mesa lowered and mended** (`Buz1Mesa::Mended`), both
columns', with no row above (the owner's Q9 of stage 7: "some broken and
unclosed geometry along the western side of the mesa, and some of the pits
on top of the mesa have flat planes overlapping ramped lips of the pit. can
we correct these small anomalies as well? the runway can also be lowered a
bit"). Its western wall closed, its pits one surface to see and to stand in,
its runway 3 cm over the top. A career saved before it that stored 1
(lowered, the column of then) takes the column, so its preset is unchanged;
a recording that predates it and stored 1 replays on W12's lowered mesa,
since the pits' support and colliders and the runway's support move.
`MERCS_BUZ1_MESA=w12` (that recording's world) and `authored` make a flight
Custom. See ADR 0049's W14 section.

**The texture filter moved to the Graphics tab on 2026-09-26**, a setting of
the machine in `graphics.json` beside the saves (the owner's call in the
Options overhaul), which is also what makes it take effect: the device is
brought up before any career is loaded. The group still records it and the
presets still set it, for an older save. **One reader remained** until
2026-10-14: the Enhanced fog's range and curve were tuned only where the
group's filter was linear (`reach.tune_fog`); they now follow Classic's look
as well (*Classic takes three corrections*, below).

**The other seven default to Enhanced.** The first three were promoted on the owner's
flight of 2026-09-09; the effect depth because he reported the original's
behaviour as a fault before either of us knew it was the original's; the damage
appearance on 2026-09-11, after he flew the graded darkening on every map and
asked for it kept; the death explosion's card on 2026-09-23, which he
remembered facing the camera and asked to have built that way; and the
corner marks on 2026-09-25, which he saw on the PPC bolt and called an
accident of the art.
**The HUD's Enhanced column is the Enhanced HUD** (2026-09-30, E8), as
the plan set it from the start: Classic keeps the original's HUD to the
pixel. It is not yet a column the owner has flown as a default;
`MERCS_ENHANCED_HUD=0` is the way back for a flight.

**The damage appearance's entry covers two departures at once**, and that is
why its Classic column names two behaviours. The module chooses per map, on
`PLNT +0x3C`: 21 of the 68 wash a hurt section towards white, and the other 47
take an arm whose ratio `(16 − level) / 16` truncates to zero, so a section goes
black on its first level rather than grading down to it. Enhanced grades, and
does it everywhere. The owner's own observation is what closed it — parts
darkened on `sol5scn1` and not on `sol4scn1`, which is that field exactly. See
[damage resolution](../behavior/damage-resolution.md), *The damage appearance*.

**The group has its preset and its place on the options page, and since
2026-09-24 it reaches the flight.** Until then the page recorded the group in
the career and the renderer read only the levers, so a Classic career flew an
Enhanced picture, and the page said as much. The owner chose to have the
career's settings drawn. The client's `flight_rules` resolves the group with
the rules, and the levers override it for a flight as they do the rules.
**Texture filtering is the exception.** The filter is built into the hardware
device when the window opens, before any career is loaded, so it stays
`MERCS_TEXTURE_FILTER`'s, and its row on the page says so. Making it follow
the career would mean bringing the device up again at launch.

Moving the parsing into one place found two levers that the renderer and the
overrides spelt differently. The renderer took `MERCS_FADES=lookup` and the
overrides took `classic`; the renderer read `MERCS_EIGHT_BIT=off` as off and
the overrides read it as on. `campaign::overrides_from` accepts every spelling
either one took.

### Classic takes three corrections (K6)

Proposed 2026-10-14 (wave 5, stage 2, task K6), on the owner's notes after
flying Classic on `wave5-stage1c.exe`: "Classic mode still has weapon
effects, smoke, explosions etc rendering through geometry and through the
cockpit, we had previously fixed this, now it appears to be back. possibly
just a setting in our harness 'classic' mode that is switched off that
should be on for classic as well as enhanced mode." "Damaged part darkening
seems to be missing in classic mode as well, likely another missing switch
in the harness, don't forget this in future please. Also, the bilinear
texture filtering is missing in classic mode, should be on too."

None of the three was a regression: Classic's column held the original's
artefacts, and the review launcher's Classic block forced them. **Classic's
column now takes all three, as corrections**: the linear filter, the graded
damage shade and the sorted effect depth, the same as Enhanced's. The
original's stay as the controls (`MERCS_TEXTURE_FILTER=nearest`,
`MERCS_DAMAGE_SHADE=classic`, `MERCS_EFFECT_DEPTH=classic`).

- **A control moves its one thing.** `Presentation::look_preset` sets the
  three aside, as it sets the music aside, and so does the client's
  `dressing::classic_look`: Classic's column before the corrections
  (`Presentation::CLASSIC_UNCORRECTED`) is still Classic's look, and a
  Classic flight with any of the controls is still Classic's picture.
- **The filter was a routing key.** The nearest fetch was Classic's, so
  every gate that meant "Classic draws the archive's images" read the
  filter. Each now reads what it means. *Classic's look*
  (`hardware::image_look::classic_images`, a flight's switch set from
  `classic_look` when the mission is built): the remade sky, modern sky and
  horizon band (`Hardware::record_sky`), the relief ground's materials
  (`ground_materials`), the remade world textures and the actors' albedo
  (`resident_world::textures::prepare`), the remade sheets' smooth normals
  (`world_assets::sheet_normals::requested`), the Enhanced fog's range and
  curve (`reach.tune_fog`), and the modern shadows' choice (draped under
  Classic's look, its remade Mechs aside). *The nearest fetch*, which
  cannot sample a material's maps or reduced levels: the world's material
  slots, the reduced levels (`Look::choose`), the stage's gradient fetch,
  and, kept beside Classic's look so that the Enhanced nearest control
  draws what it drew, the sky, the ground's materials, the smooth normals
  and the fog. The dressing already followed the look.
- **Mip-maps follow the filter, which is the machine's**: the Graphics
  *Mip-maps* row (on by default) or `MERCS_TEXTURE_MIPS`. A Classic flight
  on a default machine is trilinear with anisotropic taps. The owner asked
  for bilinear; one level under Classic whatever the row says would be a
  new presentation rule, and it is his question.
- **Saves: `RULE` version 22** appends no byte. A
  career saved before it whose look is `CLASSIC_UNCORRECTED` loads with
  the three corrections (`save::corrected_classic`), its music as it was;
  any other presentation, and any save of version 22, keeps what it
  recorded. A recording or a launch keeps what it was flown with: the
  presentation reaches no checkpoint.
- **The review launcher's Classic block** sets exactly the preset's columns
  over the flight's default career and nothing of the machine's: it no
  longer forces the nearest filter, one level of mips, sRGB light, the
  map's damage arm or effects in front, and it now sets the missile lock's
  and the music's Classic columns, which it had left out.

### The opening fade in both presets (N15)

Proposed 2026-10-05, on the owner's answer to N05: "Titanium edition
doesn't have the fade in from black, but the original game does, so yes,
let's add it to classic as well." **Not a column of the group**: both
presets show it, so it has no preset to differ by and no `RULE` version.

Both builds start the palette on the neutral slot, black (16-bit
`0x1006B802`, 8-bit `0x100601C0`), and fade from it to the mission's base
as the day clock picks its first stage, over 362 ticks (16-bit
`0x1001F6F8`, 8-bit `0x100160B1`). An eight-bit display shows that
palette, so the original Mercenaries opens from black; Titanium's
true-colour frame does not, and neither did Classic's read-back path
(*Palette fades*, above), which shows no hold.

**The opening** is the span from the first frame the palette is stepped to
the first frame the analytic fade has nothing to show, latched so that
nothing after it is taken for it (`mercs_app::palette_flash::OpeningFade`, a
wrapper that reads `PaletteState` and changes nothing in it). Inside it
both presets show exactly what `MERCS_FADES=analytic` shows (N05): black
before the first stage, then a black whose weight only falls, a flash
spawned in the opening carried as black. After it each preset's own path
runs unchanged, so Classic's nuke flash, damage dips, light amplification
and stage changes are what they were. The eight-bit look on the software
renderer, which quantises the frame through the display palette itself,
is untouched.

`MERCS_OPENING_FADE=off` opens at full colour from the first frame under
either preset, as Titanium does; `on` is the default. With
`MERCS_FADES=lookup` and `MERCS_OPENING_FADE=off` the client draws what
Classic drew before N15.

### The opening fade's even pace (C5)

Proposed 2026-10-13, on the owner's answers Q53 ("it probably should be
pretty smooth, so we might go against the recovered rule on that detail")
and Q13 ("Lets just ensure that it works properly as intended"). **Not a
column of the group**, like the section above: both presets show it, so no
`RULE` version.

**The recovered rule.** The first stage's fade asks 362 ticks (16-bit
`0x1001F6F8`, 8-bit `0x100160B1`), and the fade's step count is that
duration over the tick delta of the frame it starts on, in 16.16, at least
one, twenty when the delta is zero (16-bit `0x1006B525`–`0x1006B58D`,
8-bit `0x1005FF3F`–`0x1005FF71`); it steps once a frame. At the
original's own pacing, about 2.5 ticks a frame (the owner's captures), that
is 144 steps of 2.5 ticks: 362 ticks, two seconds. Here the stage frame's
ticks are whatever the window's accumulator handed it: none on the desktop
(N15's trace), so twenty steps falling fast at first and then a slow tail
against the frames that follow; and up to 64 after a stall, the stand-in's
first eye frame (N05), so five steps.

**The even pace**, the default in both presets: the opening's black falls
linearly over **1,988,828 µs of frame time, the 362 ticks at 5,494 µs**,
counted from the frame the stage lands on (that frame's time included, as
the recovered fade takes its first step on it), and is full before it.
That length is what the recovered fade takes at any steady pacing, so the
opening keeps the original's length and loses only its dependence on one
frame's ticks. A frame counts the time it is shown for, the window's
measured interval or the VR runtime's display interval, up to 0.05 s (the
dash glance's cap, N15), and a frame of more than twice the last one's time
counts as the last one's. So the frame rate does not change the length, a
stall holds the black where it stands, and no stall shortens or skips it.
Callers that measure no time (the standard run, the comparison harness)
count a frame's ticks at 5,494 µs each; the self-test counts its 16,667 µs.

It is `mercs_app::palette_flash::OpeningFade`'s, which still only reads
`PaletteState`: the palette steps as recovered, every fade's step count
included, and the wrapper replaces what the frame shows. While the
recovered opening runs (its latch, above), the even black stands in for it
and nothing of the palette's own leg is shown or read back, as before.
Once the recovered opening is over and the even black still falls (a stage
frame with few ticks ends it early), a fade of the preset's own that starts
then shows under the black: an Enhanced analytic fade folded with it into
one transition, a Classic read-back with the black blended after it. Once
the even black is gone each preset's path is exactly the section above's.
The eight-bit look, which shows the display palette itself, keeps the
recovered pace.

`MERCS_OPENING_FADE_PACE=recovered` shows N15's opening frame for frame;
`even` is the default. `MERCS_OPENING_STALL_MS=<ms>` is a test hook, not a
setting: the window sleeps that long before the stage frame, and the
self-test adds it to that frame's time.

### What is deliberately *not* in it

- **Stand-ins.** `MERCS_SPAWN_FALL` suppresses spawn-fall damage. It was
  written for a support walk that dropped Mechs 29,000 units; since G10's
  read (version 46) it is known to stand in for the original's
  landing-damage gate, the original dropping every raised spawn itself, and
  under version 46's settle nothing falls for it to spare. Stand-ins retire
  when their cause is fixed; presets are for choices.
- **Presentation, in the *ruleset* preset.** It has its own group above.
  **If the owner disagrees and wants the ruleset's Classic to reach the
  renderer too, that is a one-line change and should be said now rather than
  discovered.**
- **The AI's vertical aim**, which ADR 0018 makes unconditional. A Mech that
  cannot shoot uphill is broken rather than faithful.

## Classic hit registration: considered, measured, and not adopted

The owner asked whether a truly Classic mode needs the original's own hit
registration, since the balance above was tuned against repairs that made shots
land. It is the right question and the answer is no, for a reason that took
arithmetic rather than argument.

**The mechanism is recovered and solid.** the earlier analysis item 1: a
projectile's swept segment runs from fields at `+0x24..+0x2C` to the node's
current position, those fields are written by exactly one function at the *end*
of each collision tick, and the creator never writes them. The pool allocates by
finding an inactive slot **of the same weapon type**, so a new shot's first
collision tick sweeps from the previous shot's dying position to the new muzzle.
There is no first-tick guard. That enumeration is careful and closes six
candidates at instruction level; none of it is in doubt.

**The magnitude claim is flagged as unchecked by both write-ups, and in this
project's units it does not hold.** the earlier analysis and the fuller account in
[weapons and projectiles](../behavior/weapons-and-projectiles.md) both conclude
a fast round "is gone in about one tick and only ever gets the spoiled tick",
and **both say plainly that the tick count itself is arithmetic still owed** —
the second naming the missing input as the original's frame `dt`, runtime-valued
and absent from the image. Doing it against this project's fixed tick instead:

| | units per tick | metres per tick | ticks to 300 m |
| --- | ---: | ---: | ---: |
| the fastest class in the game (`AMS`) | 600 | 6.0 | 50 |
| a clan ER large laser | 280 | 2.8 | 108 |
| an autocannon | 240 | 2.4 | 125 |
| the slowest (`cTorpedo`) | 10 | 0.1 | 3,000 |

A world unit is a centimetre and the step is 5,494 µs, so a clan ER large laser
travels at 510 m/s with a 1,014 m reach — a bolt, not a hitscan. **No class in
the catalog covers even 100 m inside one tick.** The spoiled tick therefore
costs a shot the first 0.1 to 6 metres of its travel, untested, which is inside
the firing Mech's own hull. It cannot be what made the original miss.

**So one of two things is true**, and this ADR does not need to decide which:
either the spoiled tick is not the cause of what the owner remembers, or its
severity lived in the original's *frame* timing in a way a fixed step cannot
express — which is the line [ADR 0007](0007-classic-numerical-behaviour.md)
already draws, that Classic reproduces rules and not frame-rate artefacts.

**Building it would change almost nothing and would not be honest about why.**
It is therefore not in the preset table, and the earlier analysis item 1 is
corrected rather than acted on.

**One thing in that mechanism is worth a second look, and it is the opposite
pathology.** The spoiled segment does not merely fail to test 2.8 m — it sweeps
from a *dying position that may be hundreds of metres away* to the new muzzle,
crossing whatever lies between. That would register **false** hits on things the
shot never went near, and it would be worst for a slot recycled after a long
idle. Nobody has looked for that, and it is a hit the player *gains* rather than
loses, so it does not explain the owner's report either. Recorded so the next
reader of item 1 starts from here.

## Consequences

- **The five ADRs above stop each owning a switch** and become entries in one
  table. Their environment variables keep working.
- **The campaign has to record a ruleset**, which is a requirement on the save
  format [ADR 0017](0017-career-save-format.md) had not yet been given.
- **The debris cap is unblocked.** ADR 0000 parked it explicitly on *the ruleset
  switch the project has not yet introduced*; it now has one to be an entry in.
- **A Classic flight becomes possible in one setting**, which nobody has ever
  done — every departure so far has been flown alone against Enhanced.
- **the earlier analysis item 1 loses its conclusion and keeps its enumeration.**
  The correction is recorded there.

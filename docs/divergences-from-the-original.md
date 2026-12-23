# How this game plays differently from the original

Status: **the register of every change that alters play**, maintained by hand.
Last updated 2026-12-20.

This project's rule is that the original's behaviour is what runs, and that
anything else is written down. This document is the other half of that promise:
one place listing everything a pilot would notice, why it is that way, and how
to put the original's behaviour back.

## An AI pilot answers fire from past his range, Enhanced, 2026-12-24 — built, unflown

[ADR 0335](decisions/0335-damage-falls-off-with-distance-and-the-ai-answers.md), `RULE` version 161, Enhanced's column.
**In the original** an AI pilot fires a weapon inside its listed range alone, though the player may fire at any distance.
**Here**, shot at from beyond them, he answers with a laser, a PPC or a Gauss rifle out to where the shot still does a
quarter of its damage, while his heat is under half of what he puts up with, and keeps closing. Lancemates and MercNet's
bots do the same. **Classic's hold their fire.** **To put it back**: `MERCS_LONG_FIRE=listed`. **To have it in
Classic**: `long`.

## Damage falls off past the listed range, Enhanced, 2026-12-24 — built, unflown

[ADR 0335](decisions/0335-damage-falls-off-with-distance-and-the-ai-answers.md), `RULE` version 160, Enhanced's column.
**In the original** a shot does all of its damage until its life runs out, an ER PPC's at more than twice its listed
range. **Here** everybody's does all of it to the listed range and a straight line less to nothing at twice it; a PPC's
splash fades with it, a missile's does not; no round flies farther or less far. The Enhanced HUD's weapons table turns a
weapon's range red where nothing would be left. **Classic's keep all of it.** **To put it back**:
`MERCS_RANGE_FALLOFF=whole`. **To have it in Classic**: `falls`.

## A Mech woken by an attack starts in three seconds, Enhanced, 2026-12-24 — built, unflown

[ADR 0334](decisions/0334-held-mechs-wake-together-and-start-quickly.md), `RULE` version 159, Enhanced's column. **In the
original** a Mech that was parked powered down starts from cold when it is attacked, and stands for six to eight seconds
where it is shot. **Here** it walks and fires three seconds after the hit. Every other start-up keeps its time.
**Classic's start from cold.** **To put it back**: `MERCS_QUICK_START=cold`. **To have it in Classic**: `quick`.

## The held Mechs near one that is hit wake with it, Enhanced, 2026-12-24 — built, unflown

[ADR 0334](decisions/0334-held-mechs-wake-together-and-start-quickly.md), `RULE` version 158, Enhanced's column. **In the
original** a Mech a mission holds powered down wakes when it is attacked itself, and the ones beside it sleep on: from
beyond their sight a company of them is taken apart one by one. **Here**, on the Luthien missions (`lut1` to `lut6`),
one that is hit by the player's side wakes every held one within 600 m, and they go for whoever shot and stay at it.
**Classic's wake alone.** **To put it back**: `MERCS_WAKE_TOGETHER=alone`. **To have it in Classic**: `together`.

## A co-op player without a Mech is lent a Savannah Master, both presets, 2026-12-23 — built, unflown

[ADR 0332](decisions/0332-a-player-without-a-mech-is-lent-a-savannah-master.md), no `RULE`, protocol 34. **The original
has no co-operative campaign.** A player without a Mech at the launch flies the archive's Savannah Master
(`sva00std`), on any mission that does not supply its own craft. It is in no bay, save or price list, leaves no wreck,
and losing it costs nothing. Single player is untouched. **To take it away**: `CoopLobby`'s `loan` set to `None`.

## The credits roll after the story's last mission, both presets, 2026-12-24 — built, unflown

[ADR 0339](decisions/0339-the-credits-roll-after-the-storys-last-mission.md), no `RULE`. **In the original** the story
ends on its films and the menu. **Here** OpenMercs's credits follow the film that ends it (`MRICH`, `MPOORW`, or `MEND`
in the linear mode), or come before the Bridge when the company plays on, over the remade "Opening Cinematic". Two
presses of anything skip them. **To take them away**: the three places in `shell/cinematics.rs` that play them.

## A won contract hands over the list its definition carries, both presets, 2026-12-23 — built, unflown

[ADR 0326](decisions/0326-a-won-contract-hands-over-its-list.md), no `RULE`. **In the original** it depends on the
release. A definition can list weapons, ammunition and Mechs, each with a chance: `GRA5CAM1` lists four Clan ER medium
lasers, an ER large laser, an ER PPC and a large pulse laser at 100 %, and three damaged Mechs at 10 %. The DOS release
hands them over after a win and names them in the debrief. Both Windows releases' shell still rolls the chances, but
its hand-over and its debrief lines are switched off, and the salvage screen stands in their place. **Here** they are
handed over as the DOS release does it, by every contract whose win can pay a list (44), beside the salvage screen; a
Mech past the bay's twelve is left behind. **To put Titanium's behaviour back**: `awards::of` returning nothing.

## An abort does not end the career, and a defeat has the film that fits it, Enhanced, 2026-12-23 — built, unflown

[ADR 0327](decisions/0327-an-abort-is-not-the-end-of-a-career.md), no `RULE`. **In the original** eleven contracts
(`SIG2CAM1` and `SIG3CAM1` among them) end the career on any failure, an abort is a failure, and the film is the rich
or the poor ending by the company's worth. **Here**, under Enhanced, aborting one goes back to before the mission with
nothing recorded, to fly it again, a co-op commander's for every player; and losing one ends the career on the death
film or the poor ending's, by what the contract's own report says became of the pilot, with a line that says it. That
includes the story's last battle, whose loss the original rewards with the story's end. **Classic is the original's.**
**To put that back in Enhanced**: `ending::abort_flies_again` and `ending::defeat_has_its_own_ending`.

## The hold takes 4,000 slots, both presets, 2026-12-23 — built, unflown

No `RULE`. **In the original** the DropShip holds 200 critical slots of parts and refuses the next purchase, part
taken off or salvage past them. **Here** it holds 4,000, the most a co-operative player's Mechlab can be sent, and the
screens show what is used and not what it is out of. **To put the original's back**: `career::DROPSHIP_CAPACITY_SLOTS`.
## An AI actor that gets nowhere backs off and goes round, Enhanced, 2026-12-24 — built, unflown

[ADR 0331](decisions/0331-an-ai-actor-that-gets-nowhere-backs-off-and-goes-round.md), `RULE` version 157, Enhanced's
column. **In the original** an AI vehicle held against a hill or a wall drives on at it until its orders change, and a
hovercraft cannot back away at all: `iva1scn1`'s Savannah Masters stood against its hills for minutes. **Here**,
Enhanced's backs off after three seconds and goes round, whatever holds it. **Classic's press on**, as the original's.
**To put it back**: `MERCS_WAY_OUT=presses`. **To have it in Classic**: `MERCS_WAY_OUT=backs-off`.

## A mission takes the lancemates its briefing allows, and MAS7's stand clear, both presets, 2026-12-24 — built, unflown

[ADR 0330](decisions/0330-a-mission-takes-the-lancemates-its-briefing-allows.md). **In the original** a mission's
briefing allows none, one or two lancemates; a lance over the limit is unassigned without a word on the way to the
mission and refused after. **Here** the limit is the original's where it is none (Solaris, `SIG2` to `SIG4`, `OUT1` to
`OUT3`, `MCC4`, `SPA3`) or one (fifteen contracts); the lance is cut to it at the launch, the first assigned flying, and
the screens before the launch say who stays. Everywhere else three lancemates fly, where the original stops at two. In
co-op the other players always fly. This has no switch.

`MAS7CAM1`'s scene names a formation and does not load it, in every release, so in the original a lancemate starts
inside the player. **Here** (`RULE` version 156, both columns) he stands 120 m behind. **To put it back**:
`MERCS_SCENE_FORMATIONS=authored`.

## The Clans' Jenner is the Jenner IIC, both presets, 2026-12-23 — built, unflown

[ADR 0329](decisions/0329-the-clans-jenner-is-the-jenner-iic.md), `RULE` version 155, both columns. **In the
original**, every release, one Mech of the enemy lance in `MAS6CAM1` carries the Jenner IIC's weapons on the Inner
Sphere Jenner's body. **Here** it is a Jenner IIC throughout. No other mission has the fault, and no generated contract.
**To put it back**: `MERCS_CLAN_JENNER=isjenner`.

## sol1's champions start in their caves, both presets, 2026-12-23 — built, unflown

[ADR 0328](decisions/0328-sol1s-champions-start-in-their-caves.md), `RULE` version 154, both columns. **In the
original** the three releases differ: the DOS release and Titanium's 8-bit build start each of `sol1scn1`'s three
champions in a cave of its own, and Titanium's 16-bit build starts them inside one another in the middle of the arena.
This project reads the 16-bit archive. **Here** they start in the caves. **To put the 16-bit build's back**:
`MERCS_ARENA_STARTS=titanium`.

## A fighter or a helicopter without its engines comes down, Enhanced, 2026-12-24 — built, unflown

[ADR 0325](decisions/0325-a-fighter-without-its-engines-comes-down.md), `RULE` version 153, Enhanced's column. **In
the original** an aerotech fighter or a helicopter whose engine is shot off stops and hangs in the air, alive, until it is shot again.
**Here**, Enhanced's keeps its speed, falls, and is destroyed where it meets the ground, the kill that of whoever shot
the engine off. A helicopter does the same, more steeply and turning, its rotor running down. In space a craft hangs
as before, and so do DropShips everywhere. **Classic's hangs**, as the original's. **To put it back**: `MERCS_ENGINE_LOSS=hovers`. **To have it in Classic**: `MERCS_ENGINE_LOSS=crashes`.

## A mission goes on when the DropShip it waits for is lost, Enhanced, 2026-12-23 — built, unflown

[ADR 0324](decisions/0324-a-mission-goes-on-when-its-dropship-is-lost.md), `RULE` version 152, Enhanced's column.
**In the original** `SIG1CAM1`'s two Clan stars are sent when their DropShips arrive, and the mission ends when one star
is destroyed; with both DropShips shot down first, or their engines shot off, nothing can end it. **Here**, Enhanced
sends each star when its DropShip would have arrived. No other mission is touched. **Classic waits**, as the original.
**To put it back**: `MERCS_CRAFT_ARRIVALS=awaited`.

## A hired aerotech flies with the lance, in both presets, 2026-12-23 — built, unflown

[ADR 0321](decisions/0321-a-hired-aerotech-flies-with-the-lance.md) and
[ADR 0322](decisions/0322-the-hired-fighter-answers-craft-and-flies-in-classic.md), `RULE` versions 149 (Enhanced) and
150 (Classic), single player. **In the original** the support pilot assigned to a mission flies a Stuka, whatever fighter his record names, from 2 km behind the player, sent
with `ALT+X` and recalled with `ALT+C`, but only beside a lance of at most one wingman, on another pilot's attributes,
and 45 m over the map's zero, which on eight maps is inside the ground. **Here**, he flies beside any lance,
in the fighter his record names, with its own hit areas and muzzles and, under Enhanced, its engine flames,
on his own attributes, 45 m over the ground under him, and he circles the player 250 m out where the original's turns
about over his head and into Mechs and craft there. Where a mission bars him, the roster says so and his salary is not
charged for it; the original charges it. He does not come to co-op. **Under Enhanced** he also answers an aircraft or a
DropShip that comes after him before he is sent, and gets away from anything else that shoots at him: he climbs to
395 m, goes up to 800 m from the player, and comes back when it stops. The original's does neither, nor does Classic's.
**To put it back**: `MERCS_HIRED_CONDUCT=escort` for one who does neither, `defends` for the answer alone, `direct` for the original's way beside the player,
`MERCS_HIRED_FIGHTER_MODEL=stuka` for the Stuka whoever flies, `MERCS_HIRED_FIGHTER=off` for none.

## An enemy sent back to its group's leader may walk to another actor, 2026-12-23 — a known gap, both presets

[ADR 0323](decisions/0323-a-wingman-comes-back-to-the-player.md), `RULE` version 151. **In the original** an actor whose
rules send it to its group's leader goes to him, in every group. **Here** that holds for the player's group from 151, so
a wingman comes back to the player after a kill. In every other group the word still reads as whoever stands in the
world's first slot after the player's; in five-minute fights on the 108 scenes an enemy stood on it on 13. Correcting it
moves enemies and waits for the owner's word. **To have the original's**: `MERCS_LEADER_SELECTOR=every`; `slot` for the
rule before.

## A pilot's MASC is MechWarrior Online's, Enhanced; the original's in Classic, 2026-12-23 — built, unflown

[ADR 0320](decisions/0320-enhanceds-masc-is-mechwarrior-onlines.md), `RULE` version 148, on the owner's word after flying
the original's. **In the original** ([ADR 0319](decisions/0319-a-pilots-masc-is-the-originals.md), **Classic's column**) a
Mech built with MASC toggles it on `v`: a push on two of a stride's six keys, about a sixth more speed that surges with
the stride, and now and then a malfunction that puts it off and adds half the Mech's heat. It has no timer, a lost slot
takes nothing from it, and the AI never uses it. **Here, under Enhanced**, it is steady: 10 to 20 % more speed by the
Mech's weight and technology, a quicker drive and a quarter more turn, and a gauge that fills in ten seconds and drains
in fifty. From three quarters on, each half second takes structure from both legs, and it switches itself off as one gives way. A lost slot or a lost leg ends it. The AI has none
here either. In both presets the key is `J`, because `V` switches the view, and in a net game each pilot has his own
switch and the server draws what it costs. **To put the original's back in Enhanced**: `MERCS_MASC=original`; `off` for
none.

## A searchlight on the player's Mech, Enhanced, 2026-12-21 — built, unflown

[ADR 0314](decisions/0314-the-searchlight-is-standard-in-enhanced.md), drawing only, no `RULE`. **The original
has no searchlight.** **Here**, in Enhanced, `Shift+L` (this project's key, a default the Controls page rebinds;
the touch overlay's OPTICS button held; a pad button only where the player binds one) switches a light on the
player's own Mech that shines where its torso points: a cone of about 10 to 18 degrees out to 60 m from the
cockpit's eye, lighting the world's faces, the ground, the trees, rocks, grass and plants and the Mechs in it,
shadowed by what stands in the way. From outside, a lamp shows where the beam leaves the hull. It goes dark while
the Mech is shut down or destroyed. Only the pilot who switched it sees it: a net game's other seats, a recording
and a save know nothing of it. It needs the sun's shadow map (every level but Low). Classic never has it. **To put
the original's behaviour back**: `MERCS_SEARCHLIGHT=off` (no switch, and its term left out of the shaders).

## Weapon groups are set aboard the DropShip, and a flight's stay with the Mech, both presets, 2026-12-23 — built, unflown

No `RULE`; nothing of a flight itself changes. The owner, 23 December, for Enhanced and then for Classic too. **In
the original** a Commander's whole MechLab is shut between the missions of a contract, and the groups a pilot sets
in the cockpit are forgotten when the mission ends. **Here** the lab's weapon groups and fire modes, this project's
own, stay open there (they cost, weigh and take nothing) while the refit stays shut, and the groups a flight ends
with are kept with the career's own Mech: under Enhanced each weapon's groups and each group's mode, under Classic
the one group a weapon, with whatever an Enhanced flight left beside it untouched. See
`docs/behavior/mechlab-weapon-groups.md`. **To put the original's behaviour back**: `Shell::groups_only` answering
no, and the settlement leaving `MechDamage::grouping` unread.

## lut1's trap goes off on its bait, its short blast only, both presets, 2026-12-20 — built, unflown

[ADR 0309](decisions/0309-lut1s-trap-goes-off-on-its-bait.md), `RULE` version 146, both columns. The owner, 20
December: "Yes, both presets", then, shown that the DOS release's whole effect destroys the player at his start,
"Trap on the dummies, short blast only". **In the original** `lut1scn1`'s two hidden "Boom" groups, whose scripted
nukes fire on a 13-second timer, stand at markers 1,300 m east of the two dummy Atlases in both Windows releases,
so the blast hurts nobody and the Smoke Jaguars that destroyed the bait walk on whole; the DOS release's data puts
the same two markers on the bait, and there the nuke effect's spreading fire, about 500 m in its ten seconds, also
destroys a player standing at his start, 180 m off (18.3 s), or backing away at full throttle (19.8 s). **Here**
the Boom groups stand on the bait, as the DOS release has them, and **their two nukes deal only their sweep's
damage**, about 100 m plus the target's size (105.5 m against the player's Timber Wolf, 107 m against a Masakari):
the Gladiator and the Masakari are destroyed at 13.1 and 13.2 s, and the Loki when it walks into the sweep's ten
seconds (21.8 s Classic, 25.2 s Enhanced); the four Elementals (105 m and more off), the LineBacker, the Thor and
the second Masakari are untouched. The effect is drawn and heard as before, its fire rolling out over the ground,
and hurts nobody: a player at his start, or backing away, takes nothing; one who walks into the 100 m sweep while
it runs (charging at full throttle he is 92 m off at the fire, at half throttle he arrives 5 s later) is destroyed.
**A departure from every release of the original** on the fire. No other scene's nuke, nor any weapon's, changes
(`med1scn1`'s burns a player 230 m away as before). A recording made before 146 replays the Windows placement.
**To put the original's behaviour back**: `MERCS_TRAP_MARKERS=windows` (both Windows releases) or
`MERCS_TRAP_MARKERS=full` (the DOS release, its whole effect).

## SIG1CAM1 is flown at sunrise, Enhanced, 2026-12-20 — built, unflown

## SELL and REPAIR act on the row that is picked, Enhanced, 2026-12-23 — built, unflown

[ADR 0336](decisions/0336-a-damaged-part-is-repaired-only-where-it-is-paid-for.md), item 5, no `RULE`: the store asks
whether the career's rules are Classic's.

**What a player would have seen.** SELL on an intact laser, with a damaged one in the stores, sells the damaged one, at
15% of its value instead of 60%.

**What ours does.** Under Enhanced each acts on the copy picked, at the price shown. Classic keeps the original's.

**Back to the original:** choose Classic; for every ruleset, `Shell::sells_the_picked_copy` answers no.

## A damaged part is repaired only where the repair is paid for, both presets, 2026-12-23 — built, unflown

[ADR 0336](decisions/0336-a-damaged-part-is-repaired-only-where-it-is-paid-for.md), no `RULE`. Specifications:
[the lab](behavior/campaign-lab-transactions.md), [salvage](behavior/campaign-salvage.md).

**What a player would have seen.** Fit an intact heat sink with a damaged one in the stores, take it off, and both are
intact. Store a wreck as a Mech and every part the salvage screen called damaged comes off it intact. A ferro-fibrous kit
bought for 500,000 comes back worth 10,000.

**What ours does.** A damaged part cannot be fitted, a fitting uses up the copy picked, and a stored wreck's damaged
parts stay on it damaged: they do nothing in flight, the bay repairs them in place for 15% of their value, and one taken
off is a damaged item. A part that comes off is worth no less than a market asks for it. And a single heat
sink bought for 2,000 no longer becomes one of 50,000 by going on a Mech and off again, which cost nothing.

**Back to the original:** `intact_kit` without its test, `SalvageSession::store` without its marks, and
`returned_value` without its `max`; `take_off` and `use_up` as a plain push and remove.

## A player salvages only Mechs, both presets, 2026-12-20 — built, unflown

No `RULE`: [ADR 0308](decisions/0308-a-player-salvages-only-mechs.md). The owner, 20 December: Elementals and
anything else that is no Mech are not salvage. **In the original** (inferred from its recorded rules, not read for
this) a wreck is a candidate by the Mech class alone, which also holds the Elementals' armour and a few vehicles,
and this project kept the original's test: a won mission on `lut1`, `lut4`, `wol3` or `wol5` offered each SJ
Elemental the player killed (17 in all) and a career could store one as a one-ton "Mech" selling for 1.5 million,
and `mcc4` offered its "Crippled Atlas" and "Damaged Orion" (a tank's configuration on a Mech's chassis) as stock
Mechs. **Here** a wreck is offered only where its configuration is a Mech a player may own
(`catalog::a_players_mech`, the test multiplayer's lists ask: a chassis-table row of a Mech's weight). Careers
that already hold one keep it. **To put the original's behaviour back**: drop the `a_players_mech` term from
`salvage::candidate_allowed`.

## SIG1CAM1 is flown before dawn under stars, Enhanced, 2026-12-21 — built, unflown

[ADR 0306](decisions/0306-sig1cam1-flies-at-sunrise-in-enhanced.md) and
[ADR 0307](decisions/0307-a-twilight-sky-state-for-enhanced.md), drawing only, no `RULE`. The owner, 20
December: "Adopt sunrise", and shown its sun in the west and moved to the east, "Back to the west sun"; 21
December, shown a twilight sky state: "Use predawn-stars for sig1's default in Enhanced". **In the original**
both Titanium builds open `sig1scn1` at 05:00 on the dusk-and-dawn palette (`sig1plt1`'s start phase 0;
`BROW0NDU`), the 8-bit build's `SKYGND.PAR` gives `sig1` its `dawn` numbers and the briefing says "Pre-Dawn".
The 16-bit build's file gives sig1 a day's light with its sun in the west, 45 degrees up, and has no twilight
record; that day is what this project flew in both presets. **Here**, in Enhanced, `sig1scn1` flies under a
pre-dawn of this project's, `predawn-stars`: the sun 4 degrees under the horizon on sig1's own bearing, in the
west, ahead of the player (he faces 220 at the start and the mission lies between 200 and 280), under a sky
whose stars fade toward a glowing band that rises behind the mesas ahead; a cool blue ambient, fill and haze.
The world's light is that pre-dawn's, so the near ground and the player's Mech are very dark. The ground keys
are sig1's own. Classic draws the 16-bit build's day, whatever the lever. No other scene moves. **To put the
original's behaviour back**: `MERCS_SIG1_TWILIGHT=off`. `sunrise` (or `sunrise-west`) flies the sunrise that
was the default from 20 December, its warm sun 6 degrees up in the west; `sunrise-east` turns that sun to the
east, behind the player; `sunrise-east-lit` lifts its shadows; `palette`, `predawn`, `predawn-glow`,
`predawn-deep` and `predawn-stars-east` are the other proposals.

## The units that are not Clan read a true faction line, Enhanced, 2026-12-20 — built, unflown, wording awaits the owner

No `RULE`: ADR 0304. The original writes no faction line; Enhanced's target page does, from a unit's label, its
pilot line, else its group's painted team, and the paint is a colour scheme, not a side. Before the campaign
names the Clans the paint made 22 units read `UNKNOWN`; 11 of them are not Clan by their own missions' text.
**Here** one table (`factions::TRUE_LINES`) gives those units, and the other units of the same kind, the line
the archive's own words support: `gra1scn1`'s three militia tanks GRAVENHAGUE MILITIA (their pilot line);
the eighteen Solaris champions by their pilot lines, `FedCom Champion` FEDERATED COMMONWEALTH, `Widow Champion`
and `Champion` SOLARIS VII; the five `Dead-Eye` Catapults of the training contract HANSON'S ROUGHRIDERS
(Sergeant "Dead-Eye" Unther's unit); `rev1scn1`'s DropShip, the Oberon raiders' own, PIRATE. `sig1scn1`'s
eight and `dom1scn1`'s Jenner stay `UNKNOWN`. Classic and the labels are untouched. **To put the earlier lines
back**: empty `factions::TRUE_LINES`.

## OUT4CAM1 is flown at night under out3's night and its dome, both presets, 2026-12-20 — built, unflown

[ADR 0305](decisions/0305-out4cam1-is-flown-at-night.md), drawing only, no `RULE`. The owner, 20 December: out4
becomes a night mission as MAS4 does. **In the original** both Titanium builds open `out4scn1` at 19:00 on the
night palette (`out4plt1`'s start phase 3; palette `GREE0NNI`), the 8-bit build's `SKYGND.PAR` gives `out4` its
`night` numbers and the briefing says "Night"; the 16-bit build's file gives `out4` the common daylight record
and its dome out4's day images (a cloud sheet, a sun, a moon, a sunlit ring of mountains), which is what this
project flew in both presets. **Here** `out4scn1` flies under out3's light and fill (`0,0,15`), its ground its
own, and wherever the original's dome is drawn (Classic) the dome takes out3's images channel by channel: out4's
own ring of mountains painted at night, the same moon, no cloud sheet, no sun. out3 was chosen by measurement: the
only scene in out4's palette group, out4's own record but for the light, and its ring at night. It departs from
the 8-bit record as MAS4's night does (out3's 16-bit RGB light, out3's dome, not black). Enhanced draws its own
night sky. No other scene moves. **To put the original's behaviour back**: `MERCS_OUT4_NIGHT=off` (the 16-bit
build's day); `MERCS_OUT4_NIGHT=gra5` flies the runner-up's night instead.

## MAS4CAM1 is flown at night under mcc2's night and its dome, both presets, 2026-12-20 — built, unflown

[ADR 0292](decisions/0292-mas4cam1-is-flown-at-night.md), drawing only, no `RULE`. The owner, 20 December:
"Night in both presets", under mcc2's night. **In the original** both Titanium builds open `rog1scn1` at 19:00
on the night palette (`rog1plt1`'s start phase 3; palette `BROW0NNI`, black at the sky's entries), and the
8-bit build's `SKYGND.PAR` gives `rog1` its `night` numbers, so that build drew MAS4 at night under a black sky;
the 16-bit build's file gives `rog1` the common daylight record and its dome rog1's day images (clouds, a sun, a
sunlit ring of mountains), which is what this project flew in both presets. **Here** `rog1scn1` flies under
mcc2's light, fog and fill (`0,0,20`), its ground its own, and wherever the original's dome is drawn (Classic)
the dome takes mcc2's images channel by channel: its ring of mountains at night, its two moons, its clouds, no
sun. It departs from the 8-bit record in the light (mcc2's 16-bit RGB record, not a level through the night
palette) and the sky (mcc2's dome, not black). Enhanced draws its own night sky, as before under the lever. No
other scene moves. **To put the original's behaviour back**: `MERCS_MAS4_NIGHT=off` (the 16-bit build's day);
`MERCS_MAS4_NIGHT=bet2` flies bet2's bluer night instead.

## Multiplayer offers Mechs alone; a scene's own seats still fly what the scene casts, both presets, 2026-12-20 — built, unflown

[ADR 0298](decisions/0298-multiplayer-offers-mechs-alone.md), both rulesets, no `RULE`. The owner's decisions of 20
December: "Remove all seven" and "Leave scene seats alone".

**In the original** NetMech offered a chassis and one of its standard variants, or an Instant Action Mechlab design,
and refused Elementals (`docs/behavior/netmech.md`, *Players and Mechs*); it hosted MercNet maps alone. **Here** the
multiplayer page and the server window had offered every configuration the campaign's spawns fly, seven of them no
Mech (the Elementals' armour, a hovercraft, Luthien's "Dummy Mech", two vehicle configurations, sig2's Pegasus and the
"Boom" turrets), and a server seated a player in one. Now the lists offer the 48 whose key the chassis table knows
(`mercs_server::a_player_may_fly`), a server will not start with one of the seven in `--mech` or an AI bot's seat,
and a joiner's ask for one is no ask: the original's rule, by its table. **What stays this project's own**: a server
may host the campaign's scenes, and a scene's own seats fly what the scene casts, so `sig2scn1`'s first pilot flies
its Pegasus and `--pilots max` seats vehicles on ten scenes. **To put the original's behaviour back**: the lists
already follow it; a scene's own seats have no switch (the original hosted no scene).

## med1scn1's streets draw one surface where two copies cross, both presets; a nuke marker throws no dust, Enhanced, 2026-12-20 — built, unflown

No `RULE`, no ADR: drawing only, a correction in the manner of `buz1scn1`'s top (W12). A tester's report on
`MASDCAM1` (`med1scn1`): a dust plume each time a medical truck passes the crossroads by the clinic, and
pavement beside the clinic that overlaps and flickers.

**The flicker.** `med1scn1` includes `MED1ARE8`, which lays one road sheet, `TL1IVARD` (a strip of
`ASPHALT0` with a bend), four times round the clinic, each inclusion under its own transform. Where two copies
cross, their faces lie in one plane at height 0 with the same image under two texel mappings: the four
crossings by the clinic (422 to 1,054 m2 each) and the eastern copies' long legs (51,000 m2 along 1.7 km, and
903 m2 at their bend). Both original builds compare depth `LESSEQUAL` over a 16-bit range, so the copies tie
and one shows, steadily; this project's finer buffer settles the tie pixel by pixel, and the pavement shimmers
as the eye moves, in Classic and Enhanced alike (Enhanced draws the archive's faces there). **Here**, in both
presets, where a scene includes a resource again and the later inclusion lays a terrain sheet (a kind-5
placement, moved by no task) over the same sheet an earlier inclusion laid, in one plane with one surface,
the later copy's face is cut down to what the earlier copies leave uncovered (`mercs_app::coincident_faces`):
the first copy laid shows (which one the original's tie shows is not read). The support and the colliders
keep every triangle they had; nothing the simulation reads moves. The corpus census
(`scene_census::every_scene_s_coincident_faces`) finds the cause in `med1scn1` alone. Left as authored, and
still shimmering: copies one inclusion lays itself (`bet1scn1` to `bet5scn1`'s city blocks, `TL1CBLOK`,
whose kerb and road faces overlap their neighbours' by 0.9 to 19.5 m2 at fifteen places a scene: the
Enhanced city's kerbs, props and roof tiers are read off those faces), and different models in one plane
(the census lists them: 39 scenes hold some, `med1scn1` 276 m2 of them, none a sheet of a resource included again; not examined further). **To put the original's behaviour back**: `MERCS_WORLD_COINCIDENT=authored`.

**The dust.** The scene's two invisible nuke anchors (`DUMBFUCK`, "Boom") stand on the paved crossing
north-east of the clinic where every truck turns north. The simulation, in both presets, stands them on a
passing truck's roof (3 m) and lets them fall when it has gone. Enhanced's atmospherics read every class-1
actor as a Mech, so each fall was a Mech landing: a ring and a plume of dust from nothing anybody sees. The
original draws no such dust. **Here** the atmospherics leave the nuke markers out
(`MissionRuntime::nuke_markers`), in every scene that places them (`lut1`, `med1`, `sig2`, `spa3`, `wol1`);
a Mech's dust is as before. Classic has no atmospherics. **To put it back**: none; the plume was this
project's own fault.

## Free play offers its named scenarios, marks them done, and plays all 23, both presets, 2026-12-20 — built, unflown

[ADR 0297](decisions/0297-free-plays-named-scenarios-are-marked-and-playable.md), both rulesets, no `RULE`. The
owner's decision of 20 December: "Keep named scenarios as a departure and make them work: mark them complete as the
original's debrief does, and offer the 13 as the MAS* contracts that fly their scenes."

**In the original** a free-play board is always three random contracts: its builder copies up to three unfinished
named scenarios into the offer slots and then writes its random contracts over them. Its debrief marks a named
scenario done when a Commander's contract ends on one of its scenes, won or lost. Thirteen of the 23 named
scenarios name definitions no file of the original holds. **Here** a free-play board offers up to three unfinished
named scenarios beside the three random contracts (an older departure, now decided); a contract's end marks its
entry as the original's debrief does, so a company starts free play with the named scenarios it flew in the story
done; the thirteen are offered as the one-mission story contracts that fly their scenes (`MAS1CAM1` for
`big1scn1`, and so on), from an audited table, with those contracts' own text, pay and salvage; and `dow2scn1`,
which the original's rule cannot reach, is marked when `MASGCAM1` is flown. A career saved before this has none
marked. **To put the original's behaviour back**: empty `named_scenarios::MARK_EXCEPTIONS` (entry 14) and
`named_scenarios::STAND_INS` (the thirteen); the board's named offers are older than this entry and have no switch.

## A Clan is named Unknown until the campaign names the Clans, both presets, 2026-12-20 — built, unflown

No `RULE`, no ADR: a label, not the simulation. The owner's decision of 19 December, after a tester of
`MAS5CAM1` saw its DropShip labelled a "Wolf" DropShip in 3048, before the campaign has said a word about the
Clans.

**In the original** the target readout names an actor by its spawn record's label, and `rev1scn1` (`MAS5CAM1`,
1 November 3048, the Oberon raiders on New Caledonia) labels the raiders' DropShip `Wolf Dropship`, on a Kodiak's
loadout. Its briefing and debriefing speak only of the Oberon Confederation Raiders. The campaign's own text first
names the Clans in `SIG1CAM1` (1 September 3049): its first mission's debriefing is signed by a Star Colonel of
Clan Wolf. Every other Clan unit placed before then is labelled `Unknown Mech` or `Unknown Drop-Ship` by the
archive itself (`dom1`, `sig1`, `med1`). **Here**, in both presets, a label that names a Clan by its first words
(`Wolf`, `Clan`, `SJ`, `Smoke Jaguar`, `GB`, `Ghost Bear`) reads `Unknown` in their place on any mission of a
contract that begins before `SIG1CAM1`'s, and on `sig1scn1`: the archive holds one such label, so `rev1scn1`'s
DropShip reads `Unknown Dropship`. The Enhanced target page's faction line, which falls back to a group's
painted team, likewise reads `UNKNOWN` for a Clan there (on `rev1`, `dom1`, `sig1`, `med1`, `gra1`, `sol3` to
`sol6` and `tra3` that fallback named a Clan). Every mission from `sig2scn1` on reads as authored. **To put the
original's behaviour back**: `designations::before_the_clans` answering `false`.

## A server may bar Clan Mechs and technology, 2026-12-20 — built, unflown

[ADR 0296](decisions/0296-a-server-may-bar-clan-mechs-and-technology.md). Protocol 30 and no new `RULE`: a
join and a server's option, not the simulation. The owner, 19 December: "An additional toggle setting for
multiplayer servers might be one for enabling/disabling clan mechs and tech to keep games fair as well."

**In the original** MercNet kept the two sides apart by the squad's logo: a Clan logo flew only Clan Mechs, an
Inner Sphere or mercenary logo only Inner Sphere Mechs ([netmech](behavior/netmech.md), *Players and Mechs*).
**Here** every server seats either side, as before; a host who starts it with `mercs-server --no-clan` (the
server window's CLAN MECHS AND TECHNOLOGY switch, off) refuses at the join a Mech whose chassis is the Clan's,
or any Mech or design that mounts a Clan weapon or ammunition, each in one sentence that says why; it will not
start with a Clan Mech in a pilot slot or an AI bot's seat. The LAN list says NO CLAN beside the game's rules,
and the Mech selector shows the Clan's Mechs unavailable. **To put the earlier behaviour back**: start the
server without `--no-clan` (the default).

## Sigurd's first Commander mission plays its scene's own briefing clip, both presets, 2026-12-19 — built, unflown

A presentation correction, no `RULE`, by the owner's decision of 19 December: "Yes play the mercenary mode's
8-second briefing clip on the commander's first siguard mission as I suspect that the "NO DATA" for that in
commander mode was an oversight by the developers."

**In the original** the definition `SIG1CAM1` names `NODATA` as its briefing movie, so the Commander's first Sigurd
briefing plays the stock "NO DATA AVAILABLE" clip, while the Mercenary mode's `NOVICE24`, which flies the same
scene, plays `SIG1BRF1.SMK` (eight seconds of a mountain range, no sound), the one clip shipped for that scene.
**Here** `SIG1CAM1`'s briefing plays `SIG1BRF1`, silent as in `NOVICE24`, on the desktop and on touch, in both
presets, from an audited table held to the archive (`shell::BRIEFING_CLIP_CORRECTIONS`). The definition is read
as written and a save is unchanged. The other nine missions that name `NODATA` keep it: none has a clip of its
own scene ([every contract's briefing](behavior/contract-briefing-fields.md)). **To put the original's behaviour
back**: empty `BRIEFING_CLIP_CORRECTIONS`.

## Craft of one flight keep their distance, Enhanced, 2026-12-19 — built, unflown

[ADR 0288](decisions/0288-craft-of-one-flight-keep-their-distance.md), `RULE` version 145, Enhanced's column. A
tester of `spa2scn1`: "the two mercenary fighters do not respect each other's space".

**In the original** nothing keeps two AI craft apart but their collision spheres: spa2's two fighters, sent at one
station, fly abreast 32 to 36 m apart between centres for 45 s and cross at the target 30 m apart, their spheres
touching and their drawn shapes overlapping. **Here**, under Enhanced, a fighter gives way to another of its group
within 60 m between centres (or about to be within 75 m), by a turn, the one on its attack run or held by its
orders keeping its course; spa2's fighters now pass no closer than 64 m and still destroy the station. The same
reaches `spa1scn1`, `out2scn1` and `wol2scn1`, the other scenes with two fighters in one group. Classic flies as
the original. **To put the original's behaviour back**: `MERCS_CRAFT_SPACING=off`. The distance:
`MERCS_CRAFT_SPACING_DISTANCE` (metres).

## Sigurd's first mission offers the salvage its contract promises, and a debrief says why there is none, 2026-12-19 — built, unflown

[ADR 0294](decisions/0294-a-salvage-promise-the-table-keeps-nowhere.md), both rulesets, no `RULE`. The owner's
decisions of 19 December: first that the four contracts below should offer the salvage they promise, then,
after their briefings were read: "Yes, follow the original's table and undo TRA1, TRAW and MCC1. The debrief line
in classic as well as enhanced."

**In the original** the debrief's salvage button is decided by a table compiled into the shell, read with the
scene the mission flies. Four contracts' own ComStar evaluation declares salvage rights while that table refuses
their first mission's scene: `SIG1CAM1` ("Excellent"), `MCC1CAM1`, `TRA1CAM1` and `TRAWCAM1` ("Poor"). The table
keeps the MCC promise on later missions (3, 4, 6 and 7) and the TRA promise on `TRA4`, and Sigurd's on none. A won
mission the table refuses says only that there is no salvage. **Here** the first mission of a contract whose
evaluation promises salvage and whose missions the table allows none of offers the button and its pile, in the
career mode: `SIG1CAM1` alone, read from audited tables; `MCC1CAM1`, `TRA1CAM1` and `TRAWCAM1` keep the table's
answer. Where a won mission of a contract that declares salvage rights offers none, the debrief's line says why
(the unit withdrew, a raid behind the lines, a covert operation, a training exercise, an escape), from an audited
table of scene and reason, desktop and touch. The declared word ("Poor", "Excellent") changes nothing, as in the
original. **To put the original's behaviour back**: remove `a_promise_the_table_keeps_nowhere` from
`salvage::contract_allowed`, and set the debrief record's `salvage_withheld` to `None`.

## gra5scn1 ends once its building is identified and its Mechs destroyed, both presets, 2026-12-19 — built, unflown

[ADR 0293](decisions/0293-gra5s-protect-is-closed-once-its-work-is-done.md), `RULE` version 144, both columns,
by the owner's word: "Yes, Classic too for GRA5" (as Classic carries mcc1's repair). A tester reported that
GRA5CAM1 never completes.

**In the original** `gra5scn1`'s player group holds a hidden, mandatory "protect the building" with no deadline,
and no record in its table ever marks it successful. A protect can only fail before its deadline, and both
builds end a mission in success only when every mandatory record has succeeded, so with the building identified
and the three Mechs destroyed the flight runs on for ever. Of the 18 such protects in the campaign it is the only
one the authors left unclosed. **Here**, in both presets, a control appended to the table marks the protect
successful once the other two records have succeeded, and the mission is won on that pass; destroying the
building first still loses it, as authored. A career saved before 144 takes it; a recording made before it
replays as flown. **To put the original's behaviour back**: `MERCS_OBJECTIVE_REPAIRS=corrected`.

## A Mech's heat-sink kind changes only by a kit or a design's switch, and the sinks are handed back, 2026-12-18 — built, unflown

[ADR 0285](decisions/0285-a-mechs-heat-sink-kind-is-its-own.md), both rulesets, no `RULE`. The
owner's decision of 18 December, after a tester upgraded a Mech to double heat sinks and could then fit only
singles.

**In the original** the upgrade kit turns every fitted single into a loose double, the downgrade kit leaves
each double as a fitted single, and with no sink fitted the first one placed decides the Mech's kind without a
word, so one single placed after the upgrade undoes it. **Here** a Mech's kind is its own: placing a sink never
changes it, and a sink of the other kind is refused with what to do named. In a career a kit changes the kind;
in a design's working copy, which holds no kits, a switch on the Whole Mech panel does. Either way every fitted
sink comes off and is returned as what it was, singles as singles and doubles as doubles. A kit therefore makes
no double, and a market stocks three doubles for each one the archive lists. A design that used the switch is
a version 4 file. **To put the original's behaviour back**: the ADR names the two functions and the market's
constant.

## A career's ferro-fibrous and endo steel slots are reserved and make way, 2026-12-19 — built, unflown

[ADR 0295](decisions/0295-a-careers-ferro-and-endo-slots-make-way.md), both rulesets, no `RULE`. The owner's
word of 19 December, that the design lab's reserved slots should reach a career.

**In the original** fitting the ferro-fibrous or endo steel kit opens an assignment of its 7 or 14 criticals by
hand, one at a time, and they stay where they were put, blocking an XL engine or a weapon; taking one out clears
the kind and returns the kit. **Here** the kit is bought and fitted as before, and fitting it reserves the slots
in one edit (centre torso, side torsos, legs, arms, never the head); they move aside for what the player fits,
and an edit is refused only at the whole Mech's limit. RETURN KIT on the Whole Mech panel hands the kit back.
Older saves and recorded co-op refits load and replay as they were made. **To put the original's behaviour
back**: the ADR names the functions.

## A net game seats a joiner's own Mechlab design, 2026-12-17 — built, unflown

Protocol 30 (no new `RULE`: a join and a server's option, not the simulation). The owner's decision of 17
December: "It's important that players can modify their mech in multiplayer and the mechlab is the way to do
that."

**In the original** a custom Mech built in the Instant Action Mechlab was sent to the other players before
launch ([netmech](behavior/netmech.md), *Players and Mechs*). **Here**, a joiner's hello carries his design;
a server started with `mercs-server --custom-designs` judges it under the Mechlab's rules on its own archive and
seats the Mech it derived in a free slot that flies the design's base, and every client builds that Mech. A
server without the option seats stock configurations only, as every server before, and refuses a design with
that reason; the page then offers FLY ITS BASE. **To put the earlier behaviour back**: start the server without
`--custom-designs` (the default).

## A hovercraft seat strafes, Enhanced, 2026-12-17 — built, unflown

[ADR 0283](decisions/0283-a-hovercraft-seat-strafes.md); `RULE` version 143 (one byte after 141's). Tester
feedback item 30: `sig2scn1` seats the player in a Pegasus hovercraft with no torso to twist.

**In the original** no actor has a sideways drive: A and D turn the Pegasus at 90 degrees a second, and its
pan limit of 0 leaves the mouse's horizontal and the pan keys doing nothing. **Here, under Enhanced**, a pilot
seated in a hovercraft (the Pegasus, and its co-op copies; no Mech, tank, aircraft or AI actor) has a sideways
drive: A and D (and the pad's left stick across) build a signed sideways speed along the pilot's left, the
heading unchanged; the look controls (the mouse's horizontal, keypad 4 and 6, the pad's right stick, the touch
look area) turn the hull; W and S drive as before, and forward and sideways together never ask for more than a
straight run. Its speed (half of full forward), build-up (a quarter second) and total are a look: the owner flew
them on 2026-12-18 and kept them, and the levers remain (`MERCS_STRAFE_SPEED`, `MERCS_STRAFE_BUILD` in seconds,
`MERCS_STRAFE_TOTAL`). Classic has none.
**To put the original's behaviour back**: `MERCS_HOVER_STRAFE=off`. **And the keys** (see the table below): no
default moved; in this seat A and D strafe and keypad 4 and 6 turn the hull.

## A weapon may be in several weapon groups or in none, set from a grid, Enhanced, 2026-12-17 — built, unflown

[ADR 0282](decisions/0282-enhanced-s-weapons-may-be-in-several-groups.md); `RULE` version 142 (a value of 129's
byte, no byte appended). Tester feedback item 29: as in MechWarrior Online and MechWarrior 5, one weapon may
belong to several groups, set with the arrow keys and Right Ctrl.

**In the original** a weapon is in one group (`ADD_WEAPON_TO_GROUP_1` to `_5` move it), kept with nothing.
**Here, under Enhanced**, a weapon's groups are a set of five, or none: a group key fires every weapon in its
group, a weapon in two held groups once; chain fire walks a group's own members; a cell cursor (weapon, group)
moved by the arrows puts the weapon in the group or takes it out on Right Ctrl; `\` flips the cursor's group;
the trigger fires the selected weapon's group (the cursor's when it is in several, the weapon alone when it is in
none); the alpha strike fires every weapon. The Mechlab's groups grid is a grid of toggles, and the set is saved
with the Mech (the `WGRP` chunk's version 2), launched (the launch codec's version 3) and flown in a net game and
co-op on protocol 30. Classic keeps one group a weapon. **To put the earlier behaviour back**:
`MERCS_GROUP_KEYS=together` (137's, one group a weapon). **And the keys**, defaults (see the table of keys
below): Right Ctrl, the trigger's second key before, is the grid's toggle; Left Ctrl stays the trigger. A profile
that had bound Right Ctrl or an arrow keeps its binding, and the grid's action comes to it unbound. Under rules
without shared groups the toggle's key fires the trigger, as Right Ctrl did.

## An AI actor in `target` turns its torso onto its target, both presets, 2026-12-17 — built, unflown

[ADR 0281](decisions/0281-an-ai-actor-in-target-turns-its-torso-onto-its-target.md); `RULE` version 141 (one byte after 138's).
The tester batch's item 27: on Crystal Storm "the artillery pieces often delay engaging the assault lance after
the player has found it, or fire at a thin rate".

**A recovery, listed because it changes play.** **Before**, an AI pilot
in `target` (closing on a target more than 350 m off) that was not of the
leading kind kept its torso where it was and fired only when its target
stood within ten degrees of its legs' heading. An emplacement's legs never
turn, so a turret or an artillery piece in `target` never turned its guns
and fired only when its target walked into ten degrees of its hull: on
`mcc3scn1` the first shell came 31 to 49 s after the lance was found.
**Here**, as in the original, every AI pilot in
`target` turns its torso by the bearing its legs are short by and fires by
the torso's bearing: the artillery's first shell comes 1.4 to 4.5 s after
the find. A recording made before 141 replays as flown; there is
no lever.

## A machine gun fires three rounds for each unit of its ammunition, Enhanced, 2026-12-11 — built, unflown

[ADR 0276](decisions/0276-a-machine-gun-fires-three-rounds-a-unit.md); `RULE` version 138 (one byte after 136's).
The owner on checklist 10, line 7.2: "could we perhaps have three tracers leave the MG barrel for each unit of
ammo spent to align with the audio of the weapon fire for clan MGs and regular MGs?"

**In the original** a machine gun fires one round a cycle and spends one
round of its bin for it. **Here, under Enhanced**, each unit of a machine
gun's ammunition fires three rounds: the cycle's round, then two more 20 and
40 ticks after it (an even stream, three every 0.33 s, beside the held loop's
shot every 0.12 s), each aimed on its own tick, each a third of the unit's
damage, the three summing to the unit's. Each round's critical attempts are
gated so a unit has the one round's chance of a critical (the expected
number rises about a tenth). One trigger event, one unit of ammunition, one
recycle, the heat, the sound and the weapon list as before. Classic keeps
one round. **To put the earlier behaviour back**: `MERCS_MG_ROUNDS=one`.

## A server can seat AI bots, which are seated again under regeneration, 2026-12-10 — built, unflown

[ADR 0269](decisions/0269-a-server-seats-ai-bots.md); no rule (a server option, off by default).
**In the original** there are no bots. **Here** `mercs-server --ai-bots N`
seats N AI bots after the pilots of a free-for-all MercNet match (`Bot 1`,
`Bot 2`..., each flying `--mech`'s list in turn), named and scored on the board
as pilots are, fighting each other and the pilots (ADR 0113's D11, `RULE` 136),
and, under the match's `--regeneration`, seated again six seconds after their
Mech goes down. A joining pilot takes a free pilot slot, never a bot's. A team
map refuses the option. **Without it** a server seats no bot, as before.

## A net game's bot turns on the pilot who hits it, both presets, 2026-12-10 — built, unflown

[ADR 0268](decisions/0268-a-net-game-s-bot-turns-on-the-pilot-who-hits-it.md); `RULE` version 136 (one byte after 132's).
The owner on checklist 8, item 32: "perhaps they should prioritize players over other bots if a player opens fire
on them".

**In the original** there are no bots, and each machine's AI saw its own
player as the other side, so the reactive acquisition (an actor attacked
turns on its attacker, if of another side) answered. **Before**, in a net
game every actor's own side is the same, so a bot never turned on whoever hit
it: it kept its target until one of them died. **Here** a bot struck by a
human pilot of another side (the net game's relations) turns on him within a
tick or two, before any bot whatever the object table's order, and stays on
him for 10 s after his last hit that lands; then it chooses its nearest as
before. A pilot of its own team is not taken. Single player is untouched.
A server seats AI bots only with `--ai-bots` (ADR 0269); the launcher's
`-Bots` are wire clients, pilots here, which the rule does not touch.
**To put the earlier behaviour back**: `MERCS_BOT_REACT=off`, on a server
`--bot-react off`.

## Classic's AI steers round a piece drawn open as round its box, Classic, 2026-12-08 — built, unflown

[ADR 0258](decisions/0258-classic-s-ai-probes-an-open-piece-as-its-box.md); `RULE` version 132 (one byte after 131's).
Lane tanks-ai's finding under `RULE` 123, which the owner flies in both presets; a question on his checklist.

**In the original** the AI's avoidance probe meets every scenery piece as the
box a shot meets, so an AI Mech steers round a tank on legs. **Before**,
under `RULE` 123 Classic's level probe, cast at the feet, did not meet a drawn
wall whose lowest edge is at the feet: at `mcc4scn1`'s and `mcc7scn1`'s tanks
an enemy Mech pushed at the central block for the whole run (12 of 24 runs).
**Here**, under Classic, the probe meets a piece `RULE` 123 or 131 draws open
as its old box, and the AI goes round it as the original's did (24 of 24);
the player and shots still meet it as drawn. Enhanced is unchanged (its raised
probe sees the wall, and its AI walks under). **To put the earlier behaviour
back**: `MERCS_OPEN_PROBE=drawn`.

## gra1's sea pier is met as it is drawn, both presets, 2026-12-08 — built, unflown

[ADR 0257](decisions/0257-an-open-box-s-floor-lowered.md); `RULE` version 131 (one byte after 129's).
The owner, checklist 5, D5, of `RULE` 123's next families: "Go on."

**In the original** `gra1scn1`'s piers collide as the box round their vertices,
deck to sea floor. **Here** `S_1PIERB` (the pier north of the boat, 17 by 88 m,
its deck 32.5 m up on two rows of piles) collides as it is drawn: a Mech walks
under its deck between the piles, a shot passes under it and stops on a pile,
and a Mech on the deck walks along it and off its end. `S_1PIERA`, on the
shore's slope, stays boxed: under its land end the deck's top is within the
support's 10 m of the ground, and a Mech walking or jumping under it would be
stood on it. **To put the box back**: `MERCS_OPEN_BOXES=2000` (`RULE` 123's
floor) or `boxed`.

## An AI Mech's reverse follows its walk cycle, both presets, 2026-12-08 — built, unflown

[ADR 0256](decisions/0256-an-ai-mechs-reverse-follows-its-walk-cycle.md); `RULE` version 130 (124's byte, value 2).
The owner (checklist 5, D3, of RULE 124): "Seems to be good, but we should recover that if we can also."

**A recovery, listed because it changes play.** **Before**, an AI Mech in
its charge or its unstick walked backward from its target on the update its
manoeuvre set the reverse byte (RULE 124). **Here**, as in both builds, it
drives on at its target until its walk cycle reaches the reverse node (a Kit
Fox about 0.4 to 2.0 s, an Atlas 0.8 to 2.8 s), then backs away at half
speed, and keeps backing a moment after the arm ends. A vehicle or aircraft
does not reverse at all (one actor in the 108 scenes, `bet5scn1`'s
aircraft). Over the 108 scenes, the player standing, the time inside 30 m is
unchanged (137 s against 136) and the time in contact rises from 3 to 32 s.
The player's own reverse is unchanged. **To put the earlier behaviour
back**: `MERCS_AI_BACKOFF=at-once`.

## Classic lands a scripted craft too, 2026-12-08 — built, unflown

[ADR 0243](decisions/0243-a-scripted-craft-that-lands-comes-to-rest-on-the-ground.md)'s amendment; `RULE` version 128 (no byte: Classic's column of 121's).
The owner (checklist 4, D12), whether Classic should land the craft on the ground as Enhanced does: "Yes."

**In the original** a DropShip that lands on a scripted path hovers 4.4 to
4.9 m over the plane where its path ends (both builds' end, *inferred*).
**Here**, from 128, Classic lands it as Enhanced does (the entry "A scripted
craft that lands comes to rest on the ground" below): on Classic's flat
floor `rec2scn1`'s four ships, `big1scn1`'s and `wol1scn1`'s two come down
onto the plane once their paths end. A Classic career saved before moves
with its column; a recording keeps the hover it was flown with.
**To put the earlier behaviour back**: `MERCS_LANDING=hover`.

## Classic's leading pilots tilt by the led pitch, the 8-bit build's, 2026-12-08 — built, unflown

[ADR 0240](decisions/0240-a-leading-pilot-leads-its-target.md)'s amendment; `RULE` version 127 (no byte: Classic's column of 118's).
The owner (checklist 4, D1): "Yes, the 8-bit build's tilt is good if that's what you recommend, that's what we'll do."

**A recovery, listed because it changes play.** From 118 Classic's leading
pilots (records 6 and 8) followed the 16-bit build: the torso panned by the
led bearing but tilted at the target's own centre mass. **Here**, from 127,
they tilt by the led pitch too, as the 8-bit build and Enhanced do. On flat
ground the two tilts all but agree (one row of sixteen moved in ADR 0240's
duel); they part where the target moves up or down, a Mech on a slope or in
a jump, where a Classic fight with a leading pilot is harder (ADR 0240's
amendment). A Classic career saved before moves with its column; a recording
keeps the tilt it was flown with.
**To put the earlier behaviour back**: `MERCS_AI_LEAD=bearing` (the 16-bit
build's tilt; `MERCS_AI_LEAD=classic` still means it too).

## A named craft flies its leg through the route table's waypoints, Enhanced, 2026-12-08 — built, unflown

[ADR 0248](decisions/0248-a-named-craft-flies-its-leg-through-the-route-tables-waypoints.md); `RULE` version 126 (one byte after 125's).
The owner (checklist 4, `sig3scn1`): "get it to fly a bit higher and properly in the middle of the canyon on it's way to Nav Alpha"; of the line down the canyon's centre: "That's what we'll use."

**In the original** an AI craft in go-direct flies straight at its goal's
bearing, bent only where its avoidance pass sees something at its height.
`sig3scn1`'s pirate DropShip (and `sig4scn1`'s) flies that line along the
canyon's right-hand wall to Nav Alpha, a wing inside the rock for 17.8 s in
the original's own canyon and 13.0 s in the remade one. **Here**, under
Enhanced, a craft the route table names flies its leg through the row's
waypoints first: the DropShip flies down the middle of the canyon, 140 m or
more from either wall, and reaches Nav Alpha (which ends the mission) 2.0 s
later. Its last waypoint is moved from the owner's (1663, -2500) to
(1636.5, -2612.7) so that it makes no turn over the canyon mouth's rise;
`sig4scn1`'s flies 7 m higher (33.35 m) over its own relief's hills. Classic
keeps the straight line.
**To put the earlier behaviour back**: `MERCS_CRAFT_ROUTES=straight`.

## An AI Mech in the charge or the unstick backs away, and arm 0 stands off by its pilot's record, both presets, 2026-12-07 — built, unflown

[ADR 0246](decisions/0246-an-ai-mech-backs-away-in-the-charge-and-the-unstick.md), [ADR 0247](decisions/0247-arm-0-stands-off-by-the-pilot-record.md); `RULE` versions 124 and 125 (one byte each after 123's).
The owner (checklist 4, `sig2scn1`): "the kit fox seems to charge directly into the player's mech".

**Recoveries, listed because they change play.** **Before**, an AI Mech in
its charge (manoeuvre 8) or its unstick (10) drove forward flat out at its
target, so it ran into the player again and again (twenty contacts in one of
his `sig2scn1` flights); and every AI actor's closing arm stopped at 150 m.
**Here**, as in both builds, the charge and the unstick walk backward from
the target at half speed, still facing it, until the arm ends; and the
closing arm stops at the pilot record's distance (200 m for record 1, 250 m
for record 5, 150 m for every other, and for every pilot under EASY). Over
the 108 scenes, the player standing, the AI Mechs that stay inside 30 m of
their target for 3 s or more fall from 40 to 13, their time inside 30 m from
855 to 137 s, their time in contact from 74 to 3 s. The original's Mech
walks forward a moment before its gait turns round (up to about two and a
half seconds); here it backs away at once, as the player's reverse does
(until `RULE` 130, below).
**To put the earlier behaviour back**: `MERCS_AI_BACKOFF=forward` and
`MERCS_AI_STANDOFF=flat`.

## A tank on legs is met as it is drawn, from both sides, both presets, 2026-12-07 — built, unflown

[ADR 0245](decisions/0245-an-open-box-collides-from-both-sides.md); `RULE` version 123 (one byte after 122's).
The owner, of `RULE` 120's next step on checklist 4: "Go on."

**In the original** a scenery piece of kind 0 or 1 collides as the box round its
vertices, so `iva2scn1`'s and `iva4scn1`'s spherical tanks on legs (87 by 96 by
83 m, open underneath 21.8 m up) and `mcc4scn1`'s and `mcc7scn1`'s (63 by 62 by
60 m, 14.1 m up) stop a Mech and a shot anywhere in their boxes, the 4,570 and
2,427 m2 under each tank with them. **Here** each collides as it is drawn: a
Mech walks under the tank between its legs and is stopped by a leg; a shot
passes between the legs and stops on a leg or the tank, from outside or from
inside (each triangle of a shell that is open is met from either side); a Mech
let down on the tank stands on its drawn top. Pieces whose openings reach the
floor, lower than 6.30 m, or with a roof a Mech under it would be stood on stay
boxed. **To put the original's box back**: `MERCS_OPEN_BOXES=boxed`.

## A sealed box is drawn down to 1,000 m2 of free floor, both presets, 2026-12-07 — built, unflown

[ADR 0244](decisions/0244-a-sealed-box-s-floor-lowered.md); `RULE` version 122 (one byte after 121's).
The owner, of `RULE` 120's next step on checklist 4: "Go on."

**In the original** (and under `RULE` 120 for a box holding less than 5,000 m2
of floor with nothing drawn over it) `out1scn1`'s domed block `S_BCNTR`,
`iva1scn1`'s slab `S_BWNDPR` and `gra1scn1`'s boat `S_1BOATB` collide as their
boxes. **Here** they collide as drawn, as `RULE` 120's DropShips do: a Mech
walks under the block's overhang (10.3 m up) round its base, beside the slab
over its low arms, and beside the boat to its hull; a shot passes where nothing
is drawn. **To put `RULE` 120's floor back**: `MERCS_SEALED_BOXES=5000`; the
original's boxes: `MERCS_SEALED_BOXES=boxed`.

## A scripted craft that lands comes to rest on the ground, Enhanced, 2026-12-07 — built, unflown

[ADR 0243](decisions/0243-a-scripted-craft-that-lands-comes-to-rest-on-the-ground.md); `RULE` version 121 (one byte after 120's).
The owner: "Yes" (checklist 3) to the task of the shot-down pieces that come to rest under the relief; the same fault where a player sees it is `rec2scn1`'s DropShips.

**In the original** a craft on a scripted path (a one-shot path task)
stops when the time of its last point but one has passed, its eased
position 4.4 to 4.9 m short of its last point, so a DropShip that lands
hovers over the plane it was authored on (*inferred*: not compared against
the reference game; Classic keeps it). Under Enhanced the relief stands the
ground over or under that plane, so of `rec2scn1`'s four ships two hung 4.4
to 7.0 m in the air and two stood 3.5 to 8.6 m in the ground; `big1scn1`'s
hung 2.93 m over level ground, `wol1scn1`'s two 4.50 m over their sheet,
and `lut2scn1`'s falling wing 9.42 m. **Here**, under Enhanced, such a craft
is held out of the ground on its last stretch and, once its path has ended,
comes on down at the speed it was coming down, easing over the last metre,
until its lowest point stands on the highest ground under it, upright; the
others of its feet stand up to 3 m clear on a slope. A craft that ends
higher than 10 m up, or flies level or climbs at its end, is left.
**To put the earlier behaviour back**: `MERCS_LANDING=hover`.

## An AI pilot with a mode fires its whole weapon group, both presets, 2026-12-07 — built, unflown

[ADR 0241](decisions/0241-an-ai-pilot-with-a-mode-fires-its-whole-group.md); `RULE` version 119 (one byte after 118's).
The owner (checklist 3, `tra3scn1`): Dead-Eye "only engages the trucks with his pair of LRM15 missile racks.
He never fires his medium lasers".

**A recovery, listed because it changes play.** **Before**, an AI pilot whose
record has a mode (records 2, 3 and 4: a pilot of that kind is in 62 of the
108 scenes) marked every weapon in range into one group, as the original
does, and then fired only the weapon under its cursor, so a pilot whose
cursor sat on a launcher that was reloading held its ready lasers. **Here**,
as in the original (`0x1006D4F2`, the group trigger such a pilot presses),
every ready weapon of that group fires on the press. Such pilots fire about
twice as many shots a minute (16.7 to 33.1 over the 62 scenes, the player
standing) and the player takes about a fifth more damage a minute from them
(192 to 230; a third more in the 39 scenes where one fires). Dead-Eye
destroys `tra3scn1`'s convoy with his four medium lasers from his place
beside the road. A pilot without a mode is unchanged, and so are the
player's own trigger and group keys. **To put the earlier behaviour back**:
`MERCS_AI_GROUP_FIRE=cursor`.

## An AI pilot of the leading kind leads its target, both presets, 2026-12-07 — built, unflown

[ADR 0240](decisions/0240-a-leading-pilot-leads-its-target.md); `RULE` version 118 (one byte after 117's).
The owner (checklist 3): "Yes" to "the AI does not lead its guns at all".

**A recovery, listed because it changes play.** **Before**, every AI pilot
aimed its guns at where its target stood, and fired within ten degrees.
**Here**, as in the original, a pilot whose record is of the leading kind
(records 6 and 8: 34 placed pilots in 23 scenes, 33 enemy Mechs and one
ally, and seven hireable pilots; none on EASY) swings its torso to where its target will be when the
shot arrives, from the speed of the weapon it has seated, and fires only
within one degree of that point. Every other pilot is unchanged. Classic
takes the target's own pitch for the tilt (the 16-bit build); Enhanced the
led one (the 8-bit build). **To put the earlier behaviour back**:
`MERCS_AI_LEAD=off`.

## A wreck with nothing left on it stops no shot, both presets, 2026-12-07 — built, unflown

[ADR 0238](decisions/0238-a-wreck-with-nothing-left-on-it-stops-no-shot.md); `RULE` version 117 (one byte after 116's).
The owner (his checklist, of `rec1scn1`): "it seems the hitbox of a destroyed mech can still be present and block shots aimed at a mech behind the position of the destroyed mech, despite it being long gone", and "Yes, classic too for the destroyed mech's hit volume."

**Before**, a destroyed Mech was struck by one box, its whole intact
chassis's, until something ran into it and scattered it: after every part
had been thrown off and nothing of it was drawn, it went on stopping shots
aimed at a Mech behind it to the mission's end. By the project's reading the
original resolves a hit from the node struck, and a thrown node is not there
to be struck, so the box was this project's (not read in the original's
code). **Here**, in both presets, a destroyed actor whose every flying node
has been thrown is no target for shots, beams, the reticle's ray and
convergence, the AI's line test or the net's hit views. It still blocks a
Mech that walks into it (and comes apart), the splash still reaches it, and
the AI still steers round it. A wreck with a part still on it keeps its whole
box. **To put the earlier behaviour back**: `MERCS_STRIPPED_WRECK=box`.

## An AI Mech keeps off the path of a ground vehicle it attacks, both presets, 2026-12-06 — built, unflown

[ADR 0237](decisions/0237-an-ai-mech-keeps-off-a-ground-vehicles-path.md); `RULE` version 116 (one byte after 115's).
The owner (his checklist, of `tra3scn1`): "ensuring that Dead-Eye keeps a minimum distance away from the path the trucks are moving on so that he doesn't comedically trample and walk on top of the trucks as he's destroying them", and "Dead-eye's standoff from the trucks can be an enhanced and classic fix."

**In the original** (most likely; the request and the arm are recovered) an
AI Mech whose target comes within 45 m asks for the unstick, a charge at it
at full throttle with avoidance off; against `tra3scn1`'s hover trucks, whose
box a Catapult steps onto, Dead-Eye ran the convoy down and walked on the
trucks. **Here**, in both presets, an AI Mech attacking a static carried along
the ground by a path task (`tra3scn1`'s trucks, `bet2scn1`'s armoured cars)
makes no such charge: its legs walk to a place 40 m off the vehicle's line on
its own side, a little ahead of the vehicle, while its torso fires. The convoy
takes longer to die (from beside the road about a truck every 14 s). Every
other target keeps the charge. **To put the earlier behaviour back**:
`MERCS_PATH_KEEP_OFF=charge`; `MERCS_PATH_KEEP_OFF_DISTANCE=<metres>` moves
the keep-off.

## A guided missile leads a walker up and down a slope, Enhanced, 2026-12-06 — built, unflown

[ADR 0236](decisions/0236-a-guided-missile-leads-a-walker-up-and-down-a-slope.md); `RULE` version 115 (one byte after 114's).
The owner (his checklist, of `mou1scn1`): "our Missile trackers don't properly compensate for targets that are traversing up or down a slope and so the seeking behaviour either over or undershoots targets in this scenario."

**In the original** the seeker is pure pursuit and reads no velocity; it lags
a walker on a slope as it lags a crossing one (Classic keeps it). Enhanced's
lead (`RULE` 100) read the target's velocity, and a Mech walking on the
ground has none upward (its height is snapped to the ground each update), so
a missile from 400 m passed 9 to 14 m under a Mech climbing a 35-degree slope
at 6 to 9 units a tick and 8 to 14 m over one walking down it at 6 to 11,
ending on the slope. **Here**, under Enhanced, a Mech or vehicle on the
ground is led by the rise of the face it walks on, and the same missiles end
on the body; the Enhanced HUD's lead marker leads him the same way. A Mech in
the air is led as before. **To put the earlier behaviour back**: `MERCS_LEAD_RISE=level`.

## A scripted ground vehicle rests on the relief, Enhanced, 2026-12-06 — built, unflown

[ADR 0235](decisions/0235-a-scripted-ground-vehicle-rests-on-the-relief.md); `RULE` version 114 (one byte after 113's).
The owner (his checklist, of `bet2scn1`): "the armoured cars are under the terrain relief, similar to other scripted vehicle paths in other missions, we need to override this so that they always sit on top of the terrain relief, not on the original ground-plane layer."

**In the original** a vehicle on a scripted path (a type 5 path task) is
put at its path's point, on the flat floor plane. Under Enhanced the relief
stands over that plane and nothing asked it under a path task, so bet2's
cars drove up to 19.35 m under a hill, med1's trucks 67.94 m, wol2's and
wol4's hovercraft 21.54 and 31.84 m, and they floated up to 33 m over the
basins. **Here**, under Enhanced, a path task that never rises 10 m over the
plane and has a solid collider rests on the relief where its node rides the
open plane: raised to it and pitched and rolled to its slope, its course and
timing the path's. A car on a deck, under a roof or in a tunnel keeps its
height. 20 tasks in 7 scenes move (bet2, med1, wol2, wol4, iva2, iva4,
tra3). Classic lays no relief and keeps the path. **To put the original's
behaviour back**: `MERCS_PATH_GROUND=authored`.

## The dish's arms and mount on mou1scn1 collide as they are drawn, both presets, 2026-12-06 — built, unflown

[ADR 0234](decisions/0234-a-slender-box-collides-as-it-is-drawn.md); `RULE` version 113 (one byte after 112's).
The owner (his checklist, after flying `mou1scn1`): "the collision volumes around the disk itself seem to be a bit janky"; to the fix: "We'll fix it for enhanced and classic." Of the mount: "Change it too."

**In the original** a box-kind piece collides, and holds a Mech up, as the
axis-aligned box round its vertices. The four arms that hold the dish's
mount are each drawn as a thin sloped slab, so each collides as the whole
box round its slope: a wall in the open air beside the drawn arm (his
Catapult was stopped there, 40 m from it), a floor up to 215 m over its
drawn top, and a volume every shot under the arm stops in. **Here** a piece
whose closed drawn mesh fills less than 4 per cent of its box collides as
its drawn triangles and is stood on by its drawn top; a Mech walks under an
arm, a shot passes under it and meets the slab. The mount the arms carry
(it rests on nothing but them, 230 m over the bowl; its box stood up to 72
m over its drawn top) collides as drawn too. The census of every box-kind
piece in the 108 scenes and the MercNet maps selects the four arms and the
mount and nothing else; every other structure collides as before.

**Back to the original's box:** `MERCS_SLENDER_BOXES=boxed`.

## A DropShip and the pieces like it collide as they are drawn, both presets, 2026-12-07 — built, unflown

[ADR 0242](decisions/0242-a-sealed-box-collides-as-it-is-drawn.md); `RULE` version 120 (one byte after 119's).
The owner, of the boxes that hold floor with nothing drawn over it: "Alright, we'll set that up as a task for
later", and "Yes" to it on checklist 3.

**In the original** a box-kind piece collides, and holds a Mech up, as the
axis-aligned box round its vertices. A DropShip (`V_BDROPC`, a dome on nine
legs, 83 by 80 by 82 m) stops a Mech on its whole box, 3,900 m2 of it under
the dome with 6.6 to 31 m clear, and every shot through the open air under
it. **Here** a piece whose every drawn shell is sealed (each opening at its
floor or under another of its shells) and whose box holds at least 5,000 m2
of floor with nothing drawn over it collides as its drawn triangles and is
stood on by its drawn top: a Mech walks under the dome between the legs (in
gra3scn1; in tra1scn1 the ground rises under the ship into the dome), a leg
stops it, a shot passes under the dome and meets the hull. The legs' tops,
13 cm under the dome, are seated into it in the collider. The census selects
the eight standing DropShips, wol2's and wol4's mound and rec1's and sur1's
hanging DropShip; every other structure collides as before.

**Back to the original's box:** `MERCS_SEALED_BOXES=boxed`.

## The lance is ordered from a radial overlay held on `B`, Enhanced, 2026-12-05 — built, unflown

[ADR 0231](decisions/0231-the-lances-radial-command-overlay.md); no `RULE`: the orders are the
list's, sent by the same path. The plan's section 3 and the owner's answer ("Radial only, and only
for enhanced mode. Hold B for the radial"); the look is his Claude Design board
(`docs/design/radial-command/`).

**Here**, in Enhanced, holding `B` opens a ring of six sectors round the crosshair (Command All,
Points 2 to 5, Change Formation); the mouse points; a click opens a point's six orders in the same
ring, with BACK where the pilot came from, and letting go of `B` sends the order under the pointer.
A tap of `B` leaves the ring open; the pad's View + R3 opens it with the right stick pointing, A
picking and B going back. **Two things the list did not do:** a destroyed lancemate cannot be
picked (the list let the pilot open its orders, and the runtime refused each one silently: its
state is 12), and Attack and Defend My Target read NO TARGET with nothing locked (the list offered
them, and the runtime refused them silently, with no report). **Classic** keeps the original's
list on a press of `b`, and its keys, exactly.

**Back to the list in Enhanced:** `MERCS_RADIAL=off`.

## An anti-missile system shoots down incoming missiles, both presets (Enhanced with its own odds), 2026-12-04 — flown, accepted

[ADR 0227](decisions/0227-the-anti-missile-system.md); `RULE` version 112 (one byte after 111's).
The owner (2026-12-04): "We do need to recover the AMS behaviour for as the original does it, (classic and enhanced) and tune for enhanced".

**A recovery in both presets, and Enhanced's own odds.** In the original an
`AMS` (the AS7-K Atlas and five other shipped Mechs carry one) fires by
itself at any missile closing on its Mech within 500 m from the other side,
and shoots down about three quarters of them in the air, without damage
(an Arrow IV it stops still bursts where it dies). This project had
fired it as a gun that stopped nothing. **Here**, Classic's AMS is the
original's; **Enhanced's** stops every Arrow IV and about half of an LRM or
SRM stream.

**The original's toggle** (`TOGGLE_AMS`, *Anti-missle suite engaged* and
*disengaged*) parks and wakes a pilot's AMS, on `SHIFT+G` here where the
original has `CTRL+a` (the owner: "a more sensible keybind might be
preferred since we now use the WASD keys for movement").

**Back to this project's rule before:** `MERCS_AMS=absent` (the original's
odds in Enhanced: `MERCS_AMS=recovered`).

## A guided missile turns less sharply in its last second, so a Mech on its jets can dodge it, Enhanced, 2026-12-04 — flown, accepted

[ADR 0226](decisions/0226-a-guided-missile-turns-less-sharply-enhanced.md); `RULE` version 111 (one byte after 110's).
The owner (2026-12-04): "reducing missile maneuverability just enough that a mech using it's jump jets can successfully juke an incoming stream of LRMs or an ARROW IV warhead would be perfect"; "Enhanced only"; "All except for Streak SRMs, which should remain nimble".

**A departure, Enhanced only.** In both original builds a guided missile
turns onto its target with a pull of about 0.95 times the angle it is off,
and Enhanced already aims that pull at where the target will be (`RULE`
100): an LRM stream or an Arrow IV then lands on a Mech that jets sideways
as surely as on one standing still. **Here**, under Enhanced, every guided
missile but a Streak's (an LRM, a NARC pod, a torpedo, an Arrow IV; the
player's, an AI's at him, another pilot's) steers as before until its last
second of flight, then turns with about a third of the pull. A Mech walking
or running straight is still hit; one that fires its jets sideways half a
second to a second before the salvo arrives makes three quarters of an LRM
stream miss, and an Arrow IV every time. The Streaks keep the original's
pull.

**Back to the original's rule:** the Classic preset, or
`MERCS_MISSILE_AGILITY=recovered`.

## An aircraft over a dip stays flying, and artillery stands on its ground, Enhanced, 2026-11-28 — built, unflown

[ADR 0221](decisions/0221-each-actor-rests-on-its-own-ground.md); `RULE` version 110 (one byte after 109's).
The owner (his checklist 35 notes): of `mcc5scn1`, "an hostile aircraft seems to destroy itself not long after mission start"; of `mcc3scn1`, "The Rebel Artilery units on top of the butte are each placed slightly above the ground". His answers: "RULE 110, Enhanced"; "Settle in the sim, Enhanced".

**A correction of this project's own departure, not of the original.**
Enhanced's relief ground (`RULE` 105) left an aircraft or a hovering craft
whose height its class sets unsupported over a relief basin: it stopped
steering, drifted away and was killed by a fall it never took when the ground
rose back under it, crediting its death to nobody (mcc5's STUKA, 29 s in, its
"Enemy aircraft destroyed" objective succeeding by itself). **Here** such an
actor stands on the plane, as both original builds stand it, so it flies and
fights.

**In the original** an emplacement stays at its marker's height: mcc3's three
artillery 0.79 m over the butte, lut3's three 6 m over their ground, one of
lut6's 0.77 m under it. **Here, under Enhanced**, each emplacement within 10 m
over its surface or 1 m under it is set on it at the start, its hit volume and
muzzles with it. tra2scn1's turret parked 4 km up stays there. Classic keeps
the original's heights.

**Back to the original's rule:** `MERCS_ACTOR_REST=before` (or the Classic
preset).

## A scripted flight goes over a mountain, not through it, both presets, 2026-11-25 — built, unflown

[ADR 0220](decisions/0220-a-flying-path-clears-the-terrain.md); `RULE` version 109 (one byte after 108's).
The owner (his checklist 30 notes, of `dou1scn1`): "the dropship flies directly through the mountains, that may be it's path in the original game, but we'll need to fix it for the enhanced version and possibly classic as well, as it reads like a bug"; asked how and where: "General rule", "Classic too".

**In the original** a scripted object is put where its path says with no
question asked of the ground, so a path authored through a mountain is flown
through it: `dou1scn1`'s carrier on a straight line 30 m up, half a minute
inside two mountains; `dom1scn1`'s under a summit; `lut4scn1`'s first fighter
into a hill and on through it. **Here** a path that flies and is authored
more than 5 m under a terrain sheet is lifted over it: the craft rises before
the slope (no steeper than 1 in 4), crosses 20 m clear of the rock under its
whole footprint, and comes back down to its authored line; its timing, its
heading and its end are unchanged. Those three paths are the only ones in the
archive it moves. Trucks, standing craft, a wreck that crashes into its hill,
spa2's carrier among its cages and every flight that merely passes close are
carried exactly as authored.

The carrier's black shadow sheet (the original's shadow, a sheet hung 30 m
under the hull) stays on the floor when its ship is lifted. A view that casts
real shadows, Enhanced's, does not draw the sheet at all (his checklist 31:
"we should remove it in enhanced mode"), on `dou1scn1`, `dom1scn1`,
`rec2scn1` and under the two carriers that stand over `rec1scn1` and
`sur1scn1`.

**Back to the authored paths:** `MERCS_PATH_CLEARANCE=authored`.

## A mountain's foot stands on the ground, both presets, 2026-11-23 — built, unflown

[ADR 0215](decisions/0215-the-floating-sheets-are-set-down.md); `RULE` version 108 (one byte after 107's).
The owner (his checklist 27 notes): "A few of myb1scn1's mountains (especially g-marker) are raised a bit too high above the ground relief [...] (same likely goes for the originals in classic)"; and "Yes" in checklist 28 to setting them down.

**In the original** some terrain sheets are placed wholly over their scene's
floor, and a Mech is drawn and stood on them there: range G 0.43 m up on
`med1scn1` and `myb1scn1`, `sur1scn1`'s six hills 0.28 m, range J 8 to 10 cm on
the out maps. At a low angle the foot hangs over the ground. **Here** each
group of touching sheets that hangs within a metre of the floor is moved down
until its lowest corner lies a centimetre over it, where the authors put the
sheets they did seat: 98 sheets in 16 scenes. A crater's ring on its apron, a
runway's lines over their strips, and everything a metre or more up (the
training runway, the mesas, the stations) stay where they are. Two ranges keep
part of their foot off the ground because their own models are not level: G's
`GB` and `GC` 15 to 16 cm, J's `JA` and `JC` 3 cm.

**Back to the archive's placing:** `MERCS_SHEET_FLOATS=authored`.

## An escort that has won its fight goes on, both presets, 2026-11-22 — built, unflown

[ADR 0214](decisions/0214-a-rule-taken-state-entry-clears-the-saved-slot.md); `RULE` version 107 (one byte after 106's).
The owner (his checklist 27 notes, on `myb1scn1`): "The dragon stands still and doesn't proceed to the next nav point, blocking progress on the mission."

**Not a departure: a difference from the original taken away, in both presets.**
Until this rule an AI attacked in the middle of a fight kept "what I was doing
before" after that fight was over, and its group's next order was dropped for
good; and a recon leader sent "home" after a fight was sent to a marker that
named nothing, and stood. `myb1scn1`'s escort did both and the mission could not
be finished. Read again from both of the original's builds, its state entry
clears that saved state whenever the rules move an actor on, and "home" is the
group's start marker. **Here** that is what runs now. It reaches every fight: an
AI that turns on a second attacker no longer comes back to the first once the
second is dealt with unless its rules send it, and takes its group's next order
as it comes.

**Back to the entry before:** `MERCS_AI_ENTRY=held`.

## The out maps' ground is the terrain made anew, Enhanced, 2026-11-22 — built, flown in checklists 25 to 27 behind levers, the default unflown

[ADR 0211](decisions/0211-a-sheet-made-anew-sits-in-the-grounds-cover.md), `docs/world-assets/terrain-anew.md`; no `RULE` version (the remade world is a flight's own, recorded with it).
The owner (checklist 27, question 4, should out1 to out4 with the remade terrain and the cover become Enhanced's default): "Yes."

**A departure, Enhanced only.** On `out1scn1` to `out4scn1` a game played
single player now stands on, shoots at and draws the craters and mountains made
anew (381 sheets a scene, in the original's footprints, their heights the
synthesis' own), with the ground's cover over the craters and the mountains in
the look he picked. The original's sheets are 20 to 160 triangles each and
angular; a Mech's footing on a crater's rim or a mountain's flank is therefore
not the original's there, to the metre. Classic keeps the archive's sheets, as
does a net game. A sheet made anew is also set on its scene's floor where the
archive places it higher against the floor than on the scene it was made for
(0.28 m on `rog1scn1`, `med1scn1` and `myb1scn1`, which are not default scenes).

**Back to the archive's ground:** `MERCS_WORLD_ASSETS=original`. The cover
alone: `MERCS_SHEET_COVER=off`; the mountains' look alone:
`MERCS_MOUNTAIN_LOOK=off`; the placing as the original's: `MERCS_SHEET_SEAT=off`.

## The DropShip of out3scn1 and out4scn1 stands where it is spawned, both presets, 2026-11-22 — built, unflown

[ADR 0213](decisions/0213-the-dropship-emplacement-stands-on-its-origin.md); `RULE` version 106 (one byte after 105's).
The owner (his checklist 25 notes): "the geometry of the dc dropship is offset substantially from where it's 'target lock' reticle resides and the geometry of the dropship is partly embedded in the terrain relief"; and in the session: "TURRETE can be moved to it's origin, classic too. It's likely a bug".

**A correction, both presets.** The "DC Dropship" of these two scenes is
an actor, the emplacement `TURRETE`, and the archive authors its model
93 m from the actor's own origin. Drawn as authored, its hull, its hit
volume and its guns stood 93 m from the spot it is spawned on, where its
group's nav marker stands and where the target box is drawn: on `out4scn1`
in the side of a terrain sheet, and under Enhanced on relief that nothing
held flat for it. **Here** it stands on its origin: the hull, what a shot
is tested against and where its shots leave from all move the 93 m
together. No other chassis is authored that way (the next furthest is
4.2 m), and none is moved. Whether the original itself draws the hull on
its origin or 93 m from it is not settled (the ADR says what a read of
its code would decide).

**Back to the archive's placement:** `MERCS_CHASSIS_ROOTS=authored`.

## A Mech coming down over a deep relief basin lands on the ground, Enhanced, 2026-11-21 — built, unflown

[ADR 0212](decisions/0212-an-actor-over-a-relief-basin-lands-on-the-relief.md); `RULE` version 105 (one byte after 104's).
The owner (his checklist 25 notes, flying `out4scn1`): "skating with the jump jets on some terrain and then going airborne can result in the player's mech entering a strange vertical offset state [...] we'll want to find the source of this bug and resolve it as a priority".

**A departure, Enhanced only.** The original's floor is a flat plane at
`y = 0`, and an actor with no surface within 10 m under it stands over
that plane. Enhanced's relief digs basins below the plane, so a Mech in
the air over one more than 9 m deep was caught standing on the plane, 9 to
15 m over the drawn ground: for one update over a basin 9 to 10 m deep,
then a second fall; for as long as it stayed over a deeper one. Its body
was drawn down on the relief while the camera and the cockpit stayed up on
the plane, so the chase view showed the Mech far below and the damage
doll sat low. **Here**, under Enhanced, such an actor's ground is the
relief under it: it falls until it reaches the ground and lands once, the
player's Mech, the AI's and a flyer's falling wreck alike. Where a surface
is within 10 m, nothing changes. Classic has no relief and keeps the
original's plane.

**Back to the original's rule:** `MERCS_ACTOR_GROUND=plane` (or the Classic
preset).

## A remade terrain sheet in the ground's cover, Enhanced, 2026-11-21 — a preview, off by default, unflown

[ADR 0211](decisions/0211-a-sheet-made-anew-sits-in-the-grounds-cover.md). Drawn only: nothing the simulation reads, no `RULE`.
The original draws a crater and a mountain in their own image, flat; Enhanced's remade sheets drew theirs by slope, apart from the ground's cover (ADR 0209) round them.
Under `MERCS_SHEET_COVER=on` a remade sheet whose image is the floor's own draws the ground's earth and cover on its shallow layer, and any other remade sheet eases into the ground's colour over the first 2.5 m above the floor.
A package's `remake.json` may also name its own steep band (`slope_band_degrees`), taken in place of the table's; no shipped package carries one.
To put it back: leave `MERCS_SHEET_COVER` unset (the default); `MERCS_SHEET_STEEP=<from>,<to>` overrides a package's band; `MERCS_WORLD_ASSETS=original`, or Classic, draws the original's sheets.

## A shot fired from a deep relief basin flies on, Enhanced, 2026-11-15 — built, unflown

[ADR 0210](decisions/0210-a-shot-in-a-relief-basin-meets-the-relief.md); `RULE` version 104 (one byte after 102's).
The owner (round twenty-five, on the LRMs that burst at the tubes on `wol1scn1`): "Enhanced only, RULE 104".

**A departure, Enhanced only.** The original's floor is a flat plane at
`y = 0`, and a shot under it with no surface within 10 m of it strikes
that plane. Enhanced's relief digs basins below the plane, so a Mech
standing in one more than 10 m deep fired from tubes under the plane and
more than 10 m over the ground, and its missiles (and a medium laser's
bolts, lower down) burst a metre or two over the pods a tick or a few after
launch. **Here**, under Enhanced, such a shot meets the relief under it
instead, and flies on as over any other ground: the player's shots and the
AI's alike. Where a surface is within 10 m, nothing changes. Classic has no
relief and keeps the original's plane.

**Back to the original's rule:** `MERCS_SHOT_GROUND=plane` (or the Classic
preset).

## LRMs and SRMs back on the original's cycles at tabletop's heat, PPCs at the original's bolt, Enhanced, 2026-11-14 — built, unflown

[ADR 0205](decisions/0205-weapons-paced-by-their-range.md); `RULE` version 103 (81's weapon pace byte takes 3; no byte appended).
The owner's answers to `docs/BALANCE_PROPOSAL_RANGE.md` (checklist 22): "L-B.", "S-A.", "P-B.", "G-A.", and of the LRM 5 "Keep it."

**A departure, Enhanced only, over the balance pass below.** The
original's LRMs fire on their own cycles (15.2, 13.8, 12.5 and 9.2 s for
the LRM 20, 15, 10 and 5) with no firing heat, the LRM 15's missiles 22
ticks apart and the LRM 10's 45, so an LRM 15 salvo out-damages an LRM
20's; its SRMs and Streaks fire every 6.5 to 10.0 s at 4 to 6 heat a
salvo; its PPC and ER PPC hit for 10 and the Clan ER PPC for 15. **Here**,
under Enhanced, the LRMs fire on the original's cycles with 6, 5, 4 and 2
heat a salvo (the balance pass's), and the LRM 15's and 10's missiles
leave 11 ticks apart as the LRM 20's do, so each salvo goes by its
launcher's size; the SRMs and Streaks fire on the original's cycles at
tabletop's heat (4 for a six-pack, 3 for a four-pack, 2 for a two-pack);
the PPCs hit for the original's 10 and 15. The AC/20 and LB-X AC/10, the
Gauss rifles, machine guns and pulse lasers are the balance pass's. A
table by catalog index (`mercs_sim::weapons::RANGED`) carries it over the
balance pass's; the records are untouched.

**Back to the original's rule:** the Classic preset, or
`MERCS_WEAPON_PACE=recovered`; `MERCS_WEAPON_PACE=rebalanced` is Enhanced
before this pass.

## No invisible floor or wall beside a turned piece, both presets, the campaign and the net game, 2026-11-13 — built, unflown

[ADR 0203](decisions/0203-a-turned-box-collides-as-it-is-drawn-on-a-mercnet-map.md); `RULE` version 102 (one byte after 101's).
The owner (checklist 21, of FREB): "invisible platforms that block weapon fire and can be stood upon by players along the sides of the bridges between the plateaus"; then "Classic too", "Yes, the campaign too" and, after the census, "Standing 26 now, moving later".

**A departure, both presets.** Both original builds collide with a
box-shaped piece turned off the world's axes, and stand a Mech on it,
over the whole axis-aligned box round it, not the piece it draws: an
invisible floor and wall beside it that stops shots and holds a Mech up.
FREB's turned bridge decks reached up to 29.5 m beside the deck; in the
campaign, 26 standing pieces in 8 scenes reached 1 to 15 m: `dow2`'s
landed DropShip, the fighters 420 m up in `lut3` and `lut6`, the tank
wreck and its turret in `lut4`, `mcc1` and `mcc5`, and `wol2`'s and
`wol4`'s low buildings, storage tanks and hangar blocks. **Here** such a
piece collides as the box along its own axes, which is what it draws, and
holds a Mech up only on its top, in both presets and in every net game.
Pieces that move along a path (vehicles, craft, a train; 24 in the
campaign) keep the original's box for now.

**Back to the original's rule:** `MERCS_TURNED_BOXES=world` (a flight; a
net game follows its ruleset).

## Launchers fired together add up, Enhanced, 2026-11-13 — built, unflown

[ADR 0204](decisions/0204-launchers-fired-together-add-up.md); `RULE` version 101 (one byte after 100's).
The owner (round twenty-two): "Several launchers fired together should actually stack up correctly, not do less than their sum in enhanced mode. Lets fix that."

**A departure, Enhanced only.** In both original builds the effect
spawner refuses a fourth live burst of one kind within 5 m, whoever fired
it, and a refused burst's splash never lands. Most of a missile's damage
is its burst's splash, so several launchers fired together at one Mech did
much less than their sum: two LRM 10s about two fifths less, five LRM 5s
about two thirds less, on a standing Mech. **Here**, under Enhanced, each
launcher's splash is what it would be if it fired alone, and a volley
does the sum of its launchers; the player's, an AI's at him, another
pilot's. One launcher alone is unchanged, and so is what is drawn: the
same bursts appear, and some of a volley's splash comes from bursts the
original's limit leaves undrawn.

**Back to the original's rule:** the Classic preset, or
`MERCS_SPLASH_CROWD=shared`.

## A locked missile leads its target, Enhanced, 2026-11-13 — built, unflown

[ADR 0199](decisions/0199-locked-lrms-against-dumbfired.md); `RULE` version 100 (one byte after 99's).
The owner (round twenty-two, of "Locked on LRMs seem to be doing less damage to a target than when they are dumbfired at a target and hit"): "Enhanced leads the target".

**A departure, Enhanced only.** In both original builds a guided missile
steers at where its target is now, with a pull too weak to catch a Mech
crossing its line: a locked LRM lands every missile up to about 7 m/s
across the line, half at 10, and none from 14.5 m/s, where a dumbfired
salvo aimed ahead of the target lands nearly all. **Here**, under
Enhanced, every guided shot (an LRM, a Streak, a NARC pod, a torpedo, an
Arrow IV; the player's, an AI's at him, another pilot's) steers at where
the Mech, vehicle or craft it is locked on will be when it arrives. The
pull and the let-go are the same; a target standing still, or one walking
straight at the shooter or away, is hit as before.

**Back to the original's rule:** the Classic preset, or
`MERCS_MISSILE_LEAD=pursuit`.

## A weapon fires from where the original's `MEK` join mounts it, as both builds, both presets, 2026-11-07 — built, unflown

[ADR 0178](decisions/0178-the-originals-mek-join.md); `RULE` version 98 (one byte after 97's, before 99's).
The owner (round eleven, of "Follow it? Three weapons change."): "Yes."

**A recovery, not a departure: it corrects this project.** Nothing on a
`MEK` weapon record says where it is mounted; its code among a location's
twelve critical codes does. Both builds scan every location with no break,
so the last location holding the code wins, and store a weapon found in a
leg as the side torso above it. This project took the first location and
kept a leg as itself, so five of the archive's 1,370 weapon records fired
from the wrong muzzle: the Naga Prime's two Arrow IVs and the CPLT-C3's
left one from the side torso instead of the arm, and the ASN-101 Assassin's
two small lasers from the legs instead of the side torsos. **Here** they
fire from the original's location. The Naga Prime is an AI in lut3scn1,
sig3scn1, sig4scn1 and wou1scn1; any of the three can be the player's by
`--mech` or a purchase. Criticals, a section's loss and the HUD's columns
do not move (they find a weapon by its code, or put a side's locations in
one column). `MERCS_MEK_JOIN=first` keeps this project's rule before, as
every recording made before 98 replays.

## A Mech slows going uphill and speeds up going down, both presets, 2026-11-07 — built, unflown

[ADR 0174](decisions/0174-a-slope-pull-free-of-the-frame-rate.md); `RULE` version 99 (one byte after 98's).
The owner (round nine): "infer what the math should be based on the 16-bit build behaviour then work out what a sensible modernization of that should be that isn't tied to the frame rate"; asked "Enhanced only, or Classic too?" (round eleven): "Yes for both Enhanced and Classic."

**A departure, both presets.** Both original builds add a slope term to
a walking Mech's speed. The 8-bit build's rounds to zero at every
playable frame rate, so its Mechs walk up and down hills at their
throttle's speed, as this project's did. The 16-bit build's is divided by
the frame's ticks, so how much a hill slows a Mech hangs on the frame
rate (28% of a half-throttle Catapult's speed at 20 degrees at one tick a
frame, under 1% on period hardware). **Here** the drive takes gravity's
pull along the heading's slope each tick, fought by its own half-second
response, past the original's limit (7.18 degrees, or the planet's where
it sets one): the same shift for every chassis and throttle, so a light
Mech loses a smaller share of its speed than an assault Mech, and never
past zero (a slow walk uphill stalls; a standing Mech stays put). On
iva1scn1's ramp (about 17 degrees, 0.8 g) an Atlas at full throttle walks
58.7 HUD kph level, 52.9 up and 64.9 down; a Commando 117.5, 111.6 and
123.6. A flyer feels none of it; the AI's turn gate reads the throttle,
not the pull.

**Back to the original's rule:** `MERCS_SLOPE_PULL=level` (the 8-bit
build's, no pull).

## A leaver's Mech stands through his rejoin grace; his score kept, the next pilot afresh, both presets, multiplayer, 2026-11-02 — built, unflown

[ADR 0127](decisions/0127-a-leavers-mech-stands-and-his-entry-is-kept.md); no `RULE` version (the server's, protocol 15).
The owner (2026-11-02): a leaver's Mech "stands through the rejoin grace";
his row of the kill matrix "kept for the end report, marked as having left
early", and the next player to join "gets a new entry of his own".

**A departure, both presets, net games only.** The original destroyed a
leaving player's Mech at once, with no attacker. **Here**, when his slot is
kept for him (60 s, `mercs-server --rejoin-grace`), his Mech stands where
he left it, silent (off the radar, walked through, no target), and is his
again if he rejoins; when the grace runs out it is destroyed with no
attacker, as the original's was, and his line on the board is closed and
kept for the end as "left early". The next pilot in his slot starts with a
whole Mech at the slot's start and a score of his own from nought. (The
original had no joining after launch, so the second half has no original
to depart from.)

**Back to the original's rule:** `mercs-server --rejoin-grace 0`: the
Mech destroyed as he leaves.

## A weapon goes with the part its muzzle hangs under, both presets, 2026-11-06 — built, unflown

[ADR 0167](decisions/0167-a-body-hits-torso-drawn-from-the-shared-stream.md), *A thrown part takes the weapons whose muzzles hang under it*; `RULE` version 95's second byte.
The owner (round nine, of bet4's SRM Carriers "able to keep firing weapons that have been destroyed"): weapons mounted under a part that has been shot off are destroyed with it, under both presets.

**A departure, both presets.** In both original builds a weapon is
disabled only through the section its critical code is assigned to (a
critical there, that section's loss, or the death), and its muzzle may
hang under another section's part. bet3's and bet4's SRM Carrier assigns
its SRM 6s to its arms and hangs every authored muzzle under its turret,
the right arm's part: when the turret is shot off the right SRM 6 goes,
and the left SRM 6 fires on from where the turret was. **Here** every
live weapon whose muzzle hangs under a part that is thrown is destroyed
with it, as a weapon in a lost section is: the carrier loses both SRM 6
with its turret (its machine gun authors no muzzle and is untouched). Of
the corpus's loadouts and chassis only the carrier is touched; no Mech
(ADR 0167's census).

**Back to the original's rule:** `MERCS_THROWN_MUZZLES=fire`.

## A missile that misses lets go and flies on straight, Enhanced, 2026-11-06 — built, unflown

[ADR 0163](decisions/0163-a-missed-missile-lets-go-enhanced.md); `RULE` version 94 (one byte after 93's).
The owner (round nine, of missiles that "sit still in space after having just missed a target for multiple seconds"): "a miss lets go".

**A departure, Enhanced only.** In both original builds a guided missile
(an LRM, a Streak, a NARC pod, a torpedo, an Arrow IV) is only ever turned
toward its target, never sped up, so one that passes its target is braked
as it turns round and then creeps back at under a unit a tick until its
life ends: a missile hanging in the air for up to three seconds (a
Streak's life) or four (an LRM's). **Here**, under Enhanced, once its
target is more than 90 degrees off its flight the missile drops the lock
and flies on straight at the speed it had, and ends as an unguided shot
does: on whatever it strikes, the ground, or the end of its life. A
missile on its way to its target, or one that strikes it, is unchanged.

**Back to the original's rule:** the Classic preset, or
`MERCS_MISSILE_LET_GO=crawl`.

## A slow walk-off is pushed clear of the wall, Enhanced, 2026-11-02 — built, unflown

[ADR 0128](decisions/0128-enhanced-pushes-a-slow-walk-off-clear-of-the-wall.md); `RULE` version 93 (one byte after 89's).
The owner: the simulation gives a slow walk-off "a small outward push so it lands clear of the wall", Enhanced only.

**A departure, Enhanced only.** In the original a Mech that walks off a roof
or a cliff keeps the speed it walked at and falls by the map's gravity, so
a slow one falls down the face and lands with its legs and body in the
wall. **Here**, under Enhanced, on the update it walks off it is given the
least outward speed, straight out from the face, that lands it its
collision radius clear of the face; a walk-off fast enough to land that far
out on its own is given nothing. Its fall takes as long as before.

**Back to the original's rule:** the Classic preset, or
`MERCS_WALKOFF_PUSH=recovered`.

## Raised tiers stand on the city's roofs, solid, Enhanced, 2026-10-29 — built, unflown

[ADR 0108](decisions/0108-enhanced-raises-solid-tiers-on-city-roofs.md); `RULE` version 82 (one byte after 81's).
The owner: "adding a few raised blocks on the roof tops and then placing these objects upon those tiers as well"; "the simulation will need to be aware of these also as the player needs to be able to stand on top of the blocks as well. It shouldn't impact the AI, the one exception being the building that the rescue helicopter lands on top of."

**A departure, Enhanced only.** The original's city roofs are bare and
flat. **Here**, under Enhanced, the roofs of bet1, bet2 and bet4 carry
plant plinths (2.4-3 m), machine rooms (7-8 m) and setback storeys
(12-14 m), about 310 a city, solid as the building under them: a Mech
stands on a tier, steps up onto a plinth, is stopped by a machine room
(all but the tallest) or a setback, and a shot stops on one, which counts as a
hit on the building. A player behind a tier on a roof is in cover from the
AI. No tier on the roof bet4's rescue helicopter comes down on.

**Back to the original's rule:** the Classic preset, or
`MERCS_ROOF_TIERS=bare`.

## Missiles fire faster and LRMs run hot, machine guns slow down, pulse lasers cycle slower, PPCs hit harder, Enhanced, 2026-11-07 — built, unflown

[ADR 0176](decisions/0176-enhanced-weapons-rebalanced-record-by-record.md), *The other weapons*; `RULE` version 96 (the same value as the autocannons' below, unreleased).
**Since `RULE` version 103** the LRMs, SRMs, Streaks and PPCs are the range pass's (above, ADR 0205); the machine guns and pulse lasers stay as here.
The owner approved `docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md` (the machine
gun's 0.5 a round on a 0.33 s cycle and the Clan ER PPC's 22.5 his
choices) and asked for it in round eleven, Enhanced only.

**A departure, Enhanced only.** The original's LRMs fire every 9.2 to
15.2 s with no firing heat, its SRMs and Streaks every 6.5 to 10.0 s, its
machine guns 1 a round eight times a second, its pulse lasers two pulses
every 0.22 to 0.91 s, and its PPC and ER PPC hit for 10 and the Clan ER
PPC for 15. **Here**, under Enhanced, every LRM fires a salvo every 4.0 s
with 2, 4, 5 or 6 heat a salvo (LRM 5, 10, 15, 20); every SRM 4 and 6
and Clan Streak 4 and 6 every 3.4 s, an SRM 2 every 2.8 s and a Streak 2
every 2.4 s (each salvo's ripple, damage and heat as recovered); a machine
gun does 0.5 a round three times a second; a small, medium and large pulse
laser cycles every 1.17, 1.29 and 1.39 s; the PPC and ER PPC hit for 15
and the Clan ER PPC for 22.5. The infernos, the standard and ER lasers,
Arrow IV, the torpedo, the flamer, NARC and AMS are as before. The same
table by catalog index carries it; the records are untouched.

**Back to the original's rule:** the Classic preset, or
`MERCS_WEAPON_PACE=recovered`; `MERCS_WEAPON_PACE=retimed` is Enhanced
before the balance pass.

## Autocannons hit harder by calibre, the Gauss offered to its reach and its ammunition inert, Enhanced, 2026-11-07 — built, unflown

[ADR 0176](decisions/0176-enhanced-weapons-rebalanced-record-by-record.md); `RULE` version 96 (81's weapon pace byte takes 2; no byte appended).
The owner approved `docs/BALANCE_PROPOSAL_BALLISTICS.md` ("your proposal
looks solid to me") and asked for it in round eleven, Enhanced only.

**A departure, Enhanced only, over the retiming below.** The original's
autocannons do 2, 5, 10 and 20 a round, and its Gauss rifles are offered
to 1,820 m and their ammunition explodes. **Here**, under Enhanced, every
AC/10 (plain, Ultra, LB-X, both builds) does 15 a round and every AC/20
28, at the retimed cycles; the Gauss rifles are offered only as far as
their slug flies (967 m); a critical hit on a Gauss bin empties it and
does nothing else (no damage, no explosion, the Mech stands); an
autocannon bin cooks off at its round's new damage. A table by catalog
index (`mercs_sim::weapons::REBALANCED`) carries it; the records are
untouched.

**Back to the original's rule:** the Classic preset, or
`MERCS_WEAPON_PACE=recovered`; `MERCS_WEAPON_PACE=retimed` is Enhanced
before this pass.

## Gauss and PPC fly three times as fast, autocannons cycle by calibre, Enhanced, 2026-10-26 — built, unflown

[ADR 0105](decisions/0105-enhanced-retimes-gauss-ppc-and-autocannons.md); `RULE` version 81 (a placeholder; one byte after 78's).
The owner: "The gauss slug is actually quite small in battletech lore ... and is accelerated by the rifle at immense speed"; "The autocannons in particular are a total mess in MW2. So I'm inclined to go with mechwarrior 5's balance approach"; then "we'll go with MW5's tier 1 autocannon cooldown times".

**A departure, Enhanced only.** The original flies a Gauss slug at 272 m/s
and a PPC bolt at 159 m/s, and cycles every autocannon in a quarter to a
third of a second. **Here**, under Enhanced, Gauss rifles and PPCs fly
three times as fast over a third of their lifetime (the same reach), and an
autocannon's full cycle (recycle plus cadence) is 0.6 s for an AC/2, 1.5 s
for an AC/5, 3.0 s for an AC/10 and 4.8 s for an AC/20, plain, Ultra and
LB-X alike, for the player and the AI. Every other weapon is as recovered.
The recovered records are untouched; the rule is laid over each mount's
class when the mission is built.

**Back to the original's rule:** the Classic preset, or
`MERCS_WEAPON_PACE=recovered`.

## Debris bounces off a roof, both presets, every map, 2026-10-25 — built, unflown

[ADR 0101](decisions/0101-debris-thrown-and-falling-at-the-map-s-gravity.md), section 6 (a placeholder amendment), R17c; `RULE` version 78 (a placeholder; one byte after R19s's 77).
The owner, told cards rise through spa3's cave roof: "Agreed, stop cards at the roof, but do so for both enhanced and classic, as it reads as a bug otherwise."; then: "Bounce actually. Gravity still applies on spa3 and other low gravity maps, so a piece of debris hitting the ceiling should subsequently come back down at the correct reflected angle."

**A departure.** Neither build asks what lies above a debris mover, so a
card thrown under scenery rises through it: on spa3, at the station's
0.3 g, out of the cave through the rock, the highest 1,269 m up. **Here**
a card, a thrown part or a wreck's piece rising into a face of the
scenery that points down bounces off it: its velocity mirrored about the
face, the speed along the face's normal halved as a landing halves it,
nothing drawn from the stream; a flat roof sends it straight back down, a
sloped one off at the mirrored angle, and it falls at the map's gravity;
a wall turns nothing. The census of every actor's start on all 108
scenes finds 12 where a card meets a roof: in spa3's cave the highest
card now turns back 80 m to 124 m up, under the cave's vault; on rec1,
mcc2, out1-out3, gra5, dou1, rec2, sur1, sig2 and sol1 a few cards meet a
structure's underside and come back down short; every other start is
unchanged. `MERCS_DEBRIS_ROOF=through` keeps both builds' rise through, as
every recording made before 78 replays.

## A lancemate ordered to shut down stays shut down when attacked, as both builds, both presets, 2026-10-25 — built, unflown

[ADR 0099](decisions/0099-the-player-attacks-what-his-shot-strikes-or-he-touches.md) section 6 (a placeholder amendment), R19s; `RULE` version 77 (a placeholder; one byte after R17b's 74).
The owner, of both builds' two other writes of the order flags: "Yes, build those too as a recovery."

**A recovery, not a departure: it corrects this project.** Both builds'
state change writes an actor's order flags to 1 when it enters state 11,
the state the Command Computer's *Shutdown* sends a lancemate to, and the
order then adds its own bits, so the lancemate holds the bit the reactive
acquisition refuses an actor on: it stays shut down whoever attacks it,
until he orders it again. This project never made that write, so a
lancemate he had shut down woke and turned on the first enemy to attack it
(in a scripted sig2scn1 watch: on the first tick, then destroyed in the
fight; under the recovery it stayed shut down through 4,762 ticks of being
attacked). Both builds also trim a member of his lance to the flags' low
two bits on entering any state but `attack`; this project reads only those
two, so that write changes nothing a lancemate does. A group a mission
holds in state 11 still wakes when attacked: its record rewrites the flags
after the change, in both builds and here. No actor in state 11 was
attacked in the corpus's 67 scenes, and his 49 flights replay exact with the
recovery (none of them has a lancemate). `MERCS_ENTRY_FLAGS=before` keeps
this project's rule before, as every recording made before 77 replays.
## big1's fighter 4 starts on clear ground and takes off cleanly, both presets, 2026-10-25 — built, unflown

[ADR 0098](decisions/0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md), section 4 (a placeholder amendment), R18d; `RULE` version 76 (a placeholder; a value of 60's spawn clear byte, nothing appended).
The owner on R18c's moves: "option B is fine as long as the craft has
enough clearance between the buildings to take off cleanly without hitting
anything. If furhter repositioning is required to achieve that outcome, do
it."

**A departure.** Both originals start big1's fighter 4 (a pirate
`AIRCRFTC`, group 5 alone) on Nav Beta's point, inside the plant's long
building `S_BNUCBA` (7.6 m), and lift it out through the roof in three
updates; here its climb at its rate held it inside for 211 ticks, rising
through the roof for over a second. **Here** a fighter that starts inside a
box or under a surface starts instead on the nearest ground from which its
whole take-off is clean: R18c's nearest clear ground, searched outward a
metre at a time, and from there its climb out along its ring (R18b's,
flown tick by tick, and once round the ring) passing nothing within its
own size (7.5 m). R18c's move B, 14 m west-south-west between the two
36.8 m cooling towers, does not: it climbs straight up 8.1 s between them
to 42 m, then its climbing turn passes the corner of the tower it heads
for 7.1 m from its centre. The spot found is 55 m east of its start, at
(164.9, -520.7) m, beyond the row of small plant buildings: it climbs out
along its ring at once and comes no nearer than 8.1 m to anything. Its
heading is as authored; nothing else moves (iva3's and iva5's DropShips
are left to their class's lift). `MERCS_FIGHTER_START=authored` keeps it
on Nav Beta's point, as every recording made before 76 replays.

## bet2's friendly tank goes on its way with its rounds, both presets, 2026-10-25 — built, unflown

[ADR 0093](decisions/0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md) section 9 (a placeholder), R15u; `RULE` version 75 (a placeholder; a fourth value of 66's tank drive byte, nothing appended).
The owner on bet2's tank: "It has a turret, so it should be aiming that at
the hostiles and fighting back while moving in the player's direction."

**A departure from both builds, mending the turret built for it.** Since the
disarmed LBT's flee holds (as both builds hold it), the tank's 31 s fight
spends all 20 of its AC10's rounds, and on its way its small laser never
reaches the LBTs trailing it, so the turret that fires back as it drives had
nothing to fire. **Here** each time its order sends it on its way its bins are
filled back to the rounds it was built with; its fight is unchanged. On its
way it then fires 19 to 20 rounds and, on Enhanced, destroys both LBTs left
by 56 s whether the player comes or not. `MERCS_TANK_DRIVE=fighting` keeps
the turret on what its fight left it, as every recording made at 66 to 74
replays; `held` both builds'. Swept at its rear as its front x1 to x2 in
quarters (the owner: "test it at 1.5x armour perhaps"), it still wins its
own fight in both presets, helped or not, so the columns stay four times;
a ration of its rounds (`armed:0.5` with `rear:1.75`) is the owner's option.

## Debris thrown and falling at the map's gravity, as both builds, both presets, every map, 2026-10-24 — built, unflown

[ADR 0101](decisions/0101-debris-thrown-and-falling-at-the-map-s-gravity.md) (a placeholder), R17b; `RULE` version 74 (a placeholder; one byte after R15t's 72, R18b's 73 appending none).
The owner's Q14b of stage 12: "Follow both originals."

**A correction, not a departure.** Both builds throw a debris card (a
burst's card, a thrown part, a wreck's piece) `1/m` as fast on a map of
gravity multiplier `m` and let it fall at the map's gravity, and a card
still in the air when its 1,810-tick slot ends is hidden while its mover
carries it on, shedding its smoke, until it rests. This project threw and
dropped every card as at 1 g on every map and dropped the mover with its
slot. 47 of the 108 scenes author another gravity: on the three stations
(0.3 g) a card now rises about 100 m, lands about 400 m out and is
mostly still flying, hidden, when its slot ends (the last at rest 78 s
after the throw, against 9 s); on out1-out4 (0.7 g) about 8 m, on the
28 scenes at 0.8 g about 5 m, on gra, wol (1.1 g), mcc3 and mcc6 (1.2 g)
2 m and 1.6 m, against 2.7 m at 1 g. spa3 throws at its 0.3 g: R17's
pace exception moves the actors alone. `MERCS_DEBRIS_GRAVITY=one` keeps
the 1 g throw, as every recording made before 74 replays.

## The fighters climb out along their ring, and over big1's held DropShip, both presets, 2026-10-24 — built, unflown

[ADR 0098](decisions/0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md), section 3 (a placeholder amendment), R18b; `RULE` version 73 (a placeholder; a value of 63's patrol byte, nothing appended).
The owner's Q15 of stage 12: "they should probably climb out as they're not VTOL designs".

**A departure, with R13's and R18's.** Under R18's rule a waiting fighter
lifted straight up off its field to its clear ring (1 to 3 s on big1, out2
and wol2, 24 s on dow2) before it circled. **Here** it climbs out along its
ring at its climb rate, a climbing turn, from the ground: out2's four,
wol2's two and big1's fighter 3 leave their fields at once and reach the
same heights on the same ticks. Where the climb from the field would pass
through something it first climbs straight up only as far as the climbing
ring from there clears everything by the fighter's own size: big1's fighter
5 9 m in 1.4 s (an 11 m structure beside its turn out), dow2's 54 m in
21 s (its crashed DropShip beside it, then 3 s of climbing turn), big1's
fighter 4, placed inside a building of the plant (`S_BNUCBA`, 7.6 m), as
before. **And over the held DropShip**: big1's DropShip, held 500 m to
639 m over fighter 5's field, now raises its floor to 646 m, so it climbs on
along its ring toward that (252 m when it is sent at 32 s with the player
idle at his spawn) and keeps the height while it waits, whether the DropShip
has moved on or not. `MERCS_CRAFT_PATROL=clear` keeps R18's straight climb,
as every recording made at 70 to 72 replays.

## bet2's three LBTs never flee, both presets, 2026-10-24 — built, unflown

[ADR 0093](decisions/0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md) section 8 (a placeholder), R15t; `RULE` version 72 (a placeholder; one byte after R19's 71).
The owner's Q3 and 3b of stage 12: "Could we perhaps have that one be a bit
braver in this instance? after all, it's a three on one scenario", and "We
need these three hostiles to not flee under any cirumstances, else they botch
the mission."

**A departure from both builds.** In both, an actor whose weapons are all gone
(destroyed, or every one that needs ammunition empty) draws its last resort,
and a vehicle always withdraws into `flee`: no mission table sends anyone to
flee, this is the only way. In bet2 the friendly tank's fire destroys one
LBT's three weapons about 14 s in, at about 70% of its armour, and it drives
off a kilometre and waits there, out of reach of the reaction that would turn
it back; chasing it took the owner's Classic flight a kilometre and a half
from the governor's car, which group 1's Mech destroyed meanwhile. **Here**
bet2's group 2 never draws it: a disarmed LBT stays in its fight beside the
tank (in every measured run the tank then finished it at 16.2 s).
`MERCS_LBT_FLEE=authored` keeps both builds' withdrawal, as every recording
made before 72 replays.

## The player attacks what his shot strikes or he touches, as both builds, both presets, 2026-10-24 — built, unflown

[ADR 0099](decisions/0099-the-player-attacks-what-his-shot-strikes-or-he-touches.md) (a placeholder), R19; `RULE` version 71 (a placeholder; one byte after R18's 70).
The owner's answer 4 of the night of 2026-10-23: "Yes."

**A stand-in retired, not a departure.** Both builds count the player as
attacking an actor, for the reactive acquisition that turns an asleep or busy
Mech on him, when his shot strikes it or he touches an opposing one, and keep
counting it until he strikes or touches another or dies. This project counted
only what lay under his reticle on a tick he fired, for that tick; so a shot
from outside the reticle, a ram, and **every shot at a powered-down Mech**
(the reticle's validators refuse one) turned nobody on him, and a shot under
the reticle that missed did. Now both builds' rule, in both presets.
**And a fleeing Mech is let go, as both builds** (R19r): entering `flee` sets
the order flag that the reaction refuses an actor on, which this project
never set, so under the lasting mark a Mech he had hit that ran out of
ammunition and withdrew was turned back on him every few ticks and stood
there, disarmed, instead of running.
`MERCS_PLAYER_ATTACK=aimed` keeps the stand-in (and the flag unset), as every
recording made before 71 replays.

## The fighters' smoke from behind their engines; a waiting fighter's ring clear of the ground, climbing to it first, both presets, 2026-10-24 — built, unflown

[ADR 0098](decisions/0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md) (a placeholder), R18; `RULE` version 70 (a placeholder, one byte after R17's 69).
The owner's Q8 and Q9 of stage 11.

- **The fighters' smoke** (a correction): both builds shed a class 8
  craft's trail from its model's own `(0, 0, -1000)`, behind its root,
  from the engines; this project read the model as facing the other way
  and shed it 10 m ahead of the root, at the tip of the nose ("coming from
  the nose of the fighters"). **Here** it leaves from behind the engines.
  `MERCS_CRAFT_TRAIL=nose` keeps the misread, as every recording made
  before version 70 replays.
- **A waiting fighter's ring clear of the ground** (a departure, with
  R13's circle; the owner: "ensuring that they fly above the standing
  height of the dropshop on the map? if that's what you mean then yes"):
  R13's circle began where the fighter waited, on the ground (every pirate
  fighter waits on its field and its controller lifts it while it circles)
  and, on dow2, through the 55 m crashed DropShip beside it. **Here** a
  waiting fighter
  circles only where it stands its own size (7.5 m) over the ground and
  scenery under its whole circle, climbing straight up to that first (1 to
  3 s on big1, out2 and wol2; 24 s on dow2, whose fighter is slow, to
  62 m). Scenery hanging above where it flies is over its ring, not under
  it: big1's held DropShip, 500 m over fighter 5's field, is not climbed.
  `MERCS_CRAFT_PATROL=aerodynes` keeps R13's circle, as every recording
  made at 63 to 69 replays.

## spa3's cave at the ground maps' pace, both presets, 2026-10-24 — built, unflown

[ADR 0097](decisions/0097-spa3s-cave-at-the-ground-maps-pace.md) (a placeholder), R17; `RULE` version 69 (a placeholder, one byte after G15r's 68).
The owner's Q2 of stage 11: "a rule change exception for both enhanced and
classic modes on that particular map".

- **Every actor in spa3's cave moves as on a 1 g map** (a departure, both
  presets, spa3scn1 alone). Both builds divide every actor's movement by
  its map's gravity at spawn (16-bit `0x10038545`, 8-bit `0x10028EEB`), so
  on the three stations, at 0.3 g, everything walks, runs and jets 3.33
  times as fast as on a 1 g map, and this project matched them: his
  Catapult at 40 m/s, the Commando at 60, a second of jets at a run 583 m
  in plan. **Here**, on spa3 alone, the division takes 1.0 g: 12, 18 and
  175 m, the acceleration with them (24.6 to 7.4 m/s²). Its falls, a
  jump's rise and hang (a second of jets still rises 74 m and hangs
  14.6 s), the turn and every shot are as before. spa1 and spa2 keep both
  builds' pace. `MERCS_SPA3_PACE=original` keeps both builds'; a share
  from 2 to 99 tries another.

## gra3's bribe taken at the DropShip: a deserter on Nav Alpha ends the mission failed, both presets, 2026-10-24 — built, unflown

[ADR 0094](decisions/0094-a-missions-end-written-down-and-its-verdict-shown-gra3s-two-endings-read.md)
(a placeholder), *gra3's bribe taken at the DropShip*, G15r; `RULE`
version 68 (a placeholder). The owner, of the Dread Legion's offer ("twice
what the combine is paying you if you return to your dropship, we'll take
it from here"): "if returning to the dropship at nav alpha without
destroying the two DC mechs doesn't successfully end the mission (with an
alternative outcome) that seems like either something we haven't recovered
properly, or an oversight on the developers part, in which case we may
need to author it anyway", then "Yes, fix the hole." **A correction of
both builds' table, in both presets.**

- **Both builds**: a pilot who turns back toward Nav Alpha before the ship
  is clear (the offer) and reaches it with the two Draconis Mechs alive
  ends nothing; the hidden "Clear the ship of Enemies" still holds the
  end. The bribe is paid only by failing otherwise (both Draconis Mechs
  destroyed, leaving the area, dying): `gra3cam1`'s award B, 4,000,000,
  twice its award A, and the bribe's debrief `gra3dbff`.
- **Here** that deserter on Nav Alpha ends the mission there, MISSION
  FAILED (outcome code 3): the bribe's debrief, award B, and 100,000 for
  "Destroy Draconis Support", which succeeds with the dust-off. gra3's
  group 0 record 10 waits on the turn back (record 4) in place of the two
  Draconis deaths, and an appended record fails it once the ship is
  cleared, so a deserter who goes back and clears the ship still wins at
  Nav Alpha, and destroying both Draconis Mechs still fails the mission
  at once, as both builds have them. No other scene's table changes.
- `MERCS_DEPENDENCY_REPAIRS=authored` keeps the table as both builds read
  it, as every recording made before version 68 replays.

## lut4's ravine group wakes on sight; wol1's defenders engage the rescue helicopter, both presets, 2026-10-24 — built, unflown

[ADR 0095](decisions/0095-lut4s-ravine-group-wakes-on-sight-wol1s-defenders-engage-the-helicopter.md)
(a placeholder), R16; `RULE` version 67 (a placeholder). The owner, on
lut4: "They should probably be powered up and engaging the player long
before they can be attacked by the player I should think"; on wol1: "I
think that they should, but only if they're not already engaging the
player, and at a sensible engagement distance", Classic too.

- **lut4scn1, both builds**: the ravine group 600 m west of the start (a
  Timber Wolf and two Hellbringers) is held by a record of kind `0x800`,
  whose state has no sighting rule: it sleeps until the record's 100
  seconds run out, however close the player comes, unless he shoots it
  (read in both builds; 169 of the archive's 215 holds are `0x400`, which
  wake on sight). **Here** it is held as a `0x400`: when the player, or
  any hostile, comes inside its 400 m it wakes and comes for him, each
  Mech taking its six to eight seconds to start; the 100 seconds still
  release it if nobody comes. **R16r** (the owner's "Yes"): lut4's two
  later waves (a Storm Crow and a Mad Dog; a Warhawk and two
  Cauldron-Borns), which both builds hold until the player has destroyed
  the wave before, and lut2's and lut5's timed waves (90, 160 and 210 s)
  wake on sight too, at their own 400 or 500 m; lut2's and lut5's stand at
  the mission area's edge, where the change is all but inert.
  `MERCS_HELD_WAKE=authored` keeps both builds' holds.
- **wol1scn1, both builds**: only Nav Alpha's pair is ever sent at the
  rescue helicopter, by the table's order, once the player has come within
  500 m of them; no Mech sights a static object. **Here** each of the three
  hills' Clan Mechs that is not engaging the player or his lance sights the
  helicopter inside its own sighting range (400 m at Nav Alpha, 500 m at
  Beta and Gamma), wakes if it is held, and goes after it; it lets the
  helicopter go once it is farther than that. **The helicopter is the
  lowest priority** (R16r: "the helicopter should be a low priority target
  to the enemy mechs compared to the player and their lance"): a defender
  never sights it while the player or a lancemate is inside its range, and
  one on it turns on either the moment he comes inside. A pilot who stays
  at his start now loses it at Nav Beta, at 160 s (Alpha's pair turn on
  him as they close; Alpha's charge still destroys its DropShip); one who
  takes each hill first keeps it, as does one who sets out up to 90 s late
  (170 to 500 of its 500 hit points), and its charges destroy both
  DropShips. `MERCS_CRAFT_DEFENCE=authored` keeps both builds'.
- Every recording made before version 67 replays under both builds' rules.

## A cheap test keeps an AI jump out of a narrow gap; bet2's friendly tank on its way fighting back, its rear armour as its front's, both presets, 2026-10-23 (the tank 2026-10-24) — built, unflown

[ADR 0093](decisions/0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md) (a placeholder), R15; `RULE` version 66 (a placeholder; 65 is D10's).
The owner's Q7 and Q6c of stage 11, and "Both."

- **The AI jump's landing, read cheaply** (R12's correction, now by a
  crude test: "A cheaper version is preferable. The math can be crude, as
  long as it gets the job done"). Both builds push an AI actor along its
  jet wherever it points. R12's rule refused a jet whose three-second
  forecast came down in a gap narrower than the actor turns in; **here**
  the landing is read off a straight line (its velocity and the jet's top
  speed on the jet's heading, two seconds, the first building face along
  it) and the gap there by the same probes, with no flight stepped. Over
  the corpus' 15,146 jet writes and the owner's three stage 11 bet3
  flights it latches every jet the forecast did; in his stage 10 flight it
  keeps bet3's Panther straight up at #30's corner, where the forecast let
  it jet into the alley (217 ticks there on its feet against 1,267).
  `MERCS_AI_JUMP=exact` keeps R12's forecast, as every recording made at
  62 to 65 replays; `anywhere` both builds' push.
- **bet2's friendly tank takes its order as it comes** (a departure, both
  presets: "it needs to get moving towards Nav Alpha"). Both builds hold
  it in the fight it turned to when its order at 31 s sends it toward the
  player's start (a record change moves no actor holding a saved
  excursion); in his flight it fled at 35 s and died at 50 s, 770 m from
  him. **Here** that order clears the excursion: it leaves for marker 9 by
  the player's start, beside Nav Alpha. **And it fights on its way** (R15s,
  the owner: "It has a turret, so it should be aiming that at the
  hostiles"): both builds hold fire in go-direct, so R15's tank drove with
  its turret silent. Here its turret, turning all the way round, fires at
  its attacker as it drives, its bins filled as it goes since R15u (the
  entry of 2026-10-25). `MERCS_TANK_DRIVE=held` keeps both builds';
  `ordered` R15's silent drive.
- **bet2's friendly tank's rear armour as its front's, both four times** (a
  departure, both presets, Classic as he confirmed: "double armour?", then
  "giving it's rear the same armour as it's front at a smaller factor
  makes more sense"). Its rear armour is authored 0 on five of its eight
  sections; here every section's rear takes its front's, then both four
  times, on top of the difficulty's friendly multiplier, never its
  structure. Three was the least with which a pilot walking at his pace
  straight for it reached it alive (105.6 s) and completed the secondary
  objective, the three LBTs destroyed while it lives, in both presets
  (192.7 s Enhanced, 206.1 s Classic). Ignored, it dies on Classic
  (369.0 s); on Enhanced it outlives 600 s (asked). R15's first build
  doubled it and R15r's took it twenty times (their recordings keep that).
  `MERCS_TANK_ARMOUR=authored` keeps both builds'; `doubled`, `rear:<k>` or
  a factor tries another.

## The debrief shows the mission's own text, laid out this project's way, both presets, 2026-10-24 — built, unflown

[ADR 0096](decisions/0096-the-debrief-shows-the-missions-own-text.md) (a placeholder), B16; no `RULE`.
The owner: "Yes it should." **The text and its table are now the
original's** (the scene's `DBFS` on a win, `DBFF` otherwise; a random
contract's two texts from the shell; the objectives table where the text
says `\q`): the screen before lacked them, and that gap is closed, not
registered. What remains this project's, as the briefing's pane is
([campaign-mission-result.md](behavior/campaign-mission-result.md), *The
debrief's text*):

- the second page (the news) is a NEWS tab beside DEBRIEF, not the
  original's one toggle, and is not offered when a text has no second
  page, where the original's toggle shows an empty panel;
- the pane scrolls rather than pages;
- the pay stays in the screen's Settlement column instead of being
  appended under the text, where the original's 355-pixel panel could cut
  it off;
- a text not on file is a line in the pane, not the original's box.

No lever: presentation only, and the same in Classic and Enhanced.

**B16b, 2026-10-24, a correction in both presets**: `bet4dbff` and
`big1dbfs`, the two texts their authors left without a `\q`, show the
objectives table at the end of their first page, where their siblings
carry it (the owner: "that sounds like an accidental omission"); both
originals show them without one. Lever: `MERCS_DEBRIEF_TABLE=authored`
shows them as authored. [ADR 0096](decisions/0096-the-debrief-shows-the-missions-own-text.md),
*B16b*.

## A flamer brings a Mech's heat no higher than 90, both presets, 2026-10-23 — built, unflown

## A flamer or a PPC brings a Mech's heat no higher than 90, both presets, 2026-10-23, the PPCs 2026-10-24 — built, unflown

[ADR 0092](decisions/0092-a-flamer-brings-a-mech-s-heat-no-higher-than-90.md) (a placeholder), D10 and D10b; `RULE` version 65 (a placeholder).
The owner's Q1 of stage 11: "we should set a maximum cap of 90 for how
high a flamer is able to bring another mech's heat. if the mech being hit
is at or above a heat level of 90, no additional heat may be added by the
flamer", and "Yes, classic too for the flamer's 90 cap."; and of the
PPCs: "Yes, cap them at 90 if so also. The nuke, no, if you get caught in
a nuke, that's probably it for you." **A departure from both original
builds**, in both presets.

- **The PPCs too** (D10b, the same `RULE` 65 byte): `PPC`, `erPPC` and
  `cerPPC` (weapon type 6) add their 3.5 a bolt only up to 90 and nothing
  at or above it, as the flamers do. Both builds add it at any heat. A
  bolt binds only on a Mech already above 86.5, so it binds on the player
  only where his own weapons have him near 90: over the 50 scenes with a
  flamer or a PPC at full throttle, 25 of the 102 PPC hits on him were cut
  (278.7 of 357.0 heat let in), none of the 181 on AI Mechs. Of the
  owner's 36 stage 11 flights, PPCs hit him in ten and never at a heat
  the cap cuts: all ten replay unchanged at version 65. The nuke's 50
  stays whole.

- **Both builds** add a flamer projectile's 3 to the Mech it strikes at
  any heat (16-bit `0x100114BA`, 8-bit `0x1000BF76`): 30 a trigger pull
  that all strikes, so a Flashman's flamer can take a Mech past 100 and
  into its severe band.
- **Here** a flamer's projectile (`FLAMER`, `cFLAMER`), whoever fired it,
  adds its heat only up to 90 on the Mech it strikes, counted with what
  that Mech's heat input already holds that update, and nothing to a Mech
  at or above 90. The 90 is the number the HUD shows: both builds' heat
  bar and dial draw the internal heat over 100, and this project's HUDs
  show it unchanged. The Mech's own weapons, its movement and terrain heat
  and the nuke's 50 are not capped: a Mech still passes 90 by its own
  doing. The infernos carry no projectile heat and their fire heats nobody
  (D9).
- **Measured**: one trigger pull on a Mech at 85 lets in 5.6 of 30 (its
  peak 90.0, against 114.4 before), at 90 0.6 (what it cooled between
  projectiles), at 120 nothing; held fire from cold holds the target at
  90 where it reached 135.6. Over the nine scenes with a Flashman (60,000
  ticks, full throttle) the player's peak fell from 144.7 to 102.6 (his
  own weapon's) and his ticks over 100 from 53,160 to 2,164; no flamer hit
  on an AI came near 90. In three of the owner's eight stage 11 spa3
  flights the cap binds on him (his 19:58:50 flight: 59 of 99 hits).
- `MERCS_FLAMER_HEAT_CAP=off` keeps both builds' rule for the flamers and
  the PPCs alike, as every recording made before version 65 replays;
  `MERCS_FLAMER_HEAT_CAP=<n>` (1 to 255) tries another cap.
  `MERCS_TARGET_HEAT_CAP` is the same lever by a name that covers the
  PPCs (the same words; it wins when both are set).

## A mission's verdict shown at its end in a direct launch, both presets, 2026-10-23 — built, unflown

[ADR 0094](decisions/0094-a-missions-end-written-down-and-its-verdict-shown-gra3s-two-endings-read.md)
(a placeholder), G15; a lever, no `RULE` byte. The owner, on gra3: "I
believe it is, but I can't verify as I don't see the mission result
screen."

**An addition.** The original shows a mission's verdict only on the
shell's debrief. A flight launched without the shell (the Fly scripts,
instant action) showed none: under Enhanced nothing at all, the message
bar being off the screen, and under Classic the original's *Exiting
Mission Area...* and *Press SPACEBAR...* banners. **Here**, in a direct
launch only, from the latch while the window stays: under the Enhanced
HUD a box at the frame's middle, *MISSION SUCCESSFUL* in green or
*MISSION FAILED* in red; under Classic's HUD the bar's line reads
*Exiting Mission Area... Mission successful.* (or *Mission failed.*). A
campaign flight is unchanged: its shell's debrief is the verdict. Every
flight's log also says how the mission ended, what decided it and the
debrief's lines (a log line, not a departure). The simulation and the
runtime's bar are untouched. `MERCS_MISSION_VERDICT=off` shows nothing,
as before. Not drawn in the headset's HUD.

## Every formation member at its authored side and heading, both presets, 2026-10-23 — built, unflown

[ADR 0091](decisions/0091-every-formation-member-at-its-authored-side-and-heading.md) (a placeholder), R14; `RULE` version 64 (a placeholder).
The owner: "I agree. Lets fix it now as it's own lane before the flight
build." **A correction of this project's misread**, which neither original
build shares, so this entry records where this project differed and no
longer does.

- **Both builds** place a group at its marker and every other member at
  its formation slot turned by the marker's heading, facing the slot's own
  heading, all in the archive's one frame (16-bit `0x1002A44B` /
  `0x1002A57C` / `0x10031EC9`, 8-bit `0x1001DFE0` / `0x1001E0E0` /
  `0x100240B0`). This project's world is that frame mirrored in `Z`, and
  from 2026-09-12 (`3383afee`) it took each marker into it but not the
  slot: **137 members in 51 scenes stood mirrored across their group's
  facing** (most 170 m from their place, gra3's DL Flashman 1,200 m, on
  the open floor east of the wreck instead of inside its other half),
  **142 in 49 scenes faced otherwise** (a slot heading of 0 facing 180
  degrees from both builds'), and **every campaign wingman sat in a
  mirrored seat** (211 of 214 seats on the other side, all 214 facing
  otherwise).
- **Here** the slot goes into the scene's frame with its marker, in both
  presets: every member, and both wingmen, stand and face where both
  builds put them (0 of 151 members and 214 seats apart; six scenes
  checked member by member against both builds' arithmetic on both
  archives). gra3's Flashman starts inside `TL1WREKA` on its floor, facing
  its open end. The start rules take the corrected starts as any:
  bet4's SRM Carrier no longer starts in a building, out1's Man O War
  starts 58 m inside its mountain and is moved 92 m clear, out3's other
  Dasher is the one moved out of its hill.
- `MERCS_FORMATION_FRAME=before` keeps the misread, as every recording
  made before version 64.

## The flying craft climb at their rate, circle while they wait and fly their course, both presets, 2026-10-23 — built, unflown

[ADR 0087](decisions/0087-the-flying-craft-climb-at-their-rate-circle-while-they-wait-and-fly-their-course.md) (a placeholder), R13; `RULE` version 63 (a placeholder; 61 is G13's).
The owner's Q4 and Q5 of stage 10 and "Yes, classic too".

- **The fighters' jumps** (a correction): both builds' class 8 controller
  steps a craft's height up to 300 units an update toward a height set by
  its throttle; this project took that per tick, so a fighter whose
  throttle drops as it turns climbed 27 m in 50 ms. **Here** a class 8
  craft climbs and falls at its full speed at the controller's ten degrees
  (6.5 m a second for the pirate fighters), nose up as it goes, and a
  collision lifts it no more than 3 m a tick.
- **A waiting fighter circles** (a departure): where both builds leave a
  fighter standing still in the air until its group sends it, **here** it
  flies a 200 m circle round where it stood, at its speed and height, and
  goes as before when it is sent. **So does a DropShip shaped for
  atmospheric flight** (the owner: "the dropships that are capable of
  atmospheric flight ... can run a patrol circle when idle also"; built,
  its models' classification for him to confirm): `DROPA` and `DROPZ`, the
  lifting-body DropShips, circle about 400 m round (200 m for a slow one)
  where the ground under the circle is clear, else hover; the large
  ovaloid ones, which only path tasks fly, never circle. sig1's two and
  rev1's `DROPA` and wol1's `DROPZ` circle; sig3's and sig4's pirate
  DropShip hovers in its valley as before.
- **The pirate DropShip flies its course** (a correction): both builds let a
  craft re-probe its way only every 90 ticks, and a DropShip at 74 m/s swung
  40 degrees past its clear heading each time, weaving down the valley to Nav
  Alpha. **Here** a flying craft re-probes at the player's 10.

`MERCS_CRAFT_CLIMB=update`, `MERCS_CRAFT_PATROL=held` and
`MERCS_CRAFT_COURSE=cached` keep the rules before, as every recording made
before version 63 replays.

## Classic's sol1 sky black, as the 8-bit build draws it; sol4's beacons out of step (Enhanced); the night read by the windscreens and the cockpit, 2026-10-23 — built, unflown

[ADR 0089](decisions/0089-sol1s-beacons-out-of-step-its-night-sky-and-the-rotor-about-its-hub.md)'s
amendment (a placeholder), E8b; no `RULE` byte, drawing only. The owner's
answers to E8's questions: "1. 8-bit build's black sky. ... 4. Probably
yes. 5. Yes, dim those too."

**A correction, Classic: sol1's sky is the 8-bit build's.** The 8-bit build
draws no dome and fills sol1's sky black (its palette's entry 96); Classic
followed the 16-bit build's blue day with clouds and a sun. Now Classic
looks up into black there: no dome, no stars. The arena's light is
unchanged (the 8-bit build lights sol1 as a day map; only its shading law
differs, as on every map).

**A departure, Enhanced: sol4's three beacons blink out of step**, as
sol1's four: one at the original's pace, two slower, none starting with
another.

**A departure, both presets: what reads sol1's night sky reads the night.**
Under Enhanced's night and Classic's black, the Mechs' windscreens reflect
the night's fill instead of the cloud sheet on the day's blue; the remade
cockpit's daylight goes by the dark sky (not the red fog) and it takes the
night arena's (sol3's) authored light instead of sol1's day; the frame's
fill and a pane's sky are the night's. The beacons' red light still reaches
the cockpit.

- Levers: `MERCS_ARENA_SKY=day` (the 16-bit build's day dome, now in either
  preset); `MERCS_ARENA_BEACON_APART=sol1` (sol4's beacons in step, E8's);
  `MERCS_ARENA_SKY_LIGHT=day` (the windscreens, the cockpit, the fill and a
  pane on the authored day, E8's).

## dom1's "inspect the Leader" tied to the Leader, mcc4's POW Barracks narrowed to the three barracks, both presets, 2026-10-23 — built, unflown

[ADR 0088](decisions/0088-every-record-deciding-at-its-first-evaluation-and-mcc7s-barracks-shown-when-they-fail.md)'s
follow-up (a placeholder), G14; a lever, no `RULE` byte. The owner: "tie it
to the leader", and "It should be narrowed to the 3 barracks, yes."

**Two corrections.** In both builds dom1scn1's hidden "inspect the Leader"
binds nothing (the Leader spawns with the mask every enemy of dom1 has,
which a discover cannot meet), so it is done at the first second and its
line is spoken as the mission opens. **Here** it watches the Leader and is
done, its line spoken, when you inspect him. And in Titanium mcc4scn1's
"Do not destroy POW Barracks" watches all 32 buildings of the camp, so
destroying any of them fails the mission; **here**, as in the 8-bit
original, it watches the three barracks. `MERCS_BINDING_CORRECTIONS=authored`
binds both as both builds.

## sol1's beacons out of step and its sky night (Enhanced); a rotor's blades about its hub (both presets), 2026-10-23 — built, unflown

[ADR 0089](decisions/0089-sol1s-beacons-out-of-step-its-night-sky-and-the-rotor-about-its-hub.md)
(a placeholder), E8; no `RULE` byte, drawing only. The owner's answers to
stage 10's Q6 ("I would prefer if the beacons were out of sync and that some
blink slower than the others. it's a bit much right now"; "Even if it wasn't
I think a night sky would be better for this scene") and Q16 ("the rescue
helicopter's helicopter blades are not quite centrally aligned in classic and
enhanced").

**A departure, Enhanced: sol1's beacons blink out of step.** Both builds
run the four beacons' face tasks on one clock at one pace, so they flash
together 3.8 times a second. Now each has its own pace and phase: one at
the original's, three slower (2.8, 2.3 and 1.6 a second), none starting
with another; face, halo and light follow it. sol4's three, and Classic,
keep the original's blink.

**A departure, Enhanced: sol1's sky through the roof is night.** The two
originals differ: the 16-bit build fills sol1's sky in `SKYGND.PAR`'s blue
(`64,64,255`) under a scrolling cloud sheet and a sun, the 8-bit build in a
palette entry its sol1 palette leaves black (and it has no dome). This
client followed the 16-bit build; now Enhanced draws a night sky there
(sol3's night fill and S10's stars), the dome's clouds and sun set aside.
The arena's light is unchanged. Classic keeps the 16-bit build's day.

**A correction, both presets: a rotor's blur and blades about its hub.**
The rotor discs' texture coordinates put the image's centre off the hub: a
texel on `AIRCRFTA`'s disc, three and a half on `S_1AHUEY`'s (the rescue
helicopter on bet4 and wol1), whose texels are moved by 189, three short of
whole repeats. Classic's blur sat off the mast (2.65 m on `S_1AHUEY`), and
Enhanced's spun blades orbited the hub as they turned. Each disc's texels
are now moved so the hub falls on the centre of what it draws.

- Levers: `MERCS_ARENA_BEACON_BLINK=together` (the original's blink; a list
  `3,5,4,7` of intervals sets each beacon's pace); `MERCS_ARENA_SKY=day`
  (the original's day dome under Enhanced); `MERCS_ARENA_SKY_STARS=<density>`
  or `off`; `MERCS_ROTOR_CENTRE=authored` (the authored texels, in both
  presets).

## mcc7's "Do not destroy POW Barracks" shown when it fails, both presets, 2026-10-23 — built, unflown

[ADR 0088](decisions/0088-every-record-deciding-at-its-first-evaluation-and-mcc7s-barracks-shown-when-they-fail.md)
(a placeholder), G14; a lever, no `RULE` byte. The owner: "If it's authored
as a hidden objective we'll keep it hidden until failed."

**A correction.** mcc7scn1's optional "Do not destroy POW Barracks" (group
0, record 15, bound to the camp's three barracks since G13) is authored
hidden and nothing in mcc7 shows it. Both builds keep a hidden record
hidden when it fails: the announcer posts no words for it, the objective
list skips it and the debrief leaves it out. **Here** it stays hidden while
the barracks stand, and the pass one is destroyed it is shown, failed, in
the objectives display, the HUD's list and the debrief. It is still not
spoken (its tokens are empty) and, optional, still does not fail the
mission. `MERCS_HIDDEN_FAILURES=authored` keeps it hidden, as both builds.
Beside it, the census of every record that decides on its first
evaluation (ADR 0088) changes nothing: its classes wait for the owner.

## spa3 and bet3 end when their enemies are dead: a mission record that bound nothing is answered, both presets, 2026-10-22 — built, unflown

[ADR 0084](decisions/0084-a-record-that-bound-nothing-is-answered-spa3-and-bet3-end.md)
(a placeholder), G13; `RULE` version 61 (a placeholder). The owner's
answers to stage 10's Q8 and Q15, both presets.

**A recovery.** spa3scn1's and bet3scn1's tables each hold an optional
"destroy" record whose key names a resource that places no actor
(`spa3ens2`, `bet3ens3`), so it binds nothing; the shown objective the end
waits on is granted only once that record and the real kills have all
succeeded. Both builds complete a record that bound nothing on its first
evaluation (a protect fails instead); this project kept it pending, so
killing every hostile never ended either mission (spa3 ran on until its
scripted nuke failed it at four minutes). **Here** both end as the last
hostile dies. Elsewhere the same rule completes such records in 18
campaign scenes at their first second; the one a pilot will notice is
**mcc1scn1**, whose two raiders beside the start (a Javelin and a
Commando) attack at once instead of standing 35 s, as both builds send
them (the mission is won both ways in both presets, flown).

**And a correction, both presets** (the owner: "probably a safe bet that
optional objectives shouldn't be failing at tick 1"). A protect that guards
nothing is not failed at once, as both builds fail it: it waits as a
protect with nothing lost. And mcc7scn1's "Do not destroy POW Barracks"
(and its hidden twin), whose key names `mcc7are1`, a copy of the camp the
scene never includes (the 8-bit build's archive includes it), is bound to
the camp's three barracks in the copy the scene does place, as the 8-bit
archive binds them: it fails only if a barracks is destroyed. `MERCS_UNBOUND_TARGETS=recovered` keeps both builds' rule,
`pending` this project's earlier one, as every recording made before
version 61 replays.

## A start inside any geometry begins clear of it; a start beside a building stands out in the road, 2026-10-22 — built, unflown

[ADR 0086](decisions/0086-a-start-inside-any-geometry-begins-clear-of-it-out-in-the-road.md)
(a placeholder), R12; `RULE` version 60 (a placeholder). The owner's Q4 and
Q15 of stage 10.

**A start inside a hill or a mountain (a correction, both presets).** Both
builds place an actor where its marker says without asking the world, and
the support lifts it onto a surface over it only within ten metres. On
Titanium's archive sig3's player starts 13.1 m inside a hill (`TL1WHAMO`;
the 1997 8-bit archive's marker stands 255 m east, outside it) and walks
out through it; seven AI actors in dom1, out1, out3 and tra1 start 12 to
49 m under the surface of the hill or mountain they stand in.
**Here** each starts at the nearest spot clear of every collider, on the
ground the support holds it on there, facing as authored ("We'll want to
fix that."; of Classic, "Yes, classic too."): sig3's player 3 m away on
the hill's slope, 10 m up, facing down it. A scripted nuke's invisible
anchor (spa3's "Boom" in the ice) is never moved, and gra3's DL
Centurion and Crab, authored inside the shipwreck (a hollow whose sides
are walls, its roof 220 m up), stay there ("They are meant to be inside the
shipwreck there, yes.").

**An AI jump kept from a gap it cannot turn in (a correction, both
presets).** Both builds' jump arms push an AI actor along its jet wherever
it points: bet3's Rebel Panther jetted into a building's side and dropped
into a 12 m alley, where it pressed for 13 s. **Here** a directional jet
whose forecast flight would bring the actor down in a corridor narrower
than its diameter and a metre each side is not latched: it goes straight
up instead, or brakes with the opposite jet, where that brings it down
clear ("Yes, I think that makes sense also."). It narrows bet3's case
(8 s in the alley rather than 13 in a replay of his flight) without
closing it. `MERCS_AI_JUMP=anywhere` keeps both builds' push, as every
recording made before version 62 replays.

**A start beside a building stands out in the road (a correction, both
presets).** R11's five starts inside buildings now stand in the middle of
the road in front of the face they leave by (at most 30 m out), not a
metre beside it: bet3's and bet5's Rebel Panther in bet3's main road
("lets perhaps place it out on a main road"), bet2's Jenner and bet4's
Armored Scout and SRM Carrier in their streets.
`MERCS_SPAWN_PLACEMENT=beside` keeps R11's start beside a building alone
(and leaves a start inside a hill where it is), as every recording made
before version 60 replays; `MERCS_SPAWN_PLACEMENT=authored` keeps both
builds' start.

## The flamer heats its target once per projectile; its fire heats nobody, both presets, 2026-10-22 — built, unflown

[ADR 0085](decisions/0085-a-splash-s-heat-reaches-no-mech.md) (a
placeholder), D9; `RULE` version 59 (a placeholder). The owner's flamer
note of 2026-10-22 ("taking the player's heat up to 180+ nearly
instantly"). A recovery, not a departure: this project departed, and now
does as both builds do.

Both builds heat the Mech a projectile strikes by its record's `+0x48`
once (a flamer's 3), and send a splash's heat to a field nothing reads, so
the persistent fire each flamer projectile sets on its target heats
nobody. This project delivered the fire's 1/64 a tick to the Mech it rode,
14.1 over its five seconds, so one trigger pull of a flamer (ten
projectiles, eight fires where the scene binds eight) heated its target by
143 rather than 30 and took it from cold past 100. **Here** a trigger pull
that all strikes heats its target by 30 over 37 ticks; the fire still
burns and rides its target, drawn as before. The nuke's blast heats
nothing either.
`MERCS_SPLASH_HEAT=delivered` keeps this project's earlier rule, as every
recording made before version 59 replays.

## Older Enhanced careers take the remade Mechs; a copied build finds them beside it, 2026-10-22 — built, unflown

[ADR 0083](decisions/0083-older-enhanced-careers-take-the-remade-mechs-and-packages-beside-the-exe.md)
(a placeholder), B14. No `RULE` byte and no `RULE` version: drawing only.
The owner's answers to stage 9's questions: Q22, "yes", and Q26, "yes, in
a later lane."

**An older Enhanced career loads with the remade Mechs.** Some Enhanced
careers were saved before B13 made the remade Mechs Enhanced's column
(`RULE` version 51). Those careers stored the archive's Mechs, which were
Enhanced's column then, so since B13 they have shown as a Custom
presentation. They now load with the remade Mechs and show as Enhanced.

This applies when the career's picture settings were Enhanced's in every
setting but the Mechs; its rules do not matter. These keep what they
stored:
- a career whose picture was Custom when saved;
- a Classic career;
- anything saved by B13's build or later.

`MERCS_MECHS=archive`, or the Options row off, still draws the archive's.

**The remade Mechs found beside the executable.** A build copied elsewhere
now finds the remade Mechs in a `remake` folder beside `mercs-client.exe`
(a copy of `assets/remake`), so it draws them with no launcher and no
source tree. The order is:
1. `MERCS_REMAKE` (the launcher's `-MechRoot`);
2. the `remake` folder beside the executable;
3. the build tree's `assets/remake`.

The log says once which one it used, or that it found none, in which case
every Mech is drawn as the archive's.

**Since B15 (2026-10-25) everything else the exe reads travels the same
way**: the shell's rooms, music, mission soundtrack, thunder and remade
world packages are found beside the executable (`shell-environments`,
`shell-music`, `soundtrack`, `thunder`, `world-packages`) after their
levers and before the build tree, and `tools/package-client.ps1` copies an
exe with all of them into one folder (ADR 0083's amendment). Nothing a
pilot sees changes; a copy without the tree no longer loses its rooms,
music and thunder.

## sol1's billboard drawn from its strokes with a halo, the space missions' moons and planets round, Enhanced, 2026-10-22 — built, unflown

[ADR 0082](decisions/0082-sol1s-billboard-drawn-from-its-strokes-with-a-halo.md)
(a placeholder) and [ADR 0074](decisions/0074-the-space-missions-celestial-images-remade.md)'s
amendment, P12. No `RULE` byte: drawing only. The owner's answers to stage
9's questions:
- Q4, on the billboard's 170 MB of video memory: "I don't want to be
  spending more than 50 MB of video memory on it (even that much would be
  very excessive honestly)."
- On a halo round it: "lets see how the billboard looksk with a halo after
  P12."
- Q16, the moons' shape: "Round."
- On P12's three questions: "yes to billboard halo at 0.55, yes round the
  planets too, the half-degree moon shift is fine."

**sol1's "Death or Glory" billboard (a departure, Enhanced).** It looks as
P11 drew it, written on and wiped off in red script, frame for frame. What
changes is how it is held:
- P11 made each of its 32 frames a 1,024-texel image, 170.7 MiB on the
  graphics card, made on a player's first sol1 flight (about a minute).
- The card now holds the strokes the frames are made of: 504 strokes,
  each with its first and last frame, and each frame's red by column. The
  shader draws the frame from them. That is 124,544 bytes, and nothing is
  made at load.
- The lettering's edge is sharp at any distance.

**The halo (a departure, Enhanced).** A soft red glow now lies beyond the
lettering's edge. It follows the words the frame shows, not the board,
and is as bright as each column's red. It is on by default at 0.55, as
he chose.

**The moons and planets (a departure, Enhanced).** spa1's and spa2's four
moons were painted a little taller than wide. Through the dome's faces,
as the deck sees them, they stood 1.28 to 1.41 times taller than wide, the
brown planet's moon 1.19, and the planets 1.01 to 1.11. Every one is now
drawn round on the sky from where the player stands. Each keeps its size
on the sky (the painted ellipse's area), its colours and markings, its
atmosphere and the dome's sun (Q15's crescents). Each keeps its centre
too, except three that move in to stay whole, atmosphere and all, on
their panel: one moon by half a degree, the blue planet by 0.77 degrees
(its halo was already cut straight at the panel's edge as S11 painted it)
and the violet planet by 0.37 degrees.

Classic keeps the archive's billboard frames (at full colour, K6) and the
archive's space panels, both unchanged.

- Levers:
  - `MERCS_BILLBOARD=frames`: P11's 32 frames, as before.
  - `MERCS_BILLBOARD_HALO=off`, or a strength from 0 to 1 (0.55 by
    default).
  - `MERCS_SPACE_BODIES_ROUND=painted`: S11's outlines, as before.
    `MERCS_SPACE_BODIES_ROUND=moons`: the moons round and the planets as
    painted (P12's first default).
  - `MERCS_SPACE_BODIES=archive`: the archive's panels.

## A destroyed static is gone, and a polygon is stood on only from above, both presets, 2026-10-22 — built, unflown

[ADR 0079](decisions/0079-a-destroyed-static-is-gone-and-a-polygon-is-stood-on-from-above.md)
(a placeholder), W15; `RULE` version 55 (a placeholder). The owner's notes
to stage 9's Q19 and Q18 ("So classic needs the fix too.").

**mcc1's destroyed walls (a recovery, both presets).** Both builds' removal
unlinks a destroyed object's node from the lists the world's collision and
the ground under an actor are found in, so nothing of it stops or holds up
a Mech; its destroyed form, if it has one, does what its own shape does.
This project still stopped a Mech at a destroyed wall section (the owner
pressed one 62 times on mcc1scn1) and stood one on its top. **Here** a
destroyed static is gone.

**spa3's cave walls (a recovery, both presets).** Both builds stand an
actor only on a face that points up; this project also stood one on a
downward face, so under spa3's overhanging cave walls an actor was lifted
onto a wall's underside, walked out through it and ended under the floor
(the owner, in both presets; an AI climbed to 46 m). **Here** an overhang,
a ceiling or a body's underside is never ground.
`MERCS_WORLD_COLLISION=before` keeps this project's earlier rule for both,
as every recording made before version 55 replays.

## A start inside a building begins beside it; Classic's AI turns to an obstacle's clear side and holds its course, 2026-10-22 — built, unflown

[ADR 0080](decisions/0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md)
(a placeholder), R11 and its follow-up; `RULE` versions 54 and 56
(placeholders). The owner's Q10 and Q11 of stage 9 and his answers on R11's
numbers.

**A start inside a building (a correction, both presets).** Both builds
place an actor where its marker says without asking the world, and five
markers in the archive stand inside a building: bet4's Armored Scout and SRM
Carrier, bet2's Rebel Jenner, and bet3's and bet5's Rebel Panther, 6.6 to
14.6 m inside; none is ordered to wait hidden. The original's first step
then pushes each out through a wall as it starts to move. **Here** each
starts beside its building instead, at the nearest clear spot, facing as
authored ("Start beside them under enhanced.", then "lets fix it for
classic too as it does sound like a bug to me"). `MERCS_SPAWN_PLACEMENT=authored`
keeps the original's start, as every recording made before version 54
replays.

**Classic's AI turns to an obstacle's clear side (a correction, both
presets).** Both builds turn an AI that meets an obstacle toward the
obstacle's own position, into it. **Here** the recovered avoidance pass
turns to the side that is clear, chosen as Enhanced's steering chooses it,
and, once the way ahead clears with its goal still behind the obstacle,
holds its course instead of being turned straight back into it ("we'll
treat this as a bug fix for Classic as well"; "Lets see how classic goes
with R10's 'hold the course while the goal is blocked' as well"); its crawl
and its probe's length stay the original's. Enhanced's steering already did
both. `MERCS_AI_SIDE=centre` and `MERCS_AI_HOLD=handed` keep both builds'
turn and hand-back, as every recording made before versions 54 and 56
replays.

## sol1's beacons much stronger and all four shown, its billboard glowing, Enhanced, 2026-10-22 — built, unflown

[ADR 0081](decisions/0081-sol1s-beacons-stronger-and-all-four-shown-the-billboard-glowing.md)
(a placeholder), E7; no `RULE` byte, drawing only. The owner's answers to
stage 9's Q1-Q3: "the beacons need to be much stronger still" (and, in the
session, "the beacons keep switching with the blink, as in both
originals"), all four shown "yes, enhanced only", the billboard's glow
"Yes".

**A departure, Enhanced** (beyond E6's, below). sol1's four corner beacons
(sol4's three) glow much more strongly: a wider, more opaque halo with a
whiter core and a faint bloom, and a red light 6 times E6's reaching
352 m rather than 120 (the owner's pick from E7's sheet; E7 built 3.5), so it reaches the floor and the arena's middle from
the walls' tops; still switching with the blink. **All four are shown**:
both builds place them unrotated, so their one face is turned one way and
the back-face test keeps two from inside the arena and two from outside;
now a beacon's face and halo are drawn from either side. And since every
beacon stands on a wall's top behind its inner edge, unseen from anywhere
under the arena's roof (E6's picture of the geometry both archives place;
the originals' own frames not seen), its halo is drawn
40 m nearer the eye, so from the floor all four glow over the corners' tops.
**sol1's "Death or Glory" billboard** is drawn at its own colours whatever
the light, as the beams are, rather than lit by the dim arena; the glow is
on the face, so it holds whatever draws the frames. Classic keeps the
original's beacons (no halo, no light, two seen from inside) and its own
billboard (the archive's frames at full colour, K6).

- Levers: `MERCS_ARENA_BEACON=<scale>` (1 or `e6` E6's strength; 6 by
  default); `MERCS_ARENA_BEACON_SIDES=one` (each beacon only from the side
  it faces, no pull: E6's and both builds'); `MERCS_ARENA_BEACON_PULL=<metres>`
  (the halo's pull towards the eye, 40 by default, 0 none);
  `MERCS_ARENA_BILLBOARD=lit` (the billboard lit by the arena, as before);
  `MERCS_ARENA_GLOW=off` takes all of it back with E6's glow. The first
  three with `MERCS_ARENA_BILLBOARD=lit` draw E6's picture.

## mcc1 ends without the optional meeting, an ammunition explosion's kill credited, three more DropShips unseen until they move, 2026-10-21 — built, unflown

[ADR 0078](decisions/0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md)
(a placeholder), G12; `RULE` version 52 (a placeholder). The owner's notes
and answers on stage 9, each in both presets.

**mcc1's ending (a correction, both presets).** Both builds hold a mission's
end on every objective authored mandatory, and mcc1scn1 authors "Rendezvous
with Rebel Mech at Nav Beta" mandatory and hidden, shown only once the
optional meeting at Nav Alpha is made. Skip the meeting and finish both
primary objectives, and both originals run on for ever. **Here** that
record no longer holds the end: the mission ends as the second primary
succeeds, whether or not the meeting was made, and the meeting still plays
out as authored when it is. `MERCS_OBJECTIVE_REPAIRS=authored` keeps the
table as authored, as every recording made before version 52 replays.

**An ammunition explosion's kill (a recovery, not a departure).** Both
builds credit the blast of a bin going up to whoever's blow set it off, so a
neighbour it kills is that shooter's kill, tally and salvage. This project
credited it to the exploding Mech, nobody's tally, until G12.
`MERCS_AMMUNITION_CREDIT=victim` flies the rule before.

**Three more DropShips (a departure, drawing only).** big1's, 500 m up for
171 s, and the one mcc4 and mcc7 share, 63 m up for 402 s, are not drawn
until their path tasks start moving them, as buz1's since G11.
`MERCS_HELD_CRAFT=drawn` draws all four from the start.

## The world's class 0 and 1 faces in their palette colour; sol1's beams and beacons glowing and its fog at 750 m, Enhanced, 2026-10-21 — built, unflown

[ADR 0076](decisions/0076-class-0-and-1-faces-in-their-palette-colour-and-sol1s-lights.md)
(a placeholder), E6; no `RULE` byte, drawing only. The owner's Q22 of stage
8 (sol1's "red coloured glowing laser beams (like a rave)" and "cycling red
lighting") and his answers after the sol1 read ("for classic yes. For
enhanced, Perhaps we can apply a more modern lighting technique ...";
"750 m smooth looks good to me for the sol1 fog. Lets lock that in.").

**A correction, both presets.** A class 0 or class 1 face binds no image,
and both builds draw it in a palette entry its word names; this project drew
all 2,953 of them (41 scenes) in an invented class colour, lit, so sol1's
laser beams were grey. Both presets now take the mission's palette: a class 0
face its entry (the beams red, (252, 12, 12)), a class 1 face its ramp's
entry in the full light (the placed vehicles and wrecks of the sig, mcc,
lut and iva maps mostly near black, as both builds draw them). **Classic
draws them as the 16-bit build does**: class 0 at its entry whatever the
light, class 1 stepped down its ramp by the face's light, at full intensity,
and a face task's face likewise (sol1's beacons full red in their blink).

**A departure, Enhanced.** Every other class 0 and 1 face is lit from its
colour as any face is. sol1's six beams and four beacons, and sol4's five
and three, glow: drawn at their entry whatever the light, with a soft halo
facing the eye along each beam and round each lit beacon, and **red light
cast on the arena** from two points along each beam and from each lit
beacon, so the floor, the columns and the Mechs take a red light that sweeps
with the beams and pulses with the beacons. Neither build glows or casts
any light from them. And **sol1's red fog runs to 750 m** on the smooth curve
(every other map keeps 1.25 km); Classic keeps the original's 500 m line.

- Levers: `MERCS_PALETTE_FACES=standin` (the stand-in colour, lit, no glow:
  the picture before E6); `MERCS_ARENA_GLOW=off` (no halo or light, the beams
  and beacons lit as the other faces under Enhanced);
  `MERCS_SOL1_FOG_TUNING=map` (sol1 at every map's range, 1.25 km).

## The remade ground drawn coarser with distance, cell by cell, 2026-10-21 — built, its sidecars built (L12b), unflown

[ADR 0077](decisions/0077-the-remade-ground-drawn-coarser-with-distance-cell-by-cell.md)
(a placeholder), L12 and L12b; no `RULE` byte, drawing only. The owner's Q15 of
stage 7: "We'll certainly want to do this."

**A departure** (from the remade ground as drawn since L10, itself a
departure; the original draws its own sheets' few faces). A remade terrain
sheet with level-of-detail sidecars is drawn by L13's cells, each cell the
view keeps at the level its own distance calls for: the full mesh within
500 m, morphing to a coarser level over 500-900 m and a coarser still over
1,400-2,200 m. Neighbouring cells meet edge for edge at any two levels
(their shared vertices never move), so no seam opens; within a cell the
morph is continuous, so nothing pops. Collision is the full mesh's, as
before. L12b built the sidecars for L10's 50 packages
(`imports/remake/world/l12/lods-20261021/packages`) and rebuilt sig2's
nine (`.../l12/lods-sig2-20261021/packages`). A flight that names those
folders draws them; one that names L10's folder, or W5b's for sig2, draws
the ground as before (W5b's older sidecars take the sheet's level in every
cell).

- Lever: `MERCS_WORLD_SHEET_LOD=off` (the launcher's `-SheetLod off`) draws
  the full mesh everywhere; `MERCS_SHEET_PARTS=whole` draws a sheet whole
  at the sheet's level, as before L13. Classic draws no remade sheet.
- L12d (2026-10-23, ADR 0077's L12d amendment): a cell drawn at the full
  level (within 900 m) hands the device only the 4 by 4 sub-cells the view
  or a shadow cascade keeps, the frames the same to the pixel with 9% (gra4)
  to 16% (lut4) less vertex work; `MERCS_SHEET_SUBCELLS=off` culls whole
  cells as before. `MERCS_SHEET_MORPH_STEPS=<n>` (off by default: `smooth`)
  rounds the morph to `n` steps so morphing cells merge into fewer draws;
  the picture then changes slightly where cells morph.
- L12e (2026-10-24, ADR 0077's L12e amendment): **the morph in eighths by
  default** (the owner's Q16 of stage 11, after a mou1 flight in eighths:
  "couldn't see any noticiable difference"); `MERCS_SHEET_MORPH_STEPS=smooth`
  gives W5b's continuous morph back. And the GPU world's views leave out
  the relief tiles a remade sheet covers a metre under it where no open
  border of a sheet lies nearer the eye (his Q18: "Yes, certainly"): his
  gra4 and lut4 flights draw 38-41% fewer relief triangles and 8% fewer
  vertex runs a frame, the frames the same to the pixel on every remade
  map's self-test (on his whole lut4 flight, one pixel in 4 of 4,683
  frames, where a sheet's own pinhole showed the relief and now the fogged
  sky); `MERCS_RELIEF_UNDER_SHEETS=drawn` draws every tile again. The shadow cascades, the panes and the image enhancement view draw
  every tile as before.
- L12g (2026-10-24, ADR 0077's L12g amendment; his Q10 of stage 12, "Yes,
  leave it out there too"): the shadow cascades cull a remade sheet by its
  own box, as the relief by each tile's, not by the archive's sphere; and
  leave out a covered relief tile that no ray from the light can reach
  without crossing a sheet first. Measured on every remade map, they leave
  out nothing and the shadow maps are the same to the texel: the relief's
  mask keeps the ground in the floor's plane under the mission's sheets, and
  the cascades never drew such tiles. `MERCS_RELIEF_UNDER_SHEETS=views`
  gives the cascades' passes before L12g.
- relief-cull (2026-11-15, ADR 0077's relief-cull amendment; round
  twenty-four): the views judge a covered relief tile by the open borders
  between the eye and it (any meeting, in plan, the hull of the eye and the
  tile's square, asked of a grid of them made once a map, after the eye's
  clearance from them) instead of a table of every open border's direction
  built each view, which cost the GTX 960 2.5 ms of CPU a frame under
  out1's 139 remade sheets (now 0.02 ms; lut4's 0.15 ms). The same picture
  (exact by L12e's argument; it leaves out every tile the table did and a
  few more; the self-tests' frames 0 px against the base on out1, lut4,
  sig1, med1 and bet1); `MERCS_RELIEF_UNDER_SHEETS=table` builds the table
  again.

## mcc1's and mcc2's lattice towers built as steel, Enhanced, 2026-10-21 — built, unflown

[ADR 0075](decisions/0075-the-lattice-towers-built-as-steel.md) (a
placeholder), V13; no `RULE` byte, drawing only. The owner's Q16 of stage 8:
"fine for classic, lets redo the lattice for enhanced, perhaps with real
geometry to get a better look as the lattice image was a cheap solution for
era computers".

**A departure.** The original draws the control towers' legs (`S_ATFBSI`,
mcc1scn1 one, mcc2scn1 two) and a destroyed tower's stump and thrown parts
(`SAATFBSI`, `SCFTFBSI`) as flat panels wearing a keyed lattice image (the
8-bit build; the 16-bit build draws no class 2 face), as Classic does here
since V12. Under Enhanced they are now **real steel**, built when the
mission loads from the archive's own faces: a standing tower's four panels
become L-angle legs with gusset feet and, on each panel, a top, a bottom and
a mid ring and an X of T-section members, measured from the image as the
archive lays it on the panel, their outer faces in the panels' planes (the
archive's silhouette); the stump's and the parts' faces become the image's
bars laid through their own texels, with depth. They wear the image's own
paint, opaque, and cast the modern shadow the keyed panels could not. The
GPU world draws them; the CPU stage keeps the keyed panels. Collision is
unchanged (the archive's box).

- Lever: `MERCS_WORLD_LATTICE=keyed` keeps V12's keyed panels under
  Enhanced. Classic always keeps them.

## The world drawn as far as the far ground, Enhanced, 2026-10-21 — built, unflown

[ADR 0072](decisions/0072-the-world-drawn-as-far-as-the-far-ground.md) (a
placeholder), L13; no `RULE` byte, drawing only. The owner's Q15 note of
stage 8 (bet4's buildings "don't actually render on-screen until the player
is about 500 m from them") and Q14 of stage 7 (gra4's DropShip "only appears
at a distance of about 850 m").

**A departure.** The original culls every placed body whose bounding sphere
lies past the mission's `VIEW` far distance, and every face whose corners
all do; on a map with no fog nothing hides the edge (bet4scn1 authors 500 m,
gra4scn1 800 m). Since L10 the terrain sheets are drawn whole under
Enhanced; **now everything else is too**: every building and placement the
view's sides keep, a path task's craft, the actors, the effects and the
dressing's trees (to their own reaches), fogged as the mission's fog reads,
so on a fogged map they stand in the fog's colour past its distance, as the
far crests do. Classic keeps the original's reach.

- Lever: `MERCS_WORLD_REACH=view` keeps the far distance under Enhanced.

**Not departures, and the pictures the same** (to 43 single pixels over
iva3's 24 review frames, thought to be the new draw order's; both presets): a
remade terrain sheet is handed to the device by the cells of it the view
can see, not whole, and a remade Mech the view cannot see is left out of
it; its shadow is cast as before. `MERCS_SHEET_PARTS=whole` and
`MERCS_REMADE_CULL=off` are the controls.

## Enhanced flies the remade Mechs where a chassis has one, thermal's glow at 1.5, 2026-10-21 — built, unflown

[ADR 0071](decisions/0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md)
(a placeholder), B13; `RULE` version 51 (a placeholder, appending nothing).
The owner's Q13 ("yes") and Q12 of stage 8, Enhanced only.

**The remade Mechs under Enhanced (drawing only).** The original draws its
own models; Enhanced's column now draws the remade model wherever a chassis
has a package (the Catapult, with its remade cockpit, and the Commando) and
the archive's for every other chassis, so a player without the review
launcher flies them. Classic keeps the archive's Mechs and cockpit. A
career saved before version 51 kept the Mech models it stored; since B14
an Enhanced one takes the remade (the entry above).
`MERCS_MECHS=archive` (or the Options row off) draws the archive's under
Enhanced.

**Thermal's glow at 1.5 (drawing only).** The cockpit's glow under the
thermal view through the glass (B12) is 1.5 by default, the strength he
chose, where B12 built 0.6. The original recolours the whole picture, as
Classic does. `MERCS_THERMAL_GLOW=0.6` gives B12's, `0` none.

## A wreck's blast credited to its killer, a wall's kill to the last to damage the Mech, 2026-10-20 — built, unflown

[ADR 0069](decisions/0069-a-wreck-s-blast-to-its-killer-a-wall-s-kill-to-the-last-to-damage-it.md)
(a placeholder), D8; no `RULE` byte. The owner's Q4 and Q5 of stage 8, each
in both presets.

**A wreck's blast (a recovery, not a departure).** Both builds spawn a dead
Mech's death blast and every pop of its burning wreck with its killer as the
owner, so when a Mech you killed blows up and its blast kills a neighbour,
that kill, its tally and its salvage are yours, and a chain of such deaths
stays yours. Before D8 this project credited them to the wreck itself,
nobody's tally, and a neighbour killed by the blast of **your own** wreck to
you; both builds credit that one to whoever killed you, and so does this
project now. `MERCS_BLAST_CREDIT=wreck` flies the rule before, the control.

**A wall's kill (a correction, both presets).** Both builds credit a Mech
that dies running into a wall, a building or the terrain to nobody. **Here**
it is credited to the last unit whose damage reached the Mech, else to
nobody, as a landing is since D7. `MERCS_COLLISION_CREDIT=nobody` keeps the
original's rule. The pay is unchanged: its kill bonus counts every enemy
destroyed whoever killed it.

## spa2's fighters fight as aircraft, buz1's DropShip unseen until it moves, 2026-10-20 — built, unflown

[ADR 0070](decisions/0070-spa2s-fighters-as-aircraft-and-buz1s-dropship-unseen-until-it-moves.md)
(a placeholder), G11; `RULE` version 49 (a placeholder). The owner's Q10 of
stage 8 ("yes") and his note on buz1's DropShip ("Yes, classic too."), both
presets.

**spa2's fighters at the station (a recovery, not a departure).** Both
builds ask the manoeuvre selection's jump gate of a Mech alone; this
project asked it of every class, so spa2's two fighters, attacking a static
on the station's deck, took manoeuvre 0 and its unstick, circled their
target, rammed each other to death (each credited to the other) and won the
mission for an idle player. **Here** they draw from the aircraft table as
both builds have them, attack the station and live until killed.
`MERCS_MANOEUVRE_GATE=every` keeps this project's rule before, as every
recording made before version 49 replays.

**buz1's DropShip (a departure, drawing only).** Both builds draw it where
its path task holds it, 801 m over the mesa for 181 s; **here** it is not
drawn until its task starts moving it. `MERCS_HELD_CRAFT=drawn` draws it
from the start.

## Spawns set on their ground, in both presets, 2026-10-20 — built, unflown

[ADR 0067](decisions/0067-spawns-set-on-their-ground.md) (a placeholder),
G10; `RULE` version 46 (a placeholder). The owner's note 1 of stage 7 ("we
should fix this either way"), the coordinator's call in both presets, to be
confirmed by him.

**A correction of both builds.** Both builds place a group at its marker's
height and let it fall: Titanium's archive raised gra1's, gra2's, gra4's,
iva3's and mou1's enemy markers 200 to 300 m and the `mis` scenes' player
start to 100 m, so 148 actors and players start more than 3 m up in 63 of
the 108 scenes. **Here** every ground actor and the player is set down on
the support under it before its first update, where its fall would have
landed it; flyers, DropShips and emplacements keep their authored height,
and spa2's Merc Mechs stay in their cages until G9's drop.
`MERCS_SPAWN_DROP=fall` keeps the original's drop, as every recording made
before version 46 replays.

## A splash reaches by the model's stored sphere, a landing credits the last to damage, a career's 2.0 becomes 1.0, 2026-10-20 — built, unflown

[ADR 0062](decisions/0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md)
(a placeholder), D7; `RULE` version 40 (a placeholder). The owner's Q4, Q5
and Q2 of stage 7, each in both presets.

**A splash's radius (a recovery, not a departure).** Both builds splash by
the effect model's stored bounding sphere, the farthest vertex from the
middle of the box round its vertices, measured from the burst's point to the
struck actor's origin: 564 units for a missile's impact, 1,906 for the death
blast. This project reached by the farthest corner from the model's origin,
893 and 2,113, until version 40. ADR 0036's wreck clearance reads the same
radii. `MERCS_SPLASH_SPHERE=origin` flies this project's before, the control.

**A landing's kill (a correction, both presets).** Both builds credit every
Mech's landing to the local player, whoever landed, so a unit that fell to
its death was the player's kill, with his tally and his salvage. **Here** it
is credited to the last unit whose damage reached it, else to nobody.
`MERCS_LANDING_CREDIT=player` keeps the original's rule. The pay is
unchanged: its kill bonus counts every enemy destroyed whoever killed it.

**A career's stored 2.0 (a load correction).** Every career saved before
version 40 that stored durability 2.0 takes 1.0, a Custom one included
(D6 moved only an Enhanced one), so armour never stacks on the difficulty.
A career saved at 40 keeps what it stores.

## The original's difficulty, in both presets, MEDIUM by default, 2026-10-19 — built, unflown

[ADR 0061](decisions/0061-the-original-s-difficulty.md) (a placeholder), D6;
`RULE` version 39 (a placeholder). The owner's option 1 after the stage 7
research: "medium as the default, old Enhanced careers' 2.0 becoming 1.0,
and the setting per career. is fine with me."

**The recovery (both presets, not a departure).** The original multiplies
front and rear armour once, at spawn, by its difficulty level: the local
player x4 at every level, a friendly actor x3/x3/x4 (EASY/MEDIUM/HARD),
everyone else x1/x3/x4; structure never, a static building never. The
player's heat dissipation is x1.4/x1.0/x0.9, and EASY clears every AI
actor's pilot record to record 0. Both builds, address for address. This
project carried none of it until D6; it now does, at MEDIUM by default in
both columns. Every fight is longer under Classic (the player 2.76 times the
authored armour-and-structure pool, enemies 2.17 times, against 1.00 before).
`MERCS_DIFFICULTY=none` flies this project's rule before 39, the control.

**Enhanced's doubled durability dropped** (a departure withdrawn). ADR 0014's
x2 on armour and structure is 1.0 in Enhanced's column too; the stepper is
Custom's extra factor over the level. An Enhanced career saved before 39 at
2.0 takes 1.0 when it takes MEDIUM, so its armour never stacks to x6.
`MERCS_DURABILITY=2 MERCS_DIFFICULTY=none` flies the old Enhanced balance.

**The level is kept per career** (a departure). The original keeps it in one
global file, `mw2dif.cfg`, chosen on one shell options page, and changing it
changes the next mission of every career; no save carries it. This project
keeps its rules per career in the `RULE` chunk, the level among them, chosen
on the Gameplay page; with no career open the page sets the level a new
career starts with. **The per-hit damage appearance divides each actor by
its own multiplier**, where the original divides every non-player by the
enemy multiplier, so a friendly actor on EASY looks less damaged there than
it is (not reproduced; the owner has not ruled on it).

## Classic takes the linear filter, the graded damage shade and the sorted effect depth, 2026-10-14 — built, unflown

- **Three of Enhanced's corrections are Classic's too**, on the owner's
  flight of `wave5-stage1c.exe` in Classic: "Classic mode still has weapon
  effects, smoke, explosions etc rendering through geometry and through the
  cockpit ... possibly just a setting in our harness 'classic' mode that is
  switched off that should be on for classic as well as enhanced mode."
  "Damaged part darkening seems to be missing in classic mode as well,
  likely another missing switch in the harness, don't forget this in future
  please. Also, the bilinear texture filtering is missing in classic mode,
  should be on too." They were not regressions: Classic's column kept the
  original's artefacts on purpose, and the review launcher's Classic block
  forced them. Now `Presentation::CLASSIC` takes the linear filter, the
  graded damage shade and the sorted effect depth, as Enhanced does; the
  entries *An effect no longer draws through the world* and *A Mech's parts
  darken as its sections are hurt* below, and *Images mip-mapped under
  Enhanced*, apply to both presets
  ([ADR 0019](decisions/0019-the-ruleset-switch.md), *Classic takes three
  corrections*).
- **Classic still draws the archive's images, the original's sky and the
  original's fog**, only sampled with the linear filter. Until now the
  nearest filter was what kept them (a routing key: under it no remade
  texture, material, remade or modern sky, horizon band, smooth sheet
  shading or modern shadow could draw); now Classic's look does, whatever
  the filter (`hardware::image_look::classic_images`, set from
  `dressing::classic_look`).
- **Mip-maps follow the machine's Graphics row** (*Mip-maps*, on by
  default), as the filter does: a Classic flight on a default machine is
  trilinear with anisotropic taps, not bilinear alone. The owner asked for
  bilinear; whether Classic should take one level whatever the row says is
  his question.
- **A career saved Classic before `RULE` version 22** loads with the
  three corrections; a Custom career, and any save of version 22, keeps
  what it recorded. A recording or a launch replays with what it
  was flown with.
- Levers, the original's as controls: `MERCS_TEXTURE_FILTER=nearest`,
  `MERCS_DAMAGE_SHADE=classic`, `MERCS_EFFECT_DEPTH=classic`; each moves its
  one thing, not the look's era (`Presentation::look_preset` and
  `dressing::classic_look` set the three aside).

## Classic's smoke and fire cards face the viewer, and its fire and billboard glow, 2026-10-14 — built, unflown

- **Both original builds draw the cards as fixed world faces**, each facing
  `-z` and culled from behind (16-bit emitter `0x10056EB6`, 8-bit
  `0x100410F9`; [effect-cards.md](world-assets/effect-cards.md)), so the
  `sig2scn1` smoke columns and the fire showed only from the south. The
  owner: "the cards don't rotate to face the player currently, I feel that
  they should (like other cards do)" and "Fire cards are also not turning to
  face the player, they should. Lets fix that." **Now each restored card
  turns about the vertical through its centre to face the eye**, its base
  where it is and level, its frames and periods unchanged, under both world
  renderers and the CPU stage, the crash smoke on its path included. It is
  never culled; straight overhead it is edge-on. A correction, wherever the
  cards are drawn (Classic, or `MERCS_WORLD_EFFECT_CARDS=recovered`); no
  lever.
- **The 8-bit build draws the fire cards and the billboard at full colour**:
  its textured faces go through the light-table row of their light level
  (`0x10001090` → `0x10050DC9`), each map's library names its table
  (`LTBL`: `STANDARD` on 45 maps, `FOG` on 23, `lut4scn1` and `mcc1scn1`
  among them), and both tables hold entries 16-47 at their own colour at
  every level. The fire's 8-bit frames use only 16-30, the billboard's 8,
  9, 10 and 47 (84% of its texels held). The 16-bit frames are hi-colour,
  lit like the ground, so the fire was as dark as the ground at night.
  **Under Classic the restored fire cards and the billboard are drawn at
  full colour** whatever the light (still fogged, as the 16-bit device fogs
  every face); the smoke stays lit (the owner, Q11: "This smoke looks ok").
  Q12's recommendation, not objected to.

## The opening fade falls evenly over two seconds, 2026-10-13 — built, unflown

- **The original's opening fade counts steps, not time**: the day clock's
  first stage asks 362 ticks (16-bit `0x1001F6F8`, 8-bit `0x100160B1`), and
  the fade takes that many ticks over the tick count of the frame it starts
  on, at least one step and twenty when that frame carries none (16-bit
  `0x1006B58D`, 8-bit `0x1005FF71`), one step a frame. At the original's
  steady 2.5 ticks a frame that is two seconds. In this client the stage
  frame often carries no tick on the desktop, so the black fell in twenty
  frames, fast and then slowly, and a stall there (the VR stand-in's first
  eye frame carried 64 ticks) cut it to five frames.
- **Now both presets fade evenly over 1.99 s of shown frames** (362 ticks
  at 5,494 µs) from the first stage, whatever the stage frame's ticks or
  the frame rate; a stall holds the black where it stands rather than
  cutting it short ([ADR 0019](decisions/0019-the-ruleset-switch.md),
  *The opening fade's even pace*). The owner: "it probably should be pretty
  smooth, so we might go against the recovered rule on that detail."
- Every other fade (the nuke's flash, the damage dips, light amplification,
  the stage changes) keeps its recovered step count; one that starts while
  the opening's black is still falling shows under it. The eight-bit look
  keeps the recovered pace. Presentation only: nothing reaches the
  simulation, a replay or a checkpoint.
- Lever: `MERCS_OPENING_FADE_PACE=recovered` restores the recovered step
  count (N15's opening, frame for frame); `even`, the default in both.

## A mission opens with a fade from black under Classic too, 2026-10-05 — built, unflown

- **Both builds run the opening fade**: the palette subsystem starts on
  the neutral slot 16, black (16-bit `0x1006B802`, 8-bit `0x100601C0`),
  and the day clock's first stage fades from it to the mission's base over
  362 ticks, about two seconds (16-bit `0x1001F6F8`, 8-bit `0x100160B1`).
  An eight-bit display shows that palette directly, so the original
  Mercenaries opens a mission from black. **Titanium's true-colour frame
  shows none of it** (the owner: "Titanium edition doesn't have the fade
  in from black, but the original game does"), and nor did Classic here:
  its read-back path shows no hold over a true-colour frame, so a Classic
  mission opened at full colour on its first frame.
- **Now both presets show the opening as Enhanced does** (N05's black-led
  fade, [ADR 0019](decisions/0019-the-ruleset-switch.md), *The opening fade
  in both presets*): black on the first frames, the black's weight only
  falling until the base is on display, a flash spawned in the opening
  carried as black. A departure from the Titanium reference toward the
  original Mercenaries, at the owner's request. Outside the opening each
  preset keeps its own path: under Classic the nuke's flash, the damage
  dips, light amplification and the stage changes are exactly as before.
- Presentation only: nothing reaches the simulation, a replay or a
  checkpoint. The eight-bit look on the software renderer is untouched.
- Lever: `MERCS_OPENING_FADE=off` opens at full colour under either
  preset, Titanium's look; `on`, the default in both.

## Frames drawn between two steps, 2026-10-03 — built, unflown

- **The original draws the state of a whole tick.** Its clock is a timer
  callback at 5,494 µs that adds one to two whole-tick counters (16-bit
  `mercsw.dll` `0x10069E94`, divisor `0x199C` set at `0x10015E86`; the
  8-bit build's `0x1004E5F0`, set at `0x1000F98E`), and each loop updates
  the world by the whole ticks since the last
  ([simulation clock](behavior/simulation-clock.md)), so no state between
  two ticks exists for its frame to show. Whether its renderer reads a finer
  clock for anything else was not traced. This client draws the last
  completed step the same way.
- **Interpolated** ([ADR 0046](decisions/0046-vr-through-openxr.md),
  section 6): the frame is drawn `alpha` of the way from the step before to
  the last, `alpha` being how far real time has run into the next step;
  every Mech's place, heading, pitch and torso, and the camera with them,
  then move by the time that passed rather than in whole steps, at a lag of
  up to one step (5.5 ms). Presentation only: the blended poses are written
  back to the step's own after the draw, so the simulation, its effects
  viewer, the replays and every checkpoint are unchanged.
- **On in VR, where it is needed** (90 Hz against the simulation's 182 Hz
  beats between one and three steps a frame), **off on the desktop by
  default**, so a desktop frame is the one it was.
- Lever: `MERCS_INTERPOLATE=1` on the desktop, `=0` off in VR.
  `MERCS_VR=1` (or `stand-in`) is VR itself, off by default.

## The head in the cockpit, in a headset, 2026-10-04 — built, unflown

- **The original has no VR**: its cockpit view looks from one eye along
  the torso, the glance (keypad 7 and 9) and the hit, landing and collision
  jolts turning and moving that eye (`0x10022B1A`;
  [external-camera.md](behavior/external-camera.md), *Mode 0*).
- **In a headset the head is tracked and the world locked**
  ([ADR 0046](decisions/0046-vr-through-openxr.md), section 10): the
  located head, against a recentred reference, turns and moves each eye
  within the cockpit's own frame, its lean held 10 cm inside the remade
  cockpit's walls.
- **Under VR the jolts throw the cockpit round the head, never the view**
  (the owner's rule): the interior, the dash, the canopy and the pilot's
  own Mech are thrown as the desktop's view shows them, and the world's
  direction does not move. The walk's bob already bounces the cockpit about
  a smooth eye on the desktop. **The glance and free look turn nothing in
  the headset** by default; the head does the looking. **The HUD is off in
  the headset** until V5 floats it.
- Presentation only: nothing of the head reaches the simulation, its
  effects viewer, a replay or a checkpoint; the desktop is unchanged.
- Levers: `MERCS_VR_JOLT=view` (the jolt on the view), `MERCS_VR_GLANCE=add`
  (the glance and free look kept), `MERCS_VR_BOB=eye`,
  `MERCS_VR_LEAN=free`, `MERCS_VR_HUD=on`. Keypad 5 recentres the head (the
  key table, below).

## The status HUD follows the head in a headset, 2026-10-05 — built, unflown

- **The original has no VR** (the entry above), so it has no rule for where
  a HUD floats in a headset. V5 floated the Enhanced HUD's instruments on
  a plane fixed to the cockpit, 2 m ahead and 80 degrees wide; the owner
  flew it and asked for the HUD to be "attached to the player's head as
  they look around ... overlayed on top of everything else (like a real
  fighter pilot HUD system works)".
- **In a headset the status HUD is placed in the head's axes**
  ([ADR 0046](decisions/0046-vr-through-openxr.md), section 15): straight
  ahead of the middle between the drawn eyes, rolling with the head, at a
  saved distance and width (by default 10 m, the owner's pick of
  2026-10-12, and 55 degrees, his pick from N06's suggested 50 to 60
  since N15; held within 0.5 to 10 m
  and 20 to 100 degrees), drawn over the scene and the cockpit. **The reticle, the target box and the lead marker do not follow
  the head**: each eye still projects the simulation's aim and the actors'
  places, so the head never aims. The dash keeps its instruments; the
  mission menu and V7's camera panel stay on the cockpit, and the
  satellite map is drawn on the dash's centre display while it is up (B5,
  ADR 0046 section 20; it floats 1.5 m ahead where the cockpit has no
  package), the status HUD staying up over it.
- **Hidden on a glance at the dash** (N15, ADR 0046 sections 17 and 20; on
  by default since B5, the owner's Q15): the status HUD's centre fades out
  over 0.25 s once the head's gaze is 5 degrees below the dash's top edge
  where it looks, ahead or to the side, measured from the cockpit's
  package (the Catapult's: 6.8 degrees down ahead, 9 to 10 at 30 either
  side, about 19 at 60), and back once it is within 1 of it; a cockpit
  with no package keeps N15's 20 and 14 below its level. In a layout the
  compass and the side panels stay; the single plane fades whole. The
  reticle, the target box and the lead marker never hide.
- **Laid out for a headset** (N20, ADR 0046 section 18; 2026-10-06, built,
  unflown): the compass, the weapons table and the lance list each on a
  plane of its own. By default since B5 (`pilot`, the owner's answers of
  2026-10-12) the compass is fixed in the cockpit over the reticle's rest
  (12 degrees under B5, 18 by default since B6, 20 since B7) and the two panels stand
  as `horizon` puts them; `helmet`
  keeps the compass upright when the head rolls, 14 degrees over the view
  axis, and the two panels level with the axis just outside the brackets;
  `horizon` holds the compass and the panels at one height against the
  horizon, `cockpit` fixes the panels in the cockpit, and `single` is the
  one plane above. In a layout the side panels are drawn flat on planes
  turned by the desktop's lean, once, as geometry (B5, ADR 0046 section
  20), read since B6 for where the layout places each panel, so it shows
  the eye there the shape the desktop's frame gives it (ADR 0046 section
  21; `MERCS_VR_HUD_LEAN=corner` is B5's lean, `off` faces them to the eye
  as N20 drew them). The compass's height is a setting since B6, over the
  reticle's rest in `pilot` and over the horizon in `horizon` and
  `cockpit` (B5's 12 degrees before). What is fixed in the cockpit (the
  `pilot` compass, the `cockpit` panels, the map on the centre display)
  rides the cockpit drawn that frame: its footstep bounce and its jolt.
  The desktop HUD is unchanged.
- **The pilot's layout is the owner's own placement** (B7, ADR 0046
  section 22; his Q6 and Q7 of 2026-10-14 evening, after three readings of
  the lean failed; built, unflown): he placed every panel in a web tool
  drawing the Catapult's cockpit from the eye, and the approved layout,
  `docs/wave5/vr-hud-placement-final.json`, is compiled in as data (each
  element's lock, pin direction, distance, size and lean, taken as given).
  The compass is fixed in the cockpit 20 degrees over the reticle's rest,
  facing the eye (the compass's default height is 20 in every layout that
  takes the setting); **one weapons table in both cockpit modes, drawn as
  Quiet's**, 21 degrees right and 20 down; the lance list top left; and in
  the Quiet cockpit the target's card top right, the own Mech's card
  bottom left and the console (speed bar, radar, heat bar) bottom centre,
  each on a plane of its own instead of the head-locked centre's, drawn
  flat there (no fitted homography, no 82 degree console pose) so the
  placement's lean is their only one. Every side panel follows the horizon
  and is turned about 20 degrees toward the centre about the vertical, its
  rows level with the horizon; the console faces the eye tilted up 32
  degrees. The centre stays head-locked. `MERCS_VR_HUD_LEAN=owner` is the
  default; `on` (B6's), `corner` (B5's) and `off` stay as the controls.
  `MERCS_VR_HUD_PLACEMENT=<file>` flies another `vr-hud-placement/1` file
  without a rebuild; a file that does not read is said and the approved
  one stays.
- **The closer placement, and a choice fixed in the cockpit** (B8, ADR 0046
  section 23; the owner's Q20 of stage 3, 2026-10-16, after flying the
  closer layout: "Excellent result ... This is perfectly usable now";
  built, unflown as the default): the approved placement is
  `docs/wave5/vr-hud-placement-closer.json`, the 2026-10-14 rule with the
  inner edges pulled in to 13 degrees (the top row) and 14.5 (the bottom
  row, its feet at -18) and the console tilted up 16
  (`MERCS_VR_HUD_PLACEMENT=final` flies the 2026-10-14 one). **The
  `cockpit` layout is now that placement fixed in the cockpit** ("Pilot
  (fixed in the cockpit)" in the menus, beside "Pilot (follows the
  horizon)"): every element where the pilot's layout puts it looking ahead,
  leaned and sized as it, but riding the cockpit's bounce and jolt and
  staying put as the head turns, to glance at; the centre stays
  head-locked. N20's cockpit layout (the horizon layout's panels fixed in
  the cockpit) is gone.
- **The target's box, its lock and the lead marker sized by angle in a
  headset** (B8, ADR 0046 section 23; the owner's Q20: "target square
  overlays are a bit too large in VR currently"): each eye drew them at its
  height over the desktop's 1,080 lines, 2.5 times the desktop's angle on
  his Steam Frame. They now draw at the head HUD's own scale, 0.76 of the
  desktop's angle at its 55 degrees (`MERCS_VR_TARGET_BOX_SCALE=hud`, the
  default; `desktop`, a multiple of the desktop's angle, or `eye`, as
  before), and so does the aim mark drawn over the reticle in each eye.
  The box's own half-size is the original's angle in every eye either way.
- **The cockpit-fixed layout is the default** (B9, ADR 0046 section 24;
  the owner's Q5 of stage 4, 2026-10-18: "Pilot (fixed in the cockpit) can
  be the default option"; built, unflown as the default): `cockpit` first
  in the menus, `pilot` (following the horizon) beside it. Fixed in the
  cockpit, **the weapons table and the own Mech's card stand 8 degrees
  higher** than the pilot's layout puts them ("raise the positions of the
  two lower hud elements ... to ensure that they're clear of the MFDs"),
  measured from the Catapult's reference eye: unlifted their feet stood
  6.1 and 6.8 degrees below the top of the dash's displays' housings where
  they crossed them, and lifted they clear them by 1.9 and 1.2. The only
  cockpit with displays is the Catapult's, so one lift serves every
  cockpit; `MERCS_VR_HUD_LIFT=<degrees>` steps it (0 is the pilot's places).
  The pilot's layout is unchanged.
- **The Quiet cockpit's console clears the centre display too** (B10, ADR
  0046 section 25, a placeholder; the owner's Q6 of stage 5, 2026-10-18:
  "just enough to clear the top of the centre MFD should be good enough";
  built, unflown): fixed in the cockpit, the speed bar, radar and heat bar
  stand **11.5 degrees higher**, measured as the lift above was: unlifted
  the console's foot stood 10.2 degrees below the centre display's housing
  top, lifted it clears it by 1.25. Its top then stands half a degree under
  the reticle's rest, over the lower part of the head-locked centre square.
  `MERCS_VR_HUD_CONSOLE_LIFT=<degrees>` steps it (0 is the pilot's place).
  Nothing else moves; the pilot's layout is unchanged.
- **...then lower and pitched forward** (B11, ADR 0046 section 26, a
  placeholder; the owner's Q5 of stage 6, 2026-10-19: "it is much too
  close to the reticle now. I'm inclied to say that we lower it a bit
  (-ConsoleLift 9) and pitch it forward a little more"; built, unflown):
  the console's lift is **9 degrees** by default (its foot on the centre
  display's bezel, over the screen's own top edge), and fixed in the
  cockpit **its face tilts up 24 degrees** (the placement's 16 "a little
  more"), turned about its foot, so its top stands 3.7 degrees under the
  reticle's rest instead of 0.5 and its text keeps 92% of its height.
  `MERCS_VR_HUD_CONSOLE_TILT=<degrees>` steps the tilt (16 is the
  placement's, the control).
- **...then tilted 40 degrees, the tilt he flew** (B12, ADR 0046 section
  27, a placeholder; the owner's Q10 of stage 7: "I tested it at several
  levels across multiple sessions just now and have decided that
  -ConsoleTilt 40 is good in VR. Lets use that."): the face tilts up 40
  degrees by default, the lift still 9, so the console's top stands 5.6
  degrees under the reticle's rest and its text keeps 78% of its height at
  24. `MERCS_VR_HUD_CONSOLE_TILT=24` gives B11's back.
- **An old settings file moved once** (B5, the coordinator's call on
  Q51): a `graphics.json` from before B5's stamp naming exactly V5's
  untouched 2 m and 80 degrees reads at 10 m and 55 and is written back
  stamped; any other value stays. Likewise since B7 a file from before its
  stamp naming B6's untouched compass height, 18, reads at the owner's 20
  and is written back; any other height stays. B8 moved a file naming the
  single plane to the pilot's layout. **Since B9 a file from before its
  stamp moves to the cockpit-fixed layout whatever it names** (the
  owner's "yes, the saved layout can be fixed up to correctly set the
  cockpit default"), and is written back; a layout chosen after it stays.
- Presentation only: nothing reaches the simulation, a replay or the
  desktop's frame.
- Levers: `MERCS_VR_HUD_ANCHOR=cockpit` (V5's placement, its own 2 m and
  80 degrees), `MERCS_VR_HUD_DISTANCE=<metres>`,
  `MERCS_VR_HUD_SIZE=<degrees>`, `MERCS_VR_HUD_DASH=hide|keep`,
  `MERCS_VR_HUD_LAYOUT=cockpit|pilot|helmet|horizon|single`,
  `MERCS_VR_HUD_LEAN=owner|on|corner|off`, `MERCS_VR_COMPASS_PITCH=<degrees>`,
  `MERCS_VR_HUD_PLACEMENT=<file>|final|closer`,
  `MERCS_VR_TARGET_BOX_SCALE=hud|desktop|eye|<multiple>`,
  `MERCS_VR_HUD_LIFT=<degrees>`, `MERCS_VR_HUD_CONSOLE_LIFT=<degrees>`,
  `MERCS_VR_HUD_CONSOLE_TILT=<degrees>`;
  the setting on the
  mission menu's Options page in the headset and on the Graphics tab, kept
  in `graphics.json`.

## Classic's HUD in a headset, 2026-10-18 — built, unflown

- **The original has no VR**, and its HUD is a desktop overlay drawn over
  the finished frame in the frame's own pixels, so a headset under
  Classic drew no HUD, only the aim cross. The owner (stage 4's Q4): "we
  could project the classic hud about 10 meters out in front of the
  player's view in the headset", the target box "drawn per eye at the
  world's depth", the plane "locked as well", "fixed should probably be
  the default with an option to enable horizon as well".
- **Under the original's HUD a headset draws it on one plane ahead**
  ([ADR 0046](decisions/0046-vr-through-openxr.md), section 24): the
  recovered drawing into the original's 1024 by 768 frame, its art one to
  one, at the head HUD's distance and width (10 m and 55 degrees by
  default), drawn over the scene; **fixed in the cockpit** (the default,
  riding the cockpit's bounce and jolt) **or held to the horizon**
  (turning with the head's heading, level); it never rolls with the head.
- **The marks the original draws at a place in the world are drawn per
  eye at the world's depth**, each through the eye's own lens, at the
  plane's scale: the reticle at the aim (the original's own reticle in
  place of the aim cross), the target box's corners (and a nav point's
  shape), the lock-on flourish and the shot marks. On a plane 10 m out
  they would stand about 3 pixels off the target in each eye, in opposite
  directions. The target's edge marker, a direction, stands at the
  plane's edge, computed against the plane as the desktop computes it
  against its frame. Every panel, the compass and the radar are on the
  plane.
- **The panes' pictures are drawn on the plane** (B10, ADR 0046 section
  25, a placeholder; the owner's Q8 of stage 5: "I would like to render
  the target's picture into the plane"; built, unflown): the target
  pane's picture of the target and a pane set to a camera view (rear,
  own, down, the map pane, the weapon view), rendered into the plane's
  canvas by the desktop's own pass before the panels are drawn over
  them, as the desktop renders them into its frame. B9's plane left them
  out, so its target pane showed the software path's picture, the
  target's wireframe (the paper doll the owner saw in his stage 5 flight),
  and a camera pane was empty. They are rendered on the software
  rasteriser, whose nearest fetch the desktop's linear filter smooths.
- The desktop is unchanged, and so is the Enhanced HUD in a headset.
  Presentation only: nothing reaches the simulation, a recording or a
  replay; the lock is the machine's (`graphics.json`), not the career's.
- Levers: `MERCS_VR_CLASSIC_HUD=cockpit|horizon|off` (`off` draws the aim
  cross alone, as before), `MERCS_VR_CLASSIC_PANES=on|off` (`off` leaves
  the panes' pictures out, as B9 drew the plane); the setting on the mission menu's *HUD layout*
  row under the original's HUD and on the Graphics tab, with the head
  HUD's distance and width.

## The world drawn from the GPU, 2026-10-03 — built, unflown

- **The original transforms, clips and fans every world polygon each frame**
  and draws the fans ([render vertex](formats/render-vertex.md),
  *Clipping*). The recovered stage (`mercs_render::submit::Stage`) does the
  same on the CPU, and stays as the reference and the software renderer's.
- **The GPU world renderer** ([ADR 0045](decisions/0045-the-resident-world-renderer.md)),
  an option under both presets and **the default under both since F3b**
  (the owner's answer 12 of wave 2; built, not yet flown), holds the world
  on the graphics card and
  draws it about the eye in `f64`. It reproduces the stage's look under each
  preset, its fans included (under Enhanced, but for the departure in the
  next entry). Measured on eight maps, both presets and three views, at
  most 0.106% of a frame's pixels differ by more than 8 levels (0.079% since
  F2b cuts the fan once a face a frame).
  What differs is single pixels: texel choices toward the horizon, where
  the stage's `f32` positions round, triangle edges, the last bit of a
  turned face's light, and depth ties. Nothing the simulation reads changes.
- **The default's look under Classic** (F3b): Classic's frames drawn by the
  GPU world against the frozen base's stage stay within F2's tolerance
  (0.2% of a frame's pixels over 8 levels; F2 measured 0.106% at worst,
  0.079% since F2b); the figures per frame are in ADR 0045, section 10.
  The remade textures (`MERCS_TEXTURES=remade`) draw on the GPU world
  whatever is chosen.
- Lever: `MERCS_WORLD_RENDERER=gpu|cpu`, or Options, Graphics, *World
  renderer*; CPU is the stage. A `graphics.json` written while the stage
  was the default and naming it keeps the stage (ADR 0045, section 10).

## VR controllers read as a pad, 2026-10-03 — built, not flown

- **The original has no VR and no pad layout.** Both simulation builds read
  their keys from `GAMEKEY.MAP` and `INPUTW.MAP` only; a joystick's buttons
  and hat are `INPUTW.MAP` devices, and the shipped file binds none.
- **The VR controllers fill the same pad state a gamepad does**
  ([ADR 0046](decisions/0046-vr-through-openxr.md)), so they take the pad's
  layout and the player's `controls.json` unchanged. A scheme decides which
  controller control presses which pad button; where a controller has no
  View or D-pad, two face buttons together are View and a held control turns
  the left stick into a D-pad. A chord's face buttons each wait 60 ms for
  their partner. No key moves and no pad button changes meaning: the
  original's key for each pad action the schemes reach is in
  [vr-controllers.md](vr-controllers.md).
- Levers: `MERCS_VR_SCHEME=grip|stick-click|pad` (`grip` by default; `pad`
  composes nothing), `MERCS_VR_CHORD_MS`. Nothing reaches the simulation;
  a flight without a headset is unchanged.

## A cut face keeps its own triangles on the GPU world under Enhanced, 2026-10-03 — built, unflown

- **The original clips every polygon** to the near plane and the frame's
  sides, **then fans what is left from its first corner**
  ([render vertex](formats/render-vertex.md), *Primitive assembly* and
  *Clipping*). A face whose texels are not one affine map of its corners
  (one textured world face in seven, six of a backdrop's nineteen) shows
  what its triangles make of it, so as the frame's edge or the near plane
  crosses such a face its fan changes and its texture slides inside it.
  The stage, and so the CPU world renderer and the software renderer, does
  the same.
- **Under Enhanced the GPU world renderer draws each face's own triangles**
  ([ADR 0045](decisions/0045-the-resident-world-renderer.md), the owner's
  answer 2 of wave 1), fanned from its authored first corner however the
  frame cuts it, so its texture stays put. Classic keeps the original's fan
  on the GPU path too. Nothing the simulation reads changes.
- Lever: `MERCS_WORLD_FAN=original|faces`, or Options, Presentation, *The
  GPU world keeps each face's own triangles at the frame's edge*; in the
  presentation group (Classic the original's fan, Enhanced the faces'). It
  applies only with the GPU world renderer.

## Images mip-mapped under Enhanced, 2026-10-03 — built, on by default since F3b, unflown

- **The original draws without mip-maps on every device it has.** Its
  Direct3D plugin asks for the nearest or the linear filter and never a mip
  filter; its Glide plugin's nearest-mip mode sits behind a state id the
  simulation never issues; the 8-bit build has no hardware device
  ([ADR 0045](decisions/0045-the-resident-world-renderer.md), section 8).
  So distant ground and facades shimmer as the camera moves, under both
  presets, as they did there.
- **With the lever on, every image carries reduced levels** made in linear
  light, sampled trilinearly with up to 16 anisotropic taps, on both world
  renderers and everything else the device draws. A keyed image's colour is
  averaged by its alpha, so its edge does not darken, and its coverage is
  the same at every level. Distant ground reads as its mean colour instead
  of a shimmer of texels.
- **Only under the linear filter**: the nearest fetch ignores it. **On by
  default since F3b** (the owner's answer 1 of wave 2), a Graphics row
  beside the texture filter. The filter is the machine's, so a Classic
  career flown with the linear filter takes mips too; **since 2026-10-14
  Classic's column is the linear filter** (the first entry above), so a
  Classic flight on a default machine is mip-mapped. Nothing the simulation
  reads changes.
- Lever: `MERCS_TEXTURE_MIPS=on|trilinear|off` (`trilinear` without the
  anisotropic taps), or Options, Graphics, *Mip-maps*. **Back to the
  original:** `off`, or the nearest filter.

## Light in linear space under Enhanced, 2026-10-03 — built, off by default, unflown

- **The original lights a texel's stored bytes**: the 8.8 modulation of its
  sRGB values, and the fog blended in the same space.
- **With the lever on, the light multiplies each texel decoded to linear
  light** (the images bound as sRGB, so the filter and the reduced levels
  average linear values too), the fog blends in linear light, and the result
  is encoded. The light's own terms are unchanged, so shadowed faces read
  lighter and the scene flatter: a mid-grey texel at the default light draws
  at 100 rather than 75. The GPU world takes it whole and so do the remade
  Mechs; under the CPU world renderer the stage's untextured faces arrive
  already lit and keep the original's light.
- **Only under the linear filter**, as the mips are. **Off by default**
  until flown. Nothing the simulation reads changes.
- Lever: `MERCS_LIGHT_SPACE=linear|srgb`.
- **Its exposure, 2026-10-04 (T5), off by default**: `MERCS_LIGHT_EXPOSURE=match`
  decodes the light's term too (a 2.2 power), so a texel draws near where it
  does in gamma space (the mid-grey at the default light at 73 for 75) while
  the filter, the levels and the fog stay linear; a number is a plain gain.
  Read only with linear light on. [ADR 0045](decisions/0045-the-resident-world-renderer.md),
  section 8.

## A remade sky under Enhanced, 2026-10-04 — built, off by default, unflown

- **The original's sky** (the backdrop):
  the mission's flat fill, and one dome of shells re-centred on the camera
  in front of it: a ring of the planet's mountains under a haze banded in
  sixteen alpha levels, a cloud sheet of a 64-texel image scrolling at the
  mission's rate, a sun and a moon panel. No stars. The 8-bit build has
  none of it (a flat fill above a horizon line).
- **With the lever on**, the device draws it again at infinity from the
  mission's own dome, made at a higher resolution by a committed recipe
  per sky set ([ADR 0047](decisions/0047-remade-textures.md), decision 13):
  the ring's silhouette, radius and height kept and its haze one smooth
  gradient, the cloud sheet's pattern, cover, coordinates and scroll kept
  with a finer detail, the panels upscaled in their places. **Added**: the
  zenith deepened above the ring, stars on a dark fill, the sun's core lit
  past white and a glow round it (mapped down), a dusk glow along the
  horizon on the `gra` maps, and a band of the world's fog colour at the
  horizon where the mission is fogged. Nothing in it has parallax: two eyes
  see one sky. A dome face whose channel binds no image is left out, so the
  mission's authored fill shows where this client's original path draws an
  invented stand-in colour (`gra`'s lilac sky).
- **Only under the linear filter**: Classic draws the original's backdrop
  whatever the lever says. **Off by default** until flown. Nothing the
  simulation reads changes; the world's fog is the record's.
- Lever: `MERCS_SKY=original|remade|modern` (the modern sky is Enhanced's
  since S7: see *S7: the modern sky is Enhanced's sky* below).

## Ground relief over the flat floor, 2026-10-03 — a rule, off by default, unflown

- **The original's floor is flat**, one quad at `y = 0`, and every raised
  piece of ground is an authored terrain sheet
  ([environment parameters](formats/environment-parameters.md), *The engine
  has no heightfield*).
- **The relief** ([ADR 0048](decisions/0048-ground-relief.md)) adds rolling
  ground to the floor from one fixed function of the scene's name, the same
  for every player, held flat near structures, roads, routes, markers, spawns
  and sheets, and never steeper than 30° (the AI walks up to 40°). Since G3
  it is a rule a Mech stands on, a shot lands on and the AI walks over: see
  *The ground carries detail* below. **Off under both presets** until the
  owner has tuned it in flight.
- **Drawn since G4** (2026-10-04, unflown; ADR 0048 *9*): with the rule on,
  the floor quad is replaced by the relief's own terrain, the simulation's
  tiles within 512 m of the eye and coarser levels of the same function out
  to the floor's square, in the floor's image, texel scale and light (a
  cell the relief leaves flat draws as the floor did), or the map's remade
  ground with its rock on the steep under the remade textures. With the
  rule off the floor is drawn as the original's.
- Levers: Options, Gameplay, *Ground detail* and its strength, or
  `MERCS_RELIEF=<strength>` for a flight (`off` back to the flat floor);
  `MERCS_RELIEF_GROUND=off` keeps the flat floor drawn over the relief (a
  comparison), `MERCS_RELIEF_STEEP=<from>,<to>` the slopes the remade rock
  fades in over.

## The world's own structures and terrain sheets remade, 2026-10-03 — built, drawn behind a lever (W4), unflown

- **The original draws and collides with its own blocks**: a building
  stops a shot on one box measured from its vertices, and a terrain sheet on
  its own faces, which are also ground (read in both builds,
  [ADR 0049](decisions/0049-world-assets-remade.md)).
- **Remade packages** (ADR 0049), made in Blender and keyed by the block's
  name and a hash of its geometry, are to replace the drawing under an
  Enhanced *World assets* option (W4): sig2scn1's structures, detailed inside
  their boxes ([detail](world-assets/detail.md)), and its terrain sheets,
  carved into strata and gullies with their borders kept where the floor's
  relief meets them ([sheets](world-assets/sheets.md)). Structures always
  collide as the original's; a sheet collides as its remake only under the
  relief rule (W5), and as the original's otherwise.
- **Drawn by the GPU world alone** (W4, [drawn](world-assets/drawn.md)), in
  place of the original's faces at every placement, standing and destroyed,
  by the original's transforms and wearing the mission's own images; the
  CPU stage and the software renderer draw the original's. With the relief
  rule off nothing the simulation reads changes.
- **Under the relief rule a remade sheet is the collision** (W5, 2026-10-04,
  unflown; [collision](world-assets/collision.md)): its own triangles take
  the original's place in what a Mech stands on and what a shot, a ray and
  an AI probe meet, in chunks; a recorded flight names the sheets it
  collided with and its replay collides with the same or refuses. By
  default a remade sheet is drawn exactly where the flight collides with it
  (the owner's answer 7 to wave 2), so with the rule off the original is
  drawn and collided with.
- Levers: `MERCS_WORLD_ASSETS=remade|original` (off by default; a flight's
  lever over any presentation, as `MERCS_MECHS`; the *World assets* option
  is the owner's question), `MERCS_WORLD_ASSETS_DIR` (the packages'
  folders), `MERCS_WORLD_ASSETS_SHEETS=relief|always|never` (the terrain
  sheets where the flight collides with them, the default; always, drawn
  whatever collides; or never), and the relief rule (`MERCS_RELIEF`), which
  decides the sheets' collision.
- **Classic refuses remade sheets** (wave 5, W10; the owner's Q28 of stage
  4, "We'll refuse remade sheets under classic."): a flight whose look is
  Classic's draws and collides with the archive's faces wherever a sheet
  would stand, whatever the world assets lever, the relief or the sheets'
  lever say, so Classic keeps the original's ground everywhere. A replay
  collides with what its recording names, so a Classic flight recorded with
  remade sheets before this replays over them. See ADR 0049's W10 section.
- **Classic refuses remade structures too** (wave 5, W11; the owner's Q19
  of stage 5, "Yes."): under Classic's look no remade structure is drawn,
  even with the world assets forced on, so Classic draws the original world
  entirely. A structure is drawn only (its collision is the archive's box in
  every case), so a recording names none and a replay is the same either
  way. See ADR 0049's W11 section.
- **The out maps' craters and mountains remade** (round twenty-four, lane
  terrain-1, unflown): out1scn1 to out4scn1's nine larger crater pairs and
  17 mountains (the mountains also in dom1, rog1, med1 and myb1) are carved
  as the rollout's sheets are, drawn and collided with under the relief
  rule when the world assets lever names their folder; the eight small
  crater pairs stay the original's. See ADR 0049's terrain-1 section.
- **The out maps' craters and mountains made anew** (2026-11-21, lane
  out1-world, unflown): the same 17 mountains and all 17 crater shapes, the
  small ones too, are new meshes grown from the original's measures instead
  of the original carved: round craters inside the octagons, ranges with
  ridges, gullies and crags, summits within 6% of the original's, each outline
  inside the original's footprint and seated on the floor. Drawn and collided
  with under the relief rule when the world assets lever names their folder
  (`imports/remake/world/out1-world/lods-7`); the AI's walkable ground stays
  under its 40 degrees and one spur to each mountain's shoulder is kept.
  Classic draws and collides with the original's. See ADR 0049's out1-world
  section and docs/world-assets/terrain-anew.md.

## Trees, rocks, shrubs and grass drawn on the ground, 2026-10-04 — built behind an option, off, unflown

- **The original draws nothing between its authored placements**: the
  floor is one image on one quad, and every tree, rock or wreck on a map is
  an authored block ([ADR 0050](decisions/0050-world-dressing.md)).
- **World dressing** (D3): props from `mercs-dressing`'s generated library
  (a biome per map: desert, ice, grassland, rock, burnt forest; the Solaris
  arenas bare), where D2's scatter puts them, kept off roads, structures,
  routes, markers, spawns and sheets, standing on the relief's surface with
  ground detail on. Drawn by the GPU world alone, under the Enhanced
  presentation; trees past 300 m as cards, everything within a triangle
  budget a frame, swaying in a slow wind.
- **Drawn only**: nothing the simulation reads changes. A prop has no
  collider, the AI never sees it, shots pass through it; the mission built
  with the props on and off steps to the same state at every checkpoint
  (`--probe dressing`), and no crate of the simulation or the app reads
  `mercs-dressing` (the architecture test).
- Levers: Options, Graphics, *World dressing* (off, 25%, 50%, full; off by
  default until the owner has flown it); `MERCS_DRESSING=off|on|<density>`
  over it for a flight, `MERCS_DRESSING_WAIT=1` (made before the first
  frame), `MERCS_DRESSING_BUDGET=<triangles>`, `MERCS_DRESSING_CACHE`. The
  CPU stage, the software renderer and the Classic presentation draw none.

**Back to the original:** the *World dressing* row off, which is the
default; `MERCS_DRESSING=off` for a flight.

## The heat and the damage in the cockpit under the Enhanced HUD, 2026-10-02

- **The original shows nothing in the cockpit for the heat or for heavy
  damage**: the HUD's steady bar, dial and label, and one-shot lines and
  cues ([heat](behavior/heat.md), *The shutdown cue*). Classic keeps that.
- **Under the Enhanced HUD** (the owner's decisions, 2026-10-02): a red
  warning light washes the dash, glowing with the heat past 65, strobing
  with the HEAT annunciator through the shutdown sequence, dim while shut
  down, pulsing slowly when overridden, and pulsing with the CRITICAL
  annunciator when heavily damaged; and a red edge rims the frame as the
  heat nears and passes 80, easing in and out. Under less flashing nothing strobes or pulses.
- Levers: `MERCS_WARNING_LIGHT=<0..3>` and `MERCS_HEAT_EDGE=<0..3>`, `0`
  none.

## A shot's jolt of the cockpit view under the Enhanced HUD, 2026-10-02

- **The original jolts the cockpit view the same for every projectile**,
  whatever its damage, and kicks only the pitch, by the shot's travel in
  the world's axes, so a shot along the world's `x` kicks none
  ([external camera](behavior/external-camera.md), *Mode 0: the hit
  jolt*). Classic plays exactly that.
- **Under the Enhanced HUD** (the owner's decision, 2026-10-02) a shot's
  jolt keeps the original's keys, lengths and eases but is sized by the
  blows of its step, as the displays' shake is (their damage summed, a
  PPC's doubled, full at 20), and turned to the side it came from. **The
  cockpit is what the blow throws** (the owner, after his first flight,
  2026-10-02: the cockpit around the head is jolted harder than the head):
  the view tips and turns toward the shot and the eye moves toward it. The
  first build threw the head the other way, which read as the intuitive
  jolt and is kept behind a lever. The original's own projectile jolt
  also moves the eye toward the shooter. A full blow kicks 6 degrees and
  15 units (`hit_jolt::ENHANCED_FULL_*`). A landing and a collision jolt
  as the original's in both.
- Levers: `MERCS_COCKPIT_JOLT=<degrees>,<units>` sets the full blow's
  kick; `MERCS_COCKPIT_JOLT=off` no jolt at all, in either;
  `MERCS_COCKPIT_JOLT_SENSE=head` throws the head instead of the cockpit.

## A bump sounds as the 8-bit build has it, 2026-10-02

- The contact arm's gate and sound volume follow the 8-bit tree's
  `MERCSW.DLL`, **the owner's choice** after a bump into another Mech was
  silent: in the 16-bit build a Catapult's bump at full run sounds
  `MECSEXX1` at 13 of 100 and a walking bump at a few, which is lost under
  the engine; in the 8-bit build the same bump is 87
  ([external camera](behavior/external-camera.md), *The collision's
  sound*). The gate rises with it, from 2.0 to 3.05 units a tick, so the
  slowest contacts neither sound nor jolt. The jolt's size is still the
  16-bit build's.
- No lever.

## A legged Mech falls as the 8-bit build has it, 2026-10-01

- **The Titanium media carries two simulation builds**, and they differ here.
  This project reads the 16-bit-colour tree's `mercsw.dll` (March 1998)
  everywhere else; for the topple a stuck leg loss starts it follows the
  8-bit tree's `MERCSW.DLL` (December 1997), **the owner's decision** after he
  reported the crash and the fall from the original and the 16-bit build was
  shown unable to produce either
  ([mech movement](behavior/mech-movement.md), *The topple*).
- What a pilot notices against the 16-bit build: the fall takes about 1.7
  seconds and always goes forward; `MECHFALL` plays when the body meets the
  ground; a leg lost in mid-air does not hang the Mech in the air; and a
  fallen Mech that jumps rises, rights itself slowly once clear of the
  ground, and on landing turns backward and crashes again. In the 16-bit
  build a toppling or fallen Mech is frozen in place and the crash never
  plays.
- No lever: the 16-bit build's topple is written down, not built. This
  replaces the client's earlier mixture, which took the 16-bit build's
  constants and ran its righting arm on a landed body, so that a fallen
  Mech that jumped stood up in one update and snapped prone on touching
  down — the report that started it.

## A stopping Mech's last few centimetres, 2026-09-24

- The original zeroes a horizontal velocity under `1/16` after each physical
  update, and this project does not
  ([ADR 0040](decisions/0040-the-horizontal-snap-stays-off.md)). The
  original stepped that update six to twelve ticks a frame; this project
  steps it every tick, where the same rule welds Mechs to walls. What a pilot
  could notice: a Mech told to stop creeps at most about 5.7 units further,
  and a walk from rest is not held to one axis for its first ticks. No lever:
  it is a frame-rate artefact under ADR 0007, off in Classic too.

## Inspection and player-lance repair, 2026-09-15

- Player-group mission predicates no longer become scripted lancemate orders.
  In `wou1scn1`, the first discovery record binds the friendly FRR Catapult;
  the previous loop assigned it as a combat target. Newly spawned lancemates
  now follow the player and retain explicit orders across objective changes.
  AI-controlled groups continue using their mission scripts, and player-lance
  reactive sightings continue to respect Engage at Will.
- ~~Inspection now reports the dedicated successful-inspection cue and HUD
  text rather than a generic IFF callout.~~ **Withdrawn 2026-09-18**: the
  module never posts *Inspection successful*; inspection now follows the
  target readout (`0x10065990`) — the HUD tone and the contents in range,
  *Target is beyond inspection radius* out of it. The owner confirmed this
  matches the original. Range warnings still do not suppress a later
  successful scan of the same target.
- At the owner's follow-up request, the client uses the original `F12` for
  objectives and reserves `O` for shutdown override. `Shift+F12` once again resets the panes. These keys ignore
  auto-repeat, preventing a held toggle from flickering.

See the review and regression instructions.

## Vision modes, 2026-09-18

- **Light amplification is read back through its palette, and the owner keeps
  it.** The original shows `INFRARED`'s slot-12 palette on an eight-bit
  display; this client composes in true colour and reads the finished picture
  back through the display palette for as long as light amplification holds
  and while it fades back (`PaletteState::light_view`). The owner flew it on
  2026-09-18, found it different from the original, and asked for it to stay
  as it is. The rule — slot 12, 181-tick fades, the clock held — is the
  original's; only the picture's path differs. `MERCS_EIGHT_BIT` shows the
  whole frame through the display palette instead.
- **Under Enhanced, through the remade cockpit's glass alone** (B12, ADR
  0063, a placeholder, and `RULE` version 41, also one; the owner's note 3
  of stage 7: "only apply the thermal optics filter to anything visible
  through the cockpit glass, not the rest of the cockpit, it can add a
  slight orange glow (proportionate to what's visible through the glass) to
  the cockpit as ambiance"; of Classic, "Agreed, Enhanced only"; built,
  unflown): while the light amplification holds or fades back and the remade
  interior is drawn, the read-back falls on the world seen through the
  glass, and the interior keeps its own colours, lit by a glow of the
  recoloured world's mean colour weighed by the glass's share of the view.
  The original's display recolours every pixel, cockpit included; Classic
  keeps that, as does any frame with no remade interior. `MERCS_THERMAL=whole`
  for the whole picture, `MERCS_THERMAL_GLOW=<strength>` for the glow (1.5
  by default since B13, the owner's Q12 of stage 8; 0.6 before, ADR 0071).
- **The image enhancement view is on `Y`.** The original switches render mode
  1 from its in-flight *SYSTEMS STATUS* menu, which this client does not have;
  `Y` is this project's key for it. The view itself is the recovery, not a
  stand-in: black solids outlined in the palette entry their node chooses. The
  developer key's `TOGGLE_WIREFRAME` (mode 2) is not built, because on the
  shipped data it lines only the class-0 and class-2 faces. See
  the render mode word.
- **Only a Clan Mech's pilot can switch it** (the owner, 2026-12-16, tester
  feedback item 19; both presets). The original's menu item is every
  pilot's. Here the toggle answers only in a Clan chassis, by the campaign
  catalogue's technology base for the chassis seated (and the designations
  table for a remade Clan chassis the catalogue predates). The employer,
  the equipment fitted, the target, a design's name and the HUD do not
  decide it. In any other Mech the press changes nothing and the message
  bar reads *Image Enhancement requires a Clan Mech.* Light amplification
  is unchanged and every pilot's; the Enhanced HUD's ordnance view still
  draws outlined by its own rule. `image_enhancement.rs`.
- **A Mech's weapon groups and each group's fire mode are set in the
  Mechlab and saved with the career** (the owner, 2026-12-16, tester
  feedback item 23). The original sets groups in the cockpit and keeps
  nothing with a Mech. A weapon's group is the configuration's own field
  (the constructor selector a mission already seats it by), so the lab
  writes it there. A group's fire mode is new (`Mech::group_fire`, saved in
  an optional `WGRP` chunk) and is flown only under the rules that give each
  group its own mode (`RULE` 135 on, Enhanced's column): Classic's one
  toggle for the whole Mech is not set by the lab and starts in chain fire,
  as the original's. See `docs/behavior/mechlab-weapon-groups.md`.
- **Align legs to torso reaches the simulation, and the runtime holds the
  pan while it runs** (the owner, 2026-12-16, tester feedback item 21; both
  presets). The recovered action (`classic_feet_to_torso_step`, unchanged)
  takes each update's heading change off the torso's pan and zeroes the pan
  when the legs arrive inside its 4 degree dead band. In the original that
  pan is the pilot's own input field. Here the pan arrives fresh with every
  step's input, from a client that hears of the alignment a frame or a
  network round trip later; stepped with that stale pan the torso was hauled
  back and the action never ended. `MissionRuntime` now carries the pan for
  the alignment's length and treats an unchanged pan afterwards as zero
  until it moves (`LegAlign`), deciding on the input alone, so a recording
  replays exactly and a server and a client's prediction agree. The press is
  one more bit of a tick's input: **protocol 29** (28 before), and a
  recording writes it only on the ticks it is pressed, so older recordings
  replay with no press. The last few degrees settle at once, as the
  original's dead band has them.
- **The owner's three changes to the view, 2026-09-18**, each with a lever
  back to the original:
  - **untagged nodes are outlined in palette entry 9, `(100, 0, 0)`, not 8,
    `(36, 0, 0)`** — terrain, ordinary scenery, a Mech's untagged parts, an
    effect's model — because 8 was too dark against the black
    (`enhanced_untagged`; `MERCS_ENHANCEMENT_UNTAGGED=original`);
  - **no fog.** The original fogs the black fills like any class-0 face and
    keeps the fog on in every mode, which turned distant solids into the fog
    colour (`Client::enhancement_reach`; `MERCS_ENHANCEMENT_FOG=1`);
  - **one vision mode at a time.** Engaging light amplification switches the
    view off, and engaging the view switches light amplification off; the
    original's two menu items are independent (the `l` and `Y` handlers).
- **The panes' blink draws from the presentation's own stream.** The
  original's pane dispatch draws `random_mod(10)` off the table the simulation
  uses, once a frame per blinking pane, which ties every later draw of the
  simulation to the frame rate. `Client::pane_blanks` keeps a generator of its
  own; the thirty-four draws a critical takes to step the element states stay
  on the shared stream.
- **An outline is a quad, not a line.** Neither device here has a line
  primitive, so each edge is a quad half a pixel either side across its minor
  axis, drawn one depth step in front of its own fill so the two do not fight
  where the original's less-or-equal tie let the line through.

## How to read it

Three kinds of entry, and the difference between them matters more than any
individual change.

- **A departure** is a place where the module's own rule was recovered, read to
  the instruction, and then deliberately not followed. Every one has an ADR
  carrying the argument on both sides, and every one has an environment
  variable that restores the module's rule exactly, so the recovery stays
  runnable rather than only written down.
- **A repair** is a place where this project was not doing what the module
  does, and now is — or, where the module's mechanism cannot be reproduced
  exactly, where the approximation was giving an answer the module would never
  give. A repair needs no lever, because it moves toward the original.
- **A stand-in** is a place where something is not recovered yet and a choice
  is standing in for it. Each one names what would retire it.
- **An omission** is a defect of the original, recovered and read to the
  instruction, that is deliberately not reproduced and has **no lever back**.
  There are three: two on the campaign's transaction surface, and one damaged
  recording in the shell's audio. The reason they have no switch is the
  owner's:
  *a switch for a defect nobody wants is dead code*.
  [ADR 0023](decisions/0023-recovered-defects-the-campaign-does-not-reproduce.md)
  carries the argument and the three conditions that keep it from spreading.

**The recovered laws are not edited to make a departure work.** Every departure
lives one layer above the recovery — in the mission assembly, in the client, or
on a caller — so `mercs-sim`'s `classic_*` functions and
`mercs_assets::chassis::from_mek` keep producing exactly what the module and
the archive say. That is what lets a corpus test still measure the archive
rather than this project's opinion of it.

---

## The through-line: why the balance had to move

Almost everything below descends from one finding, and it is worth stating
before the list. The owner, after flying the leg rule:

> it's also making me realize just how much of the jank was holding the
> original game together. The terrible hit registration made fights last long
> enough to be interesting.

Three separate repairs each made shots land more often or count for more, and
each was right on its own terms:

| Repair | Measured effect |
| --- | --- |
| The hit volume is the recovered box and hits follow the shot's line | landing rate from about a half to between a fourteenth and a quarter |
| Shots leave from the authored muzzle nodes rather than a point four metres off the barrel | 18.5% against 7.1% on `bet3scn1`; 30.6% against 16.4% on `dou1scn1` |
| A leg emptied of structure comes off for a predictable amount of damage | the module's per-hit draw cost about twenty-one hits and rewarded rate of fire |

**Nothing in the module is wrong.** Its numbers were authored against a game
that missed more than this one does. That is the whole case for the durability
departure below, and it is the same conclusion PGI reached with MechWarrior
Online, solved the same way.

---

## The departures

### The shell's audio follows the room transition, not the screen

**Built 2026-09-20, unflown.** The owner's report after flying the beds: hold
the next track and its bed until the 3D scene has actually switched, and hold
the fade of the outgoing audio until the exiting screen's own fade begins.

Both layers scale by what is left of the room transition's curtain
(`Environment::curtain`, `0.0` settled and `1.0` at black), so the outgoing
audio fades exactly with the picture. **A change of bed or track waits on the
room having arrived** (`Environment::room_settled`), not on the curtain: the
curtain does not begin to rise the instant a screen changes — the outgoing
room's exit and camera have their own say — so it reads `0.0` both in a settled
room and in the stretch before the picture starts to leave. Keying on it swapped
the audio during that stretch, ahead of the scene, which is the fault this row
exists to fix and which it took two attempts to get right. An announcement
waits for both: the room arrived and the picture back. A screen change within
one room is settled throughout and takes at once.

The music additionally takes a cue change **immediately** while the picture is
black, where it used to insist on its own 1.4-second settling: behind the
curtain there is nothing to settle, and waiting would have left the room the
player had just arrived in silent.

This is a presentation choice with no counterpart in the original, whose
screens cut. **No lever**: it has no recovered behaviour to restore, and
`MERCS_SHELL_SOUND=off` and `MERCS_MUSIC=off` each remove their own layer.

### Three room beds get the level the original forgot to set

**Built 2026-09-20, unflown.** [ADR 0031](decisions/0031-the-beds-the-original-never-set-a-level-on.md).

Twenty-six of the original's shell screens each hold one looping room bed.
Twenty-two set a level on it; **three do not**, and the sound object's level
defaults to `1` on a scale of `0`–`127`, reaching the mixer unscaled. Those
three rooms play their bed about 42 dB under every other room, which is
inaudible. One of the three is the Starport.

Omission is the reading rather than intent: every other bed construction in
the module sets a level, the item they share is a normal recording rather than
a loud one being held down, and the counting was done module-wide on the
object's own slot rather than inside the constructing function.

This client plays them at **20**. It was 30 — the level the office and
Dropship beds use, and the modal level of the beds that set one — until the
owner flew the Starport on 2026-09-20 and asked for it softer. Nothing else
moves: the other twenty-two levels are carried through exactly, including the
repair bay's `17`, the only one in the original that is not a round number.

**Back to the original:** `MERCS_SHELL_BED_UNSET=classic`.

### A Mech's canopy in the shell is glass, not a hole

**Built 2026-09-20, unflown as a material; the keying half is flown.**

**The repair.** One cloud sheet serves both the sky's stacked shells and every
Mech's windscreen. The shells key against each other; a canopy must not key
against the hull behind it, which is why the world pass hands the sheet a
non-keyed animation — the owner flew the keyed reading on 2026-09-12 and
rejected it. **Every shell path was still passing the keyed default**: three
software stages and the GPU upload, which builds its own meshes and never goes
through that stage. Measured across the archive, 50 chassis carry a canopy, 238
of their faces bind to an image, and those sheets are a quarter fully clear —
so a quarter of every windscreen in the MechBay and the Dropship was punched
out, showing the inside of the Mech. This is a repair: the shell now applies
the rule the world pass already had.

**The departure, and it is only in the shell's 3D rooms.** Not keying the sheet
left it held still on the visor, which the owner read as cracked, mostly opaque
plating. In the game the sheet reads as glass because the reflection moves with
the camera; a Mech on a stand is not moving through a sky. So the shell's 3D
path drops the sheet for these faces and gives them a material the room's own
reflection probe can work with — a cool grey tint, roughness 0.10, metallic
0.90 — under [ADR 0029](decisions/0029-shell-world-rendering.md)'s latitude for
authored shell presentation. **The game is untouched and still draws the
authored sheet**, and `MERCS_CANOPY=keyed` still governs it there.

**A seam worth knowing about.** The 2D preview the UI draws when the world is
not presenting — the office and Starport screens, or any run without the shell
scenes — shows the sheet opaque rather than the glass, because the material
lives in the GPU path only. Both are better than the hole; they are not each
other.

### A remade Mech is drawn in place of the archive's

**Built 2026-09-26, unflown.** [ADR 0043](decisions/0043-remade-mechs.md).

The Commando has a remade model, the owner's authored work under
`assets/remake/commando/`: a new mesh on the original's rig, with its own
maps, a camouflage scheme, a unit number and the team's insignia painted on.
With *Mech models* on (Options, Presentation) the shell's world draws it in
the MechBay, the MechLab and the Dropship, and **a mission draws it** on the
hardware renderer, for the player, the lance and the AI alike. It is
presentation only: the simulation keeps the archive's rig, and a flight
drawing it folds to the same state as one that does not (a test flies both).
From the cockpit, the player's own remade Mech is drawn too, less its head,
inside the original's cockpit shell (ADR 0044), so a glance meets the remade
arms; the original draws nothing of the pilot's own Mech but the cockpit.
Every other chassis, the software renderer, the cockpit's shell, the radar and the
small views, and every shadow still draw the archive's. The MechLab chooses
each owned Mech's scheme, number and windscreen coating, saved with the
career in an optional `LVRY` chunk; the original has none of them.

What a mission draws differently from the original's Mech, besides the model:

- **The light is per pixel**, the mission's own law with the normal map, but
  **clamped at the terminator** where the recovered law's `abs` lights both
  sides of a face, and with **the sun's highlight** off the paint (the
  owner's choice from four).
- **The windscreen is coated glass reflecting the mission's sky, at half the
  reference's reflection**; a coating tints the reflection and keeps the
  clear glass's brightness.
- **A hurt section wears the bay's battle wear**, lifted a third toward the
  clean paint, in place of the original's darkening or whitening, and a badly
  hurt one is torn open on cables, buckled, and throws sparks and flames with
  smoke; **a wreck is the remade model at its worst**, not the archive's
  second detail level, and a thrown part is its remade part, burning.

**Back to the original:** *Mech models* off, which Classic is; Enhanced's
column has drawn the remade since B13 wherever a chassis has a package, the
archive's elsewhere (the owner's Q13 of stage 8, ADR 0071, `RULE` version
51, placeholders; before it both columns were off until every chassis had
a package); `MERCS_MECHS=archive` for a flight.
**Classic flies the archive's Mechs and with them the archive's cockpit**
(B12, the owner's note 4 of stage 7): the review launcher's Classic flights
set `MERCS_MECHS=archive`, and a restart as Classic draws the archive's
whatever the launch drew (ADR 0063, a placeholder).

### Remade textures are generated from recipes in place of the archive's

**Built 2026-10-03 (T4) and 2026-10-04 (T4a), not flown; off by default.**
[ADR 0047](decisions/0047-remade-textures.md), draft, decisions 10 and 11.

Under `MERCS_TEXTURES=remade`, each image the GPU world renderer draws (the
world's faces, the backdrop's, the floor) whose pixel key has a committed
recipe is drawn from its remade albedo, normal and ORM maps, through F4's
material slots. The maps are generated into a per-user cache from the
recipe, which keys the original by its decoded pixels. Each takes the
original's role, broad colour and tonal range, and is otherwise a new, more
realistic material at 2048² (`MERCS_TEXTURES_SIZE=1024` the lower tier). 214
recipes are committed: ground, metal-panel, vehicle-prop, paved, facade and
signage. A mission starts on the originals and takes each remade texture
as it is read or made. The original draws its 64² and 128² images flat,
with no material maps.

**The archive actors take the remade albedo** (T4a, the owner's answer 5
to wave 2): every image an archive Mech, vehicle, aircraft, emplacement or
wreck binds whose key has a recipe is drawn by the CPU stage from its
remade albedo with its levels, under either world renderer, lit by the
stage's own flat light per face; the normal and ORM maps are not used
there. The remade Mechs keep their own. The original draws its actors'
64² and 128² images as they are.

- Lever: `MERCS_TEXTURES=original|remade` (with `MERCS_TEXTURES_SIZE`,
  `MERCS_TEXTURES_BUDGET` MiB, `MERCS_TEXTURES_WAIT=1`, `MERCS_TEXTURE_CACHE`);
  `MERCS_TEXTURES_ACTORS=off` keeps the actors' originals.
- **The world's material maps are block compressed (BC7)** on a GPU
  that has it, a quarter of their memory (ADR 0047 decision 10; on by
  default since the owner judged the look, 2026-10-11). Each map is
  encoded once a machine and kept beside the texture cache, so a
  mission's first flight loads its maps' encoding (about 40 s on
  `sig2scn1`) and later ones do not. `MERCS_TEXTURE_COMPRESSION=off`
  uploads them uncompressed.
- The world's materials reach the GPU world renderer under the linear
  filter alone, and the option **switches the GPU world on** where the CPU
  stage is chosen (the owner's answer 3 of wave 2, F3b; the log says so
  once). The archive actors, which the stage draws under either world
  renderer, take their remade albedo there (T4a, the owner's answer 5); a
  world face the stage draws with an actor's image takes that image's
  albedo too. The nearest fetch (Classic's) and the software renderer draw
  the original's everywhere; under the nearest fetch the log says so.

**Back to the original:** `MERCS_TEXTURES=original`, or unset, which is the
default until each family has the owner's review.

### What the original paints as a light holds against the scene's light, in the remade textures

**Built 2026-10-04 (T3e), not flown; rides on the remade textures, so off by
default.** [ADR 0047](decisions/0047-remade-textures.md), draft, decision 12.

The 16-bit build lights every textured world face by the scene's light and
nothing else: no image, texel or world face of its own is drawn at full
light (only a shot's subtree, by its node). Its lamps, screens, light bands
and fire are paint, as dark as the wall they are on when the face is in
shadow. The 8-bit build marks what glows by palette entry: its light ramps
leave 16 to 47 (fire, blue-white, red), the sky ramp and 224 to 255 fixed
at every level and through its fog, and of the world's images only the
light panel uses them.

Under the remade textures, sixteen recipes name their lights (the blue-lit
bands and sills, the computer screens, a keypad, the launchers' red lamps,
the light panel, the fire of the burning colony): those texels are drawn at
least at their full colour whatever the scene's light gives the face, a
floor and not an addition, so a lit face by day looks as before. The fog
covers them as the 16-bit device fogs every face.

- Levers: `MERCS_EMISSION=off` (the lights drawn as paint),
  `MERCS_EMISSION_FOG=clear` (they show through the fog, as the 8-bit ramps
  have it); both only under `MERCS_TEXTURES=remade`.
- No window is lit: no original lights one. The generator can light a share
  of a facade's windows; whether any should is the owner's question.

**Back to the original:** `MERCS_EMISSION=off`, or the remade textures off.

### Enhanced's cockpit view follows the aim, and the reticle stays centred

**Built 2026-09-27.** [ADR 0044](decisions/0044-the-pilot-sits-inside-the-remade-mech.md).

The original keeps its cockpit view level as the torso tilts, and the
reticle rides the tilt up and down the frame. Enhanced tilts the view with
the aim instead, so the reticle stays in the middle, the modern way (the
owner's call). Classic keeps the original's. The aim, and every shot, is the
same either way.

**Back to the original:** Options, Presentation, *the cockpit view follows
the aim* off; `MERCS_VIEW_PITCH=level` for a flight.

### Enhanced draws its own HUD, and the cockpit's screens carry pages

**Built 2026-09-30.** PLAN_ENHANCED_HUD, E1 to E8.

The original's HUD is palettised pixel art at a 320-by-200 design scale.
Enhanced draws a new one over it, from the same state, with the original's
elements it replaces left out, and the remade cockpit's screens carry
designed pages. Nothing the HUD shows is read back. Classic keeps the
original's, to the pixel. Among what the new HUD shows: a Clan Mech by the
name the player's side would give it, each unit's faction and pilot's
rank, the enemy's missile lock (the original's own, restored in the same
session, which it announces once with `ENEMYFIR`) and the missiles coming
at the player.

**Back to the original:** Options, Presentation, *the Enhanced HUD* off;
`MERCS_ENHANCED_HUD=0` for a flight.

**Its sides are named where the parts stand** (2026-10-01, the owner's).
On most chassis the archive's `OBJL` tags are mirrored against the
sections' names: the section the game calls the left arm stands on the
Mech's right, and the hits, the thrown parts and the dash's doll all go by
the tags. The Enhanced HUD's damage table, its combat log and the damage
screen's stand-in name each left/right pair (torsos, arms, legs) by the
side its part stands on (`mech_silhouette::named_by_side`), so the table
agrees with the doll beside it; the owner had read the original's names
against the doll as a mirror. The simulation's section numbers, the
Classic HUD and the computer's spoken lines keep the original's names.

**Two things it changes beyond drawing** (E9, 2026-10-01, the owner's):
**no message bar** under it (every line; the voice still speaks them),
and **at the Mech's destruction the camera holds in the cockpit 1.8 s**
while the cockpit fails, where the original leaves it on the very frame;
then the original's outside camera eases out of the eye and orbits the
wreck for its two seconds, **counted from the cut** rather than from the
death, which would leave 0.2 s of it ([external-camera.md](behavior/external-camera.md)).
With the Enhanced HUD off the bar is the original's and the cut comes at
once. **And it draws a lead marker**, which the original has only under a
cheat code: the original's own AI lead point for the selected unguided
weapon ([hud.md](behavior/hud.md), *The lead marker*); Options, Graphics,
*the lead marker* off.

### Less flashing eases a nuke's flash in

**Built 2026-09-30**, a choice on the Graphics tab, off by default.

The original jumps the palette to its flash in one step when a nuke goes
off. With *less flashing* chosen, the flash ramps up and back as the
effects' own shorter flashes do, and the Enhanced HUD's blinking warnings
stay lit. It is for players who find sudden flashes a problem.

**Back to the original:** it is the original unless chosen: Options,
Graphics, *less flashing* off; `MERCS_REDUCE_FLASHING` unset.

### The Starport does not draw its one glitched announcement

**Built 2026-09-20, unflown.**
[ADR 0032](decisions/0032-the-glitched-starport-announcement.md).

The Starport's chatter table (`0x100BB2B0`, 25 entries) holds one damaged
recording. Item 88 carries a **95 ms burst of full-scale noise at 1.297 s** —
0.886 RMS against 0.036 for the rest of the same clip, 25 times its own speech,
and four times the loudest 20 ms in any other announcement the room draws. The
owner reported it as "a harsh moment of loud static noise"; the numbers are the
archive's own PCM, by way of `--export-shell-sounds`.

The picker, the weighting and the table are the original's and stay recovered
whole. One entry is withheld where it would be drawn, and the drawn table is
derived from the recovered one at compile time so the two cannot drift. The
entry is dropped rather than replaced with silence, which already carries six
of the twenty-five draws and would otherwise carry seven.

**This is a damaged asset rather than a recovered defect of the module** — no
instruction is being declined — and it is the first omission under
[ADR 0023](decisions/0023-recovered-defects-the-campaign-does-not-reproduce.md)'s
principle that is not one of its own two. It was built with a lever on
2026-09-20 and the lever was scrapped the same day on the owner's instruction:
he is confident the clip never plays in the original either. **If he is right
this is a repair, not an omission**, and what would settle it is reading the
Starport's picker at `0x10072619` to see whether its index arithmetic reaches
this slot at all — one other picker's is known to differ from a plain uniform
draw. Until then it is filed as the more conservative of the two readings.

**Back to the original:** nothing. A switch for a defect nobody wants is dead
code, and this one is 95 ms of full-scale noise.

### Every Mech's armour and structure is doubled

[ADR 0014](decisions/0014-durability-scale.md). Accepted. **Superseded as
Enhanced's default by the original's difficulty (D6, `RULE` version 39, a
placeholder; see the top of this register):** the factor is 1.0 in both
columns since then, and the stepper survives as Custom's extra factor over
the level. What follows is the rule as it stood, and as a recording made
before 39 still replays.

Every Mech's authored armour and internal structure is multiplied by two when
a mission is assembled. On `lut4scn1` a Timber Wolf goes from 207 front armour,
23 rear and 114 structure to 414, 46 and 228.

**Armour and structure move together**, so every ratio inside a chassis is
preserved. That matters because two rules read those figures rather than just
displaying them: the breach criticals fire on *this hit breached with structure
left*, and the two-stage leg restores a fraction of the section's own
structure. Scaling only the armour would quietly re-tune both.

**Durability was doubled rather than damage halved**, so every damage figure in
the game stays the archive's own — the weapon catalog, the splash shares, the
collision and landing damage, the ammunition explosion. A shot still does what
its record says; only the things it hits got tougher.

It reaches the player and the AI by the same call, which
`crates/mercs-app/tests/integration/durability_scale.rs` asserts on both the mission's own
spawn and a `--mech` substitution.

**Back to the original:** `MERCS_DURABILITY=1`. Any positive number works, so
`1.5` and `3` are the same lever at another setting.

### A leg holds once, and the second time it goes

[ADR 0013](decisions/0013-leg-loss-survival-roll.md). Accepted and flown.

The module draws `0..99` when a hit empties a leg and takes the leg only at 95
or above, restoring it to **one point** of structure otherwise. A restored leg
is one point with no armour, so every later hit empties it and draws again —
which makes the cost of a leg a number of **hits** rather than an amount of
damage, and so makes a weapon's rate of fire decide it. A twenty-missile
volley, a twenty-round machine-gun burst and twenty clan ER large laser shots
all take a leg 64% of the time, because the damage never enters the rule.

This project restores the leg to **half** its own authored structure and marks
it; the next hit that empties it takes it off through the module's loss arm
unchanged. So a leg costs `armour + structure + half the structure`, in damage,
whatever delivers it.

Two conditions of the module's arm are kept under both rules: the forced path
never holds, and an actor whose type is not `1` never holds.

**The head's own draw is untouched.** It has the same shape and the same
argument would apply, but a headshot that always killed is a larger change than
was asked for.

**Back to the original:** `MERCS_LEG_LOSS=classic`.

### Overriding a heat shutdown costs a third of the centre torso, not the Mech

Built 2026-09-11, unflown. The owner's rule, and the module's is harsher rather
than gentler.

Above `100` heat the original destroys a Mech that is not overriding after
twenty seconds. A Mech that **is** overriding draws a trial instead, and the
trial cooks off a live ammunition bin — or, finding none, destroys the Mech
too. So there was never a reprieve: overriding trades twenty deterministic
seconds for a memoryless trial that is shorter on average.

**A pilot never sees any of that**, which is why the owner reported that
overriding costs nothing. The trial is `random_mod(4000 / delta) < 3` and
`random_mod` reads a fixed 127-entry table, so its chance is the count of
entries satisfying `entry % bound < 3` — and at every frame rate at or above
thirty a second, **no entry does**. The rule is written down correctly and the
module's random source cannot deliver it.

This project delivers it, and softens it. The interval is the one the module's
own two constants describe, `4000 / 3` ticks or about 7.4 seconds of overriding
above `100`.

An episode that finds a live ammunition bin cooks it off as the module does and
**does not kill for it** — the explosion's damage lands, its death arm does not.
An episode that finds none takes **a third of the centre torso's internal
structure**, so a laser boat can override once for a payable repair bill, twice
at real risk, and dies on the third — through the destruction an emptied centre
torso already causes, not a new rule. `MERCS_HEAT_OVERRIDE_SHARE` moves that
share; a half kills on the second.

**So a Mech carrying ammunition buys time and pays in bins**, spending one an
episode with each explosion's damage landing where the bin sits, and joins the
structure curve when it runs dry. The laser boat is still the one that pays
fastest, which is where the owner pointed.

**Back to the original:** `MERCS_HEAT_OVERRIDE=classic`, which restores the
draw — unwinnable and all — and kills a dry Mech on the first episode it wins.

### A Mech's armour facings turn with its torso

[ADR 0016](decisions/0016-armour-facing-follows-the-torso.md). Built
2026-09-09, unflown.

The module measures a shot's course against the object's own yaw, which the
physical update integrates from the **leg** turn rate. The torso twist is a
separate quantity on a separate structure and the facing test never reads it.
So in the original a pilot who twists ninety degrees to fight something on his
flank presents it his **rear armour** while looking straight at it, and past
ninety his front is his back without his legs moving.

Everything else about that shot uses the twisted torso: which section, which
node comes off, where the impact effect goes. The facing alone reaches past the
torso to the legs. This project measures against the torso heading instead.

Only the facing moved. The frame a shot is carried into to find the *section*
is still the legs', because that is the frame the part boxes are placed in.

**Back to the original:** `MERCS_ARMOUR_FACING=classic`, which also says so on
the console so a flight report can name which rule it flew.

### Sounds pan softly instead of hard over

[ADR 0011](decisions/0011-sound-device.md). Accepted and flown.

The recovered pan law takes the sine of the listener's heading less the sound's
bearing, times ten thousand, clamped — which puts every sound a third of a
degree off the axis hard left or right, a right-arm laser's own impact
included. The owner remembers the original doing exactly that, calls it a bug,
and flown side by side prefers the soft law: the same bearing and the same sign
with the sine at its natural scale across the clamp's half-width, hard over
only at ninety degrees.

**This was the project's first deliberate departure on the owner's judgement.**
It lives in the client; the sim's `classic_pan` stays as read.

**In both presets since V11 (2026-10-19), a correction.** Classic's column
played the hard-over law until `RULE` version 36 (a placeholder); the owner's
Q19 of stage 6: "the hard panning of the original doesn't sound good. we'll
keep our soft panning for both and consider it a bug-fix." A Classic career
saved before it takes the soft law; a recording keeps what it was flown
with; the review launcher's Classic block no longer sets the lever. See
[ADR 0058](decisions/0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
section 5.

**Back to the original:** `MERCS_AUDIO_PAN=classic` (the flight reads Custom).

### An aircraft whose path ends out of sight flies on

[ADR 0032](decisions/0032-aircraft-fly-on-past-their-path.md). Accepted 2026-09-18; built and flown the same day, working as the owner expected.

**The original's**: a type 5 path task set `oneshot` ends once its last point
is reached and leaves the object where it is (`0x1000EFB1`–`0x1000EFC6`; the
runner's removal `0x1006810A` does not touch the node). Missions author
fighters and departing dropships to fly out to a last point far off, and the
original's draw reach is read to cull them there: past the `VIEW` far, 80,000
on most maps (*inferred*; it conflicts with the far mountains the owner saw on
`tra1scn1`). This client draws out to the fog, 256,000 on `lut4scn1`, so the
owner saw `lut4scn1`'s three Draconis Aerotechs fly in and stop dead in the
sky.

**Here** a one-shot that stops beyond the `VIEW` far from the player, at least
2,000 units above the ground, still moving and not descending, carries on
along its last segment at that segment's speed for 1,000,000 units more, then
stops. Measured over every one-shot in the archive
(`lut4s_fighters_fly_on_past_where_their_paths_end` pins `lut4scn1`):

- **Flies on**: the fighters of `buz1`, `iva2`/`iva4`, `lut2`, `lut4` and
  `sig1`, the dropships leaving `dom1`, `dou1`, `mcc1` and `mcc4`, `bet4`'s
  helicopter, `spa2`'s carrier and ships, `lut2`'s laser streaks.
- **Stays as authored**: every truck, car and supply vehicle (on the ground);
  every landing or falling dropship, the Jaguar's crash and its debris, and
  `spa2`'s harpoons (descending); `tra2`'s parked fighters; and `wol1`'s
  helicopter, which stops 19,840 from the player's start, in plain view.

**Measured in the wrong frame until `RULE` version 38** (wave 5, G8; a fix
to this departure, both presets). The two tests took the end as the
authored point, z not negated, against the player's runtime position: the
distance grew as the player walked toward the object. In the owner's flight
1792335497 it put spa2's JumpShip 202,200 from him, beyond spa2's far of
200,000, where it stood 100,200 off, and the ship flew off the harpoons it
had docked against: "the jumpship that harpoons the side of the iceberg
doesn't remain attached to the harpoons (it keeps going)". Both builds leave
it docked. The ends are now placed in the runtime frame
(`MovingPlacement::world_point`). Over the archive's 76 one-shots
(`fly_on_census`), 32 qualify either way, and from the player's spawn one
decision moves: `bet4scn1`'s `BET4ARE2` #1, a craft that stops 100 m up,
measured 319,184 off before and 31,059 now, inside bet4's far of 50,000, so
it **stays where it stops, in plain view**, as `wol1`'s helicopter does. The
other decisions depend on where the player walks. A flight recorded before
version 38 replays with the old frame; `MERCS_PATH_REPAIRS=before` is the
control. See ADR 0060.

**Back to the original:** `MERCS_PATH_END=classic`.

### Engaging the autopilot opens the throttle

[ADR 0033](decisions/0033-the-autopilot-opens-the-throttle.md). Accepted
2026-09-19; built and flown the same day, working as the owner expected.

**The original's** autopilot steers and leaves the throttle to the pilot: the
steer `0x1000A3B9` writes the turn alone, and the owner confirmed it in the
original. **Here** engaging it sets the throttle to full, once, as the lever's
new position; the pilot's next change takes it back, and the autopilot next
touches it at the last nav point, where it stops the Mech as the original
does.

**Back to the original:** `MERCS_AUTOPILOT_THROTTLE=classic`.

### A flying craft passes over a Mech harmlessly

[ADR 0041](decisions/0041-flying-craft-give-way-to-the-ground.md). Accepted
2026-09-25 after `Wol1Cam1`'s flying DropShip killed the owner and then a
lancemate; built the same day, unflown.

**The original's** actor sweep meets every actor with every other in one
sphere test (`0x10034973`), flyers included. `wol1scn1`'s `DROPZ` has a 3,200
radius and cruises 3,750 over the ground, so its sphere reaches the ground. A
Mech it flies over is pushed down into the ground, struck on the head, and
charged for a landing on the push.

**Here**, under Enhanced, a ground actor's sweep leaves every flyer out. The
flyer still meets it on its own sweep and is pushed clear, so it cannot sit
inside a Mech. Its weapons and orders are unchanged. Since `RULE` version 30
(V9, a placeholder) a flyer is a craft whose model is drawn more than a
metre off its support, which takes in `AIRCRFTA`, whose frame rests on the
ground; before it, the rest height alone left that helicopter out
(`MERCS_FLYER_CLASS=rest`, and every recording made before it).

**Back to the original:** `MERCS_FLYERS=classic`.

### A missile lock is earned for any launcher aboard

[ADR 0051](decisions/0051-a-lock-for-any-launcher.md). The owner's rule,
given after his headset flight of 2026-10-11; built 2026-10-12, unflown.

**The original's** lock (`0x1006D794`) is earned only while the selected
weapon, the one cursor at `mech+0xDE0`, is guided, and is in band at that
weapon's ranges. Firing a laser group leaves the LRMs aboard without a lock.

**Here**, under Enhanced, every guided launcher the Mech carries that can
still fire stands in for the selected weapon: the lock is earned while one is
aboard and in band where one of them locks. The cone, the dwell and the
beacon are the original's. The HUD draws the lock whatever is selected, and
the lock tone waits for a guided launcher ready.

**Back to the original:** `MERCS_MISSILE_LOCK=classic`.

### A missile lock needs a sight line to its target, in both presets (F5, F6, Proposed)

[ADR 0051](decisions/0051-a-lock-for-any-launcher.md), its sight-line and
F6 sections. The owner's rule, 2026-10-13: "The player can missile lock
targets through terrain and other solid surfaces currently, we need a check
to prevent this." Built 2026-10-13 for Enhanced, unflown. **A correction in
Classic too since 2026-10-14**, his Q14: "Yes, classic too." **And a NARC
beacon's lock holds through cover**, his Q15: "Yes it should, but the
missiles (generally) need to be fired in an arc upwards, a bit of an
advanced tactic used by players, lock first, then as you launch, aim your
mech's torso upwards aggressively, forcing the missiles up into the air,
getting them to arc back down on your target over the hill while the lock
is still valid. This should still apply." Built 2026-10-14 (F6), unflown.

**The original's** lock asks the world nothing (read in both builds: 16-bit
`0x1006D794`, 8-bit `0x10061740`, and the contact refresh that feeds them).
A target behind a hill or a building is locked, held and fired at as one in
the open is. A beaconed target is locked at once, before the band or the aim
is read.

**Here**, under both presets, no lock is earned or held while the ground
(the relief where it is raised, the floor plane elsewhere), a structure or a
sheet the simulation collides with stands between the player's eye and the
target, by the AI's line of fire's search (ADR 0035). A target that goes
behind cover loses its lock as one that leaves the cone does: the lock at
once, the dwell climbing back. A building that is the target does not block
itself; actors block nothing. **A NARC beacon's lock is spared**, as the
original's beacon arm asks nothing, so a salvo fired with the torso pitched
up can come down on a beaconed target over a crest. Missiles already in
flight keep the target their cycle latched, whatever the lock does after
the trigger. A recording made before `RULE` version 18 replays with the
original's lock, and one made before version 21 under Classic does too.

**Back to the original:** `MERCS_LOCK_SIGHT=classic`, or the options
checkbox off. `MERCS_LOCK_SIGHT=on` turns it on whatever the career says.

**Built with it, not a departure:** a NARC hit plants its beacon, the
original's rule (16-bit `0x10011204`, 8-bit `0x1000BE06`), which this
project read and never built until F6; a recording made before `RULE`
version 21 replays without it.

### A missile's arrival strikes the Mech it arrives at (a lever, in neither preset; M6, Proposed)

[ADR 0051](decisions/0051-a-lock-for-any-launcher.md), its M6 section. The
owner's Q8 of stage 2, "Yes, lets do that.", to the original's steering
point and "a missile within 1 m of it strikes outright, without the world
ray". Built 2026-10-15, unflown.

**The original** (both builds, `RULE` version 25's rule in both presets
here) steers a guided shot at its target's position, an actor's body
origin, and spends a shot that ends an update within a metre of it at the
next update without the world ray. On a static that is a strike. **On an
actor it delivers nothing**: the node it names is the chassis's `DUMMY`
top node, which the hit dispatch does not take for an actor's, so only the
terminal effect goes up. The report the owner answered described a strike;
the reading of 2026-10-15 found the burst.

**Under `MERCS_MISSILE_AIM=strike`** the arrival at an actor is delivered
as a hit where the shot stands (its section by the part its line meets),
with its heat and, for a NARC, its beacon. The flight reads Custom. It is
offered so the owner can choose (his question in M6's report), not built
into either preset.

**What stays this project's under the original's rule:** the target is
struck by its box (and a static's polygons) rather than the model's, and a
shot moves one tick an update rather than about two and a half a frame, so
far fewer shots arrive here than in the original (on `sig2scn1`, none of
640 LRMs fired at four Mechs in the open; but 17 of 24 Streak SRMs at the
35 t Mech's low box at 200 m). The 8-bit build's octagonal distance is not
followed.

**Back to the sphere's centre, this project's earlier seeker:**
`MERCS_MISSILE_AIM=sphere`, and every recording made before version 25.

### Enhanced's guided missiles steer at the target's sphere centre (the owner's option 3, 2026-10-15)

[ADR 0051](decisions/0051-a-lock-for-any-launcher.md), its M6 section. Both
builds steer a guided shot at the target's body origin and spend one that
ends an update within a metre of it without the world ray (a dud on an
actor). After MC7's comparison (`docs/wave5/missile-aim-comparison.md`) the
owner chose option 3: **Enhanced steers at the centre of the target's hit
sphere, with no arrival**, so a lofted salvo at middle pitch never hovers
over a light Mech, a building takes the whole salvo, and no missile is a
dud; **Classic keeps the original's**. `MERCS_MISSILE_AIM=original` flies
the original's under Enhanced (Custom), `sphere` the sphere's centre under
Classic.

### Under Enhanced, a disable objective is granted on a lost leg (A8, 2026-10-16; to fly)

[ADR 0056](decisions/0056-a-disable-objective-on-a-lost-leg.md) (a
placeholder number, as is `RULE` version 28). The owner, after the read of
rog1scn1's objective: "let's add an enhanced rule to grant it as soon as
the rogue loses a leg."

**The original's** "Disable Rogue Mech" (rog1scn1, group 0 record 6) asks
nothing of the world: it is a placeholder that five controls grant when the
living rogue misses one of its waypoint legs' deadlines (90 to 120 s) and
one control fails when the rogue is destroyed. Read in both builds (16-bit
`0x1004154A`, 8-bit the evaluator at `0x1002F238`-`0x1002FAB4`; neither
reads a leg's state). A legged rogue stops, and the objective is granted
only when the leg it was walking runs out.

**Under Enhanced** it is also granted the moment the living rogue loses a
leg (the leg arm's loss, drive `0.0`; not the hold at drive `0.2`), as one
of its controls would grant it, before the mission pass, so everything
after is the original's: its later destruction still fails the mission. It
applies to every objective of exactly that shape; the census finds only
rog1scn1's. **Classic keeps the original's.**

**Back to the original:** `MERCS_DISABLE_ON_LEG=deadline` (the flight reads
Custom), and every recording made before version 28.

### A missile's or an explosion's light fades with distance

[ADR 0052](decisions/0052-point-lights-fall-off.md). The owner's choice
(the wave 4 review's Q8), made after flying both laws in the headset on
2026-10-12.

**The original's** point lights reach a box: every face whose test point
lies inside the light's centre `±` its radius (200 m for an explosion) takes
the light's colour at full, by the cosine (`0x1002EC0A`). On the remade
world one impact lit a whole canyon wall or the whole raised ground.

**Here**, under Enhanced, a light weighs `(1 - (d / r)²)²` at distance `d`,
fading to nothing at its radius, on the world, the ground, the remade Mechs
and the cockpit alike. Presentation only: no light reaches the simulation.
An options checkbox in the Presentation group.

**Back to the original:** `MERCS_LIGHT_FALLOFF=off`, or the checkbox off.

### A mission's CD track plays from the remade soundtrack, looped with no gap — **built 2026-10-13, unflown**

[ADR 0053](decisions/0053-the-mission-music.md). The
owner's answers of 2026-10-13, and the coordinator's call on the loop.

**The original** plays one CD audio track a mission: the one its scene's
`MUSI` names, from the mission going live to its window closing, held with
the mission menu, the pause key and a lost focus, and looped by restarting
it at the CD poll after its end, so a disc track's mastered tail and the
poll leave a 4 to 6 s gap. Training is silent. **Both presets keep that
rule**: the same track for every scene, the same start, hold and end.

**Here**, under Enhanced, the track is the owner's remake, remade track NN
for CD track NN+1, run end into start with no gap. Under Classic it is the
player's own copy of the original's tracks from a folder they name, looped
as the disc; **with no folder set, Classic plays the remade set too, and
says so**. The music's level is the original's Music slider, stepped from
the mission menu's options and kept for the machine. Sound only. Two
switches in the Options page's Sound tab, *Music*.

**Back to the original:** `MERCS_SOUNDTRACK=originals` with
`MERCS_ORIGINAL_MUSIC=<a folder of the CD's tracks>` and
`MERCS_MUSIC_LOOP=disc`, or the Classic preset with the folder set.

### A mission's looping sounds, as recovered, with three small departures — **built 2026-10-15, unflown**

[ADR 0055](decisions/0055-the-sound-tasks.md) (number a placeholder);
[the sound tasks](behavior/sound-tasks.md). The owner's Q21 of stage 1.

**The original** loops the sounds its missions' `TSK\0` type 4 tasks name
(the fire's crackle, the rain circling the pilot on `wol`, taxiing jets,
DropShips, helicopters) at their nodes, heard from the camera. **Both
presets now do too**, by the original's rules. Three things differ, none of
which a pilot is likely to tell:

- **the pitch**: each pass draws a fresh pitch-table entry, as the original
  does, but from the runner's own generator rather than the simulation's
  shared random table, so sound cannot change the simulation;
- **the circles** a scripted block's emitters run are exact, where the
  original's per-frame steps widen them over a mission at a rate that
  depends on the frame rate;
- **a pause holds** the loops where they are (menu, `P`, lost focus, as the
  music), where the original ends them and restarts them from their
  beginning.

And as for every placed sound here, the pan is the owner's soft law and
there is no effects slider. Sound only.

**Back to the original:** `MERCS_AUDIO_PAN=classic` for the pan; the other
three are not switchable. `MERCS_SOUND_TASKS=off` plays none, as this client
did before.

### iva1's windmills are heard, in both presets: a correction (W8) — **built 2026-10-15, unflown**

[ADR 0055](decisions/0055-the-sound-tasks.md), *The windmills, and a
destroyed object's tasks* (W8); [the sound tasks](behavior/sound-tasks.md).
The owner's Q26 of stage 2b: "Yes, and play them in classic as well.
That's likely an oversight on the part of the developers that we'll fix."

**The original** cannot play `iva1are1`'s three `windmill` sound tasks:
their sound (351) is an `SFLX`, and the update hands a sound task's
resource to the middleware's file-image entry, which parses a `WAVE` and
nothing else, so the turbines are silent. **Both presets now play them**:
the `SFLX` decoded whole and looped like any other sound task's, at the
task's own level, range and pitch law. A turbine's removal ends its sound,
as the original ends every task on a destroyed object's list. Sound only.

**Back to the original:** `MERCS_SOUND_TASK_SFLX=silent`.

### The wind turbines' blades turn, drawn only (W8) — **built 2026-10-15, unflown**

[The spin tasks](behavior/spin-tasks.md). The owner's flight note on stage
2b's Q12.

**The original** turns `iva1scn1`'s six turbine blades through `TSK\0`
type 0 tasks, each about its own axle at 90 or 120 degrees a second (one
at 1,201, by a missing comma), until the blade or its turbine is
destroyed. **Both presets now do**, as recovered, with two differences, both
because following the turn would move the simulation, and both put to the
owner: **the blade's collider stays where the world baked it**, where the
original turns it with the blade; and **a destroyed blade's thrown wreck
starts from the baked angle**, where the original reveals it at the angle
the blade had reached. A shot meets a blade's baked box.

**Back to the blades standing still, as this client drew them before W8:**
`MERCS_TURBINES=off`.

### Blade 26 turns at 120 degrees a second, in both presets: a correction (W9) — **built 2026-10-16, unflown**

[The spin tasks](behavior/spin-tasks.md), *The sixth task lacks its last
comma*. The owner's Q7 of stage 3: "lets correct it."

**The original** reads `iva1are1`'s task `"26;0,0,1201.0"` as 1,201 degrees a
period with no period written, which comes to a second: one of the third
turbine's two rotors turns ten times as fast as the five other blades (90
or 120). The authors meant `120,1.0`, the rate of the faster blade (6 and
17) on each of the other two turbines. **Both presets now turn it at 120
degrees a second**, a data correction matched on the resource and the task
exactly as read (`mercs_app::spin_tasks::corrections`); the recovered scan
still reads 1,201. Drawn only, as the blades' turn is (the owner's Q8): no
collider, save or recording sees it, so no RULE version.

**Back to the original:** `MERCS_SPIN_TASKS=authored`.

### The ground carries detail (a rule, off under both presets)

[ADR 0048](decisions/0048-ground-relief.md). The owner's item 3 and his
answers of 2026-10-02 and 2026-10-03; built 2026-10-03 (G3), unflown, and off
until he has tuned it.

**The original's** floor is one plane at `y = 0`. The support query answers
the compiled `0.0` where nothing placed is under a point, a shot under the
floor's height dies on it, and only authored terrain sheets rise above it.

**Here**, with the rule on, the floor carries the relief function's heights:
up to a few metres of rolling ground and rocky unevenness at the starting
strength (4 m for grass and dirt, 6 m for rock), flat within 10 m of every
structure, 5 m of a road, 15 m of a path task's route and 30 m of a marker or
a spawn, and under every authored sheet. It enters the simulation as
ordinary kind-5 polygons in 64 m tiles, so a Mech stands on it, a shot lands
on it, the reticle and the AI's line of fire meet it, and the avoidance pass
lets an AI walk over it (every slope is under 30°, its walkable limit is
40°). The strength travels in the mission's rules with the switch, so every
player of a mission stands on the same ground, and a replay keeps it.

**Drawn as it is stood on** (G4): the floor quad gives way to the relief's
terrain, its finest level the simulation's own tiles, so a Mech is drawn on
the ground it stands on and a shot stops on ground that is shown. A cell the
relief leaves flat is drawn as the floor was, in its image, scale and light;
a raised one takes the same image lit by its own slope.

**Back to the original:** the rule off (the default), or
`MERCS_RELIEF=off` for a flight.

### The sprite tool's corner marks are cleared

[ADR 0042](decisions/0042-the-sprite-corner-marks-are-cleared.md). Accepted
and built 2026-09-25, after the owner saw dots at the corners of the PPC bolt.

**The original's** art carries a black texel at transparency 238 on each
corner of 121 sprite images, most likely the conversion tool's. The shipped
device keeps the transparency's high nibble, so it draws each one at one
level in fifteen: a faint dot at each corner of the sprite.

**Here**, under Enhanced, a corner texel at that value with nothing drawn
beside it is cleared when the mission's images load. Faint texels elsewhere
in an image are left, because the art uses the same value.

**Back to the original:** `MERCS_CORNER_MARKS=classic`.

---

## The repairs

### The Dropship door opens without the camera turning to watch — **built 2026-09-20, unflown**

Every other door in the shell takes the camera with it as it opens. The
Starport's Dropship door does not, because turning to it swings the view across
a part of the Starport that **was never built** — the owner reported it on
2026-09-20. Its target stands at x 6.8 against a reference aim at x -1, so the
turn is a wide one to the right.

The door still opens, still sounds, and is still clipped to its own opening. It
simply plays where it is, in the room's reference view.

**What would retire it:** building that section of the Starport, after which
the door takes the camera like the rest and the one-line exception goes.

**No lever**: it hides a gap in this project's own authored room.

### A sliding door is drawn only within its own doorway — **built 2026-09-20, unflown**

**And each door is given the pocket it slides into.** Clipping alone leaves the
cut edge abutting lit wall, which the owner reported as the doors pushing into
a solid object: measured across both office leaves, the drawn leading edge runs
0.1–0.3 m off static geometry the whole way, and there is no slot anywhere for
it to enter. A near-black prism is fitted at the far side of each doorway — the
leaf's own cross-section, 0.14 m deep along its travel — so the leaf disappears
into shadow rather than into a lit face. All four doors get one, including the
Starport's shutter, whose pocket sits above it because it rises.

**This is the first geometry this client adds to a room at runtime.** It is
fitted rather than authored: nothing is added to a package, it lives in one
function, and `Scene::fitted` is kept apart from the batch-paired mesh list so
it cannot be mistaken for authored content. Building the pockets into the
packages would be the honest fix and is the owner's call under
[ADR 0022](decisions/0022-authored-geometry-for-the-shell.md).

The owner reported the Starport's office door merging into the wall as it
slides, and suggested keeping the wall drawn in front of it.

**There is no wall in front of it.** Measured against the room's own triangles:
at the open pose, 196 of 224 sample points on the leaf's face have a clear line
to the reference eye. The wall the leaf travels along stands *behind* it — at
x about -15.6 against the leaf's -14.4 — and nothing covers the run it slides
into. The leaf is not sliding into a pocket; it is sliding along an open wall in
full view. A first attempt at setting the leaf back 0.1 m was written against a
pocket that does not exist, and is withdrawn.

So neither a depth bias nor a deeper inset can work, because there is nothing to
hide behind. The leaf hides itself: it carries a world-space half-space and
discards any fragment past it, in the shadow pass as well as the colour one, so
the part that has left the doorway is neither drawn nor casts a shadow.

**The plane is derived, not measured.** A door's resting pose fills its doorway
exactly — the same fact the arrival path already relies on when it discards held
door poses — so the half-space that pose occupies *is* the opening. Keep what is
inside it and discard what has slid past. Checked against the packages: the
office leaf keeps 100% of its closed pose and 0% of its open one, and so does
the Starport's shutter, which rises rather than sliding.

The alternative is to author the cover in Blender and re-bake, which would make
the room honest rather than only making it look right. That is a larger change
under [ADR 0022](decisions/0022-authored-geometry-for-the-shell.md) and is the
owner's call.

**No lever**: it corrects a gap in this project's own authored room, and the
original's doors are movies rather than geometry.

### The shell's doors slide instead of stepping — **built 2026-09-20, unflown**

The owner reported the doors as jagged, and as lacking the weight a sliding
door should have. Both are one cause.

The authoring pipeline bakes a pose about fourteen times a second, and the
client snapped to the nearest baked sample. A door's whole slide is eleven of
them — `SDOORA` is 11 samples over 0.781 s — so at sixty frames a second the
leaf stood still for four frames and then jumped 0.2756 m, ten times over.

It now blends between the two samples either side, so the same bake gives a
continuous slide. And because **every door is baked at exactly constant
velocity** — each of `SDOORA`'s ten steps is the same 0.2756 — the action's
*time* is eased rather than its samples, which gives the leaf its inertia
without touching an authored package and cannot double up with easing in the
bake, there being none. Measured at 60 fps the per-frame step now ramps
0.004 → 0.088 → 0.010 instead of alternating between nothing and 0.276.

Loops are interpolated but **not** eased: a light cycle or a monitor is a
continuous motion and easing one would make it pulse.

This is a repair rather than a departure — the original's doors are movies
played at their own rate, not stepped transforms — so it needs no lever.


These moved toward the original, or toward what the original's mechanism would
answer, and none has a lever back.

### The campaign screens stand over a rendered Mech bay — **built 2026-09-12, refused**

**What a pilot sees.** The shell's screens over a hall of Mech bays instead of a
black field, which is the P0 board's glass shell over the game's own rendered
hangar.

**Why it is listed here rather than as a repair.** The original's shell is a
different program and this one reproduces none of it; the hall is new
presentation over original scenery, which ADR 0021 already permits. It reaches no
mission and moves nothing in the simulation.

**Refused by the owner the same day.** The game's own Mech bays are period
set-dressing and read as such at UI distance. The replacement he asked for would
be geometry this project authored, which no other entry in this register
involves, and it is put as [ADR 0022](decisions/0022-authored-geometry-for-the-shell.md)
rather than taken. When it is built, the archive-assembled hall stays runnable
behind `MERCS_HANGAR=archive`.

### A wreck is no longer drawn inside the thing it is the wreck of — **built 2026-09-12, unflown**

**What a pilot sees.** One object where there were two. The training ground's
dropship stood with its own crashed hull inside it, and the compound's fence had
rubble against all nine of its sections. Across the archive's 108 missions,
**46,928 faces** were drawn that should not have been.

**Why.** A destructible object's `GT\0\0` record names a second placement, and
the loader hides it at load and reveals it when the object dies. That second
placement is **not** the wreck — it is a one-triangle stub, and the wreck model
hangs off the stub. `0x1005F52B` walks every node once a frame and sets the
hidden bit on any node whose parent carries it, so hiding the stub takes the
wreck with it. This project hid the stub alone, which is a single triangle and
therefore no visible change at all.

The pattern is the archive's, not one map's: of the 835 wreck placements in its
148 world resources, **831 hang under a stub some object hides**. The four that
do not are authored that way. See
[BWD authored contact flag words](formats/bwd-contact-records.md).

**Nothing in the simulation moves.** A wreck is node kind 4, which contributes
neither a support box nor a support polygon nor a collider, so hiding one changes
what is drawn and nothing else.

### A model is no longer drawn on top of the coarser models that replace it — **built 2026-09-12, unflown**

**What a pilot sees.** Cleaner structures. A `POLY` resource can hold several
*alternative* meshes of one object, and the engine draws exactly one of them;
this project drew all of them at once, so every such model carried its own
coarser versions superimposed and slightly differently shaped. It read as extra
structure rather than as a detail fault — the compound of `rec1scn1` appeared to
have rubble heaped against the inside of its fence, which is what the owner
reported.

**Why.** The loader hangs a block off a scene node when its flags carry `0x1000`
with `0x2000` clear, in ascending order of the numeric suffix in its name, and
the model draw `0x10055950` walks that chain and takes one entry. Blocks with
`0x2000` are parts of one model and are all drawn. Both arms appear in the
compound: the standing fence is two alternatives, its wreck is six parts. See
[POLY model geometry blocks](formats/poly.md).

**What it cost.** 685 of the archive's 9,153 `POLY` resources hold more than one
alternative, and 23,078 of 198,078 faces were being drawn on top of the model
that replaces them. `rec1scn1` falls from 3,527 triangles to 2,649 and each Mech
bay from 86 to 34.

**Nothing in the simulation moves.** The soak fingerprint is unchanged and so are
the support boxes, the support polygons and the scenery colliders — every
alternative sat inside the model that replaces it, so none of them was the outer
surface of anything.

**One half is still owed.** The selection depends on the viewer's depth and a
world is assembled once, so this selects at depth zero — the nearest alternative,
which every shipped chain keys at `1`. The maps measured never reach the switch
within their fog, but selecting per frame belongs to the renderer and is not
built.

### Scenery a mission includes stands where the mission puts it — **built 2026-09-12, unflown**

**What a pilot sees.** Buildings that were not there. The compound mission's
four Mech hangars stand inside its fence instead of 130,000 units outside it, and
its courtyard is a courtyard. 40 of the 108 mission maps gain scenery this way,
74 placements in all, and a Mech can walk up to any of it and be stopped by it.

**Why.** A world resource that includes another places it with a transform
record standing before the include, and this project resolved each resource of a
closure on its own and so applied none. Every included building was drawn at its
own authored coordinates, which for a resource authored about its own origin
means the world origin. The owner reported the empty courtyard from a flight.

The mechanism is not a field in a record: the transform accumulator is a single
global, `0x1009FC00`, and the include arm at `0x100731B0` neither saves nor
clears it, so the first block inside the included resource captures whatever was
standing. So the repair is one of *sequencing* — the closure walk descends at
each include instead of consuming a resource whole and then descending. See
[BWD world construction](formats/bwd-world-construction.md).

**It moves collision geometry, which is why it needs a flight.** The static
contacts of 45 of the 66 placed resources travel with the buildings they belong
to, and so do their support boxes and their scenery colliders. The soak
fingerprint moves with it. Nothing about spawns or navigation points moves: no
placed resource carries either kind of record.

Two measurements say it is the right way round rather than merely different.
The mean distance from a mission's navigation markers to the nearest placed body
falls from **69,710 to 16,617** units on `gra3scn1` and from **12,190 to 6,192**
on `rec1scn1`.

### A Mech's windscreen reflects the sky — **built and flown 2026-09-12**

**What a pilot sees.** Another Mech's canopy is blue glass carrying a moving
reflection of the clouds, instead of a flat pale panel. It slides at the
mission's own sky rate and turns as the pilot turns.

**Why.** The owner reported the instructor's Catapult drawing its canopy as an
opaque colour and asked for the mechanism to be recovered rather than
approximated. It is: the windscreen is class 5 on texture channel `0x8C`, the
one channel the textured submission `0x10001081` animates, and the same
channel a `skydome`'s cloud sheet names. This project had recovered the scroll
and the rotation as the *sky's* alone and drew every Mech with the animation
held still, so the canopy sampled one fixed corner of the sheet.

**The part that is a departure.** The scroll and the rotation are the
original's. What is not settled is whether the original keys the sheet on a
canopy: the submission mode comes from the image's mode word, which would key
it, and the class says the opposite. Keyed, the gaps show the hull's plating,
which is what the owner flew and rejected. So the client composites the sheet
onto the mission's own `background` — the colour the sky's gaps show
everywhere else — and draws the result opaque. **`MERCS_CANOPY=keyed`
restores the sheet as authored.** See [the cockpit](behavior/cockpit.md),
*The sheet is a layer*.

**The pilot's own canopy, from inside, is untouched** and still an open
question: it is class 4 rather than class 5 and is a different mechanism.

### A shot meets the section its line actually crosses

The hit volume is the recovered box and the impact is recorded where the
segment **entered** the target rather than where its step ended, and the
section is the first tagged part box the shot's line meets from that entry.
Before, a shot resolved from the box's face and recorded its endpoint, which
could be deep inside a Mech or past it.

This is an approximation of the module's mechanism rather than a copy of it:
the original descends its model hierarchy to the polygon actually struck and
reads that node's section tag, where this project meets one box per actor and
then ray-marches the tagged part boxes inside it. The three repairs below are
all places where that approximation was giving an answer the module never
would.

### The head can be hit at all

Built 2026-09-09, unflown.

The node the archive tags as the head is the cockpit windshield, and its box
lies **inside** the box of the torso body node above it on 44 of the 52
spawnable chassis. Since the resolver answered with the first box the line
struck, a line reaching the windshield had already struck the torso, and the
head took **no hit anywhere in the game**: zero across five chassis and about
26,000 casts.

The resolver now drops a struck box that holds another struck box whole,
treating a shared face as containment, because the windshield's outer face *is*
the torso body's on every chassis measured. The corpus says the rule is narrow:
of 48 nested pairs across the 52 chassis, 44 are the head inside the centre
torso, three are a centre-torso node inside another and one is a Pegasus laser
pod.

A frontal cockpit shot now finds the head on 46 of the 47 chassis that tag one.
The Savanna Master is the exception, and it is a chassis fact rather than a
rule fault: it is a hovercraft whose head tag is not a cockpit above a torso.
From the flanks the arm still answers, which is what the original's surface
descent would say too. The head's share of hits is now 0.6% to 2.2%.

**What it restores:** the head's one-in-five kill, the cockpit destruction
path, and every critical behind it.

### The hit boxes turn with the pilot's twist

Built 2026-09-09, unflown.

The part boxes were placed by the legs' heading and the body's pitch and
nothing else, while the drawn model is posed by the pilot's pan and tilt as
well. So a twisted Mech was drawn facing one way and struck facing another.

The resolver now carries a shot's line back through the twist before meeting a
part the twist moves, about the chassis's own torso pivot, using the
presentation angles the drawn model is posed by — the pan whole, the tilt
halved, both zero while the reactor is down.

**The membership comes from the model's hierarchy, not from the section tags**,
because the two disagree: the hips are tagged centre torso and must not turn,
or a Mech's waist would swing its legs. Over the 52 chassis, 50 of which have a
torso: 46 heads turn, 94 arms turn, 52 centre-torso boxes turn and 71 do not,
and no leg turns at all.

The cockpit is what made this matter, being small, far from the pivot, and —
since the repair above — a part shots actually land on.

### Rear armour is decided by the shot's course

Built 2026-09-09, unflown.

The module takes the heading of the projectile's own velocity, subtracts it
from the target's heading, and calls it a rear hit when the difference is
inside ninety degrees either way. The impact point is never consulted and
neither is the shooter's position.

This project asked instead whether the entry point lay behind the target's
centre plane, which is a different question wherever a round is not aimed at
the middle of a Mech, because the entry point sits on the face of a
world-axis-aligned box that at an oblique heading stands well outside the
chassis. Measured on a Timber Wolf, the two rules disagreed on 380 of 5,696
casts, and at the flank bearings the old rule sent up to **49% of front-arc
torso hits to rear armour**. Under the recovered rule the front arc is 0.0% and
the arc astern 100.0%, at every target heading.

The departure in ADR 0016 sits on top of this repair, not instead of it.

### A critical names only what the Mech actually carries

Built 2026-09-09, unflown.

The computer's component switch is selected by the equipment code over a
hundred, and classes 0 through 3 are the four LRM sizes. **An empty assignment
is code zero, whose class is zero**, and 8,194 of the archive's 22,698 active
critical slots hold nothing. So a breach roll landing on a blank announced
*Critical hit : LRM* — most often on an arm, which carries twelve slots and
mounts three or four.

The module never reaches its switch for a blank, because it names the component
from **inside** the walk that looks for the mount carrying the code. This
project announced first and walked afterwards. Message only: no simulation
state reads it.

---

### A Mech's parts darken as its sections are hurt

Built 2026-09-10, unflown. **A repair, with one question inside it that is the
owner's.**

The original computes a four-bit level per body section from what is left of it
and writes it into every model node the section's `OBJL` tag names; the per-face
surface filter reads it back and folds it into the light the face is drawn with.
This project computed nothing and drew a Mech that had lost both side torsos
exactly as it drew one fresh off the pad. It now computes the level and folds
it, on both devices, from one expression above the device seam.

**Which way the fold goes is authored per map**, `PLNT +0x3C`: 21 of the 68 maps
wash a hurt section **towards full brightness**, and the other 47 take an arm
whose arithmetic collapses — `(16 - level) / 16` truncated to an integer is zero
for every level the mechanism accepts, so on those maps a section goes black on
its first level rather than grading down to it. Both arms are read to the
instruction and both are built.

**A hurt section now grades down to black on every map**, which is a departure
from both of them, and it is the owner's call after flying all three. The report
that opened it was *limbs still don't darken*, and the cause was that the two
maps he flies are brightening ones; he then found the split himself, parts
darkening on `sol5scn1` and not on `sol4scn1`.
`MERCS_DAMAGE_SHADE=classic` restores the module's own choice, arm for arm.
See ADR 0019's presentation group. **Classic too since 2026-10-14** (the
first entry of this document): "Damaged part darkening seems to be missing in
classic mode as well ... don't forget this in future please."

---

### An effect no longer draws through the world

Built 2026-09-10 and flown; **the ground glow joined it 2026-09-11 and is
flown too**. **A departure, not a repair**, which is the surprising half.

The owner reported on `sol4scn1` that a projectile, an impact, debris or a
light on the far side of map geometry is visible through it. That is what the
original does. Depth is a device-wide state in the renderer plugin interface
and there is no per-submission switch: two of the three plugins compare, both
less-or-equal and both writing, and `zredline.dll` has no depth buffer at all.
What puts an effect in front is the depth the **engine** hands it — the sprite
builder submits every corner with a reciprocal W of one, while a world vertex
carries the focal length over its distance — so an effect beats every world
fragment farther from the eye than the focal length, and on the plugin with no
buffer it beats everything by being drawn last.

An effect now stands where it is: tested against the buffer and writing
nothing, so the world hides it and overlapping effects still blend. The square
is tested at **the near face of the ball it stands for**, its anchor pulled
towards the eye by half the square's own world side, because an impact card is
anchored on the surface it hit and testing it at the anchor cuts an explosion
in half against the wall it just struck — which the owner flew, in 2026-09-08,
and which is why the pass was put in front of the world in the first place.

**The yellow glow on the ground took another day**, because that pass was not
touched with the others: the owner flew the change on 2026-09-11, reported the
effects correct, and reported the glow still drawing through terrain. It now
stands where it lies under the same lever, pulled two device steps towards the
eye rather than by a world-space distance — a glow is draped on the ground
rather than standing in front of it, so its compare against that ground is a
tie and what breaks the tie is the depth buffer's own step. See the client
handover, *The ground glow, and the layer that had no depth*.

`MERCS_EFFECT_DEPTH=classic` restores the original's, glow included.

**Classic too since 2026-10-14** (the first entry of this document): the
owner flew Classic, saw effects "rendering through geometry and through the
cockpit", and asked for it "for classic as well as enhanced mode".

---

### The alpha strike is on `G` rather than `SHIFT+p`

Built 2026-09-11, unflown. **A repair with a moved key**, and the key is the
only part of it that departs.

`FIRE_ALL_WEAPONS` opens a firing cycle on every ready weapon at once, with no
heat test, no range band and no ammunition test. It is the fifth of the weapon
update's five input commands and this project reproduced the other four and not
it, so a pilot had no way to commit the whole loadout. That part is a repair:
the behaviour is the module's, to the write.

**The key is `G` here and `SHIFT+p` in the shipped `GAMEKEY.MAP`.** `p` is this
client's pause, and the three fire groups have already been moved once for the
same kind of collision — off `Z`, `X` and `C` to `[`, `]` and `\`. `G` was
chosen because it is unbound in **both** maps, so it will not have to move again
when the rest of the original's bindings are recovered, and because it is the
only firing command a pilot can reach without taking their right hand off the
aim.

**It is a default and not a decision.** The owner's direction, 2026-09-11: the
settings will carry a keybind utility with two standard configurations, a
**classic** one matching the original's map for a pilot who wants to see what
that was like, and a **modern** one aiming at MechWarrior 5's bindings as
closely as possible. So `SHIFT+p` is the classic binding for this action and is
recorded here for it; `G` is the modern default until the modern configuration
is built against MW5, and **it was chosen on reach rather than on MW5 parity**,
which is a check that configuration should make rather than inherit.

---

### Weapons converge on the crosshair, and an AI Mech can shoot uphill

Built and flown 2026-09-11. **Two changes with one lever between them**, and only
one of them rides it. See [ADR 0018](decisions/0018-weapon-convergence.md).

**The departure, and a correction to it (2026-09-19).** It was argued on a
misread. This project fired every weapon exactly along the torso's aim, took
that for the original's rule, and read the owner's memory (arm lasers wide up
close, closing in with range) as confirming it. **The original converges**:
the creator aims each projectile from its muzzle at the aim distance along the
aim (`0x1006DD6D`). That distance follows the reticle ray onto an actor or a
registered static within 0.2 s, and drifts back out to 50,000 over 20 s
otherwise. So on a Mech the original's crosshair was right; on the ground, or
just after swinging off a target, it was not.

What the shipped policy does: every weapon is aimed from its own muzzle at the
point the aim ray meets as the shot leaves, whatever the crosshair is over (an
actor, a building or the ground), never nearer than a hundred metres, which is
invented and has its own switch. **What is left of the departure** is that
choice of point: the instant follow, convergence on the ground and on
unregistered scenery, no drift, and the floor. See ADR 0018, *Read this
first*. Whether it is still worth keeping is the owner's call.

`MERCS_CONVERGENCE=classic` restores the original's point (parallel fire until
2026-09-19), and `MERCS_CONVERGENCE_MINIMUM` takes a distance in world units
or `off`. **An AI actor takes the original's point under either setting**, so
that its closing aim's error carries into where its volley goes (ADR 0018,
*The lever and the AI*).

**The repair, which is not behind the lever.** An AI actor could not aim up or
down **at all**: its aim was a ground bearing between two Mechs' *feet*, and
nothing anywhere set an AI's torso tilt, so every AI shot left level from
whatever height its muzzle sat at. Against a shorter or taller chassis, up or
down a slope, or at anything jumping, it missed vertically and nothing corrected
it. An AI now aims at its target's centre mass in elevation as well as bearing,
and its firing window tests both. A Mech that cannot shoot uphill is broken
rather than faithful, so this goes in either way.

**And what a pilot will notice about the enemy.** With convergence on, an AI's
aim *closes* on its target rather than being right or wrong at each opportunity,
at a rate its authored skill decides. A target that stands still or comes
straight on is hit by most of a volley; one that keeps moving across the line of
sight stays ahead of the aim, and the closer it is the further ahead it stays.
The instructor's line for it is *speed is life, you go slow, you die*.

---

### The fog's altitude term is off — **built 2026-09-12**

`0x1006A594` scales the fog's visibility byte by `density[0] / camera_y`,
floored at `density[1]`, and that byte multiplies **every** vertex's — so a
camera high enough for the quotient to fall below one is fogged at *zero
depth*, arm's length included. It is not a distance fog thickening; it is a
wash over the whole picture, in the mission's own `fog=` colour.

The rule is recovered and is not in doubt. It is off because the owner, who
plays the original, reported it as wrong: the scene brightening as he climbs,
and the external view — whose camera sits higher — brighter still. Measured
on `tra1scn1`'s opening frame, whose fog colour is a bright `250,200,150`:
the cockpit eye at 2,204 units would be 9 per cent washed at zero depth and
the chase eye at 5,849 would be 66.

Two things beside his eye support it. The consumer chain has an unverified
link — which submission modes enable the device's fog is *not read*, and is
the `probable` of `frame-draw-reach.md`'s status line — and the same document
records him confirming a blue sky where that reading would paint the dome
entirely in the fog colour. And the archive mostly declines the term: of 79
records, 26 author `density[0] = 0`, which switches it off outright, and 22
author 24,000 — 240 metres, which no Mech reaches. It bites on 21, which
author between 1,000 and 8,000: ten to eighty metres, inside the relief of
their own terrain.

The **depth** fog is untouched and is what a pilot should see.

`MERCS_FOG_ALTITUDE=classic` restores it, and `--selftest`'s `fog:` line
prints the curve by eye height either way.

---

### The wol maps' mist is a layer of fog with depth, under Enhanced — **built 2026-11-14**

The five `wol` scenes author a level mist sheet 233 units up (the dome
`skydomf`) and the only negative altitude term of the 94 records
(`density=-0.005,0.1,0`, a wash below 2 m and no depth fog). On the
original's flat floor no eye goes under either. Enhanced's relief takes
the ground down to 60 m below it, and a pilot under the sheet saw no fog
at all. Under Enhanced the sheet is therefore left undrawn and a level
layer of fog with the same top takes its place: its density rises with
depth below the top, and every surface and the sky's rays are fogged by
the stretch of their sight line under it (ADR 0207, option C, the owner's
choice). Classic keeps the sheet.

**Back to the original's look:** `MERCS_FOG_LAYER=off` (the sheet, no
layer); Classic.

---

### A Mech with nothing left to fire runs, or rams — **built 2026-09-11**

Was missing entirely. An AI Mech that has emptied every bin now takes one more
attacking pass three times in four, and otherwise either turns and withdraws or
closes with no standoff at all and **blows itself up** beside what it was
shooting at. Which of the last two it takes is the pilot's: one who is not
elite always runs.

**None of it is a choice.** The block is the manoeuvre dispatch's own tail, its
gate is the module's *has weapons and not one can fire* test, and the two
thresholds it rolls against are the behaviour presets this project already
decoded. **No lever.**

A pilot will not see it often: it wants a fight long enough for a Mech to run
dry, which no mission in the thirty-minute soak manages. See item 5 of
project notes.

### The AI jumps — **built 2026-09-11**

Was a stand-in; is not one any more, and it was standing in for the wrong thing
entirely. A pilot will now see enemy Mechs leave the ground: four of the
fourteen combat-manoeuvre arms work the jump jets, and two of those are among
the ones an engaged actor reaches most.

**Whether an actor may jump is authored per chassis and always was.** The
original asks its own routine for a jump charge, a working thrust and heat under
a limit; the thrust is derived from the authored rating at construction and is
what a lost jet or a dead gyro takes away. Three of the eleven actors on
`lut4scn1` carry a rating, and this project decoded it all along.

Two arms it had already built were half built with it. **Manoeuvres 4 and 11
hold the jump button down** from the moment they start — arm 4 straight up for
five seconds, arm 11 to its right for two — where this project had them
standing still and shooting. Arm 4 ends when it is two thousand units above what
it is firing at, which is why it has an early ending at all.

**No lever**, because none of it is a choice: every arm is the module's. See
[ai-targeting-and-navigation.md](behavior/ai-targeting-and-navigation.md), *The
arms, and what each initialises*.

### The installed-equipment critical effects are built — **2026-09-11**

Was a stand-in; is not one any more. Losing an actuator, a heat sink, a jump
jet, the gyro or the engine now costs what the module charges for it, and the
cockpit critical kills as it always did there. The one piece still missing is
the **cockpit damage** a sensor or arm-actuator critical causes — thirty-four
HUD elements each stepped to a damaged form — which this project has no HUD
state for. See [damage-resolution.md](behavior/damage-resolution.md), *The
installed-equipment arms*.

**No lever**, because none of it is a choice: every arm is the module's.

### A group command fires its whole group at once — **built 2026-09-11**

**Corrected 2026-12-08: the reading below is wrong, and Classic now does what
the original does** (`RULE` 129, ADR 0241's amendment). `0x1006D4F2` loops
(`jne 0x1006D51E` at `0x1006D5FF`; the 8-bit `0x10061570` the same): every
group command of the original opens **every ready weapon of the group** at
the press; a held key re-fires only the repeating classes at their recycle;
the release steps the cursor. So the module's keys did fire a group at once,
and this entry's departure was the port's one-weapon walk, not the volley.
From `RULE` 129 **Classic's column sweeps as the original does**
(`MERCS_GROUP_KEYS=walk` for the walk, a Custom flight); **Enhanced keeps
what follows unchanged** (the walk under chain fire, the volley under group
fire, `MERCS_GROUP_FIRE` as below). Under Classic's sweep `MERCS_GROUP_FIRE`
and the toggle change nothing for a group key. **From `RULE` 133 (ADR 0260)
Classic's chain trigger is the original's too, with one weapon cursor**: a
press fires the cursor's weapon only if it is ready at the press, else
nothing for that press and the busy sound `WEPNBUSY` (`0x15D`); the release
steps the cursor; the number keys and Tab write the cursor the trigger fires
and the group keys select, and every HUD shows it. Before 133 (and under
`MERCS_GROUP_KEYS=sweep`) the trigger fired the number keys' weapon, a
recycling one as soon as it came ready if held, with no sound and no step,
beside a second cursor the group keys walked. A net game keeps 129's sweep
(the wire carries no cursor). **The cursor's start** (2026-12-08): the
original's Mech init puts its one cursor on slot 0, so a mission opens with
weapon 1 lit and the first trigger press fires it. Classic's one cursor
starts there; under Enhanced and 129's sweep a mission started for play
selects weapon 1 as the pilot's first input (recorded; a replay adds none).
**From `RULE` 134 (ADR 0266, the owner's correction on checklist 8) a
Classic group key follows the toggle**: under chain fire it selects into its
group and acts as the chain trigger on it, one weapon a press marched by the
release, the busy sound on one not ready; under group fire it sweeps. The
original's group keys sweep under either state (lane read-chain, both
builds): Classic departs from it only in which button carries the trigger's
behaviour, because his fire buttons here are the group keys. `;` and the
trigger are 133's. A net game under Classic flies the walk below (two
cursors).
**From `RULE` 135 (ADR 0267, the owner's ask of 2026-12-09) each of an
Enhanced Mech's weapon groups is in chain fire or group fire by itself**, as
MechWarrior 5 has it: the toggle acts on the selected weapon's group, a group
key follows its own group's mode and the trigger the selected weapon's
group's, and the Enhanced HUD's group squares show each group's mode
(outlined chain fire, lit group fire). The original has one flag for the
whole game. Classic keeps it (134); `MERCS_GROUP_KEYS=walk` and Classic's
net game keep the whole Mech's toggle. From protocol 30 (tester feedback
item 32) an Enhanced net game and co-op mission fly 135 and 137 too, each
pilot told his groups' modes; before, they kept the whole Mech's toggle.
**From `RULE` 137 (ADR 0272, the owner on checklist 9, block 8) every held
Enhanced group key fires its own group in its own mode**, whatever other keys
are held: group 1 held under group fire keeps firing while group 2's press
fires group 2 as its mode says. The original has one fire latch for every
group command (`+0xE40` bit 0) and so did the port: under 135 a chain fire
group pressed while another key was held fired nothing. Each key has its own
latch now; the trigger and `;` keep the Mech's. `MERCS_GROUP_KEYS=groups` is
135's.
Before, both presets started with nothing selected and the trigger fired
nothing until a weapon key (`MERCS_START_WEAPON=none`). Under the one cursor a
group key naming a group with no selectable weapon leaves the cursor, as the
original's select writes only on a find. Kept as written:

The owner's rule, and the module has nothing like it.

**The module gives one weapon of a group, or every weapon on the Mech, and
nothing between.** All four of its group commands — `FIRE_WEAPON_GROUP` and the
three group bytes — reach one routine, which advances the weapon cursor and
opens a cycle on the single slot it lands on. The only routine that opens more
than one is the alpha strike: one caller, no group filter, every weapon. The
fire latch clears only when no command at all is held, so holding a group key
repeats that one weapon rather than walking the group.

**And `TOGGLE_GROUP_FIRE` changes none of that.** Its flag has exactly one
reader, and that reader decides only whether the *held trigger* is promoted into
the group command. A pilot firing with the group keys could toggle all day and
see nothing.

So *group fire* named a state that did not exist for the keys it appears to be
about. Here it does: with group fire engaged — `\`, the original's own key — a
group command opens a cycle on **every ready weapon of that group at once**,
and chain fire keeps the module's one-at-a-time walk.

**Holding the key keeps the whole group cycling**, each weapon at its own
recycle, until it is released. That half is the **module's own rule** rather
than a second departure: its slot loop re-fires a weapon whose recycle has
elapsed whenever a group command byte is held. The only reason a pilot never saw
a group do it is that the module never puts more than one weapon of a group into
the cycle. A weapon whose record clears `repeats_on_hold` still waits for a
fresh press, as it does on every other firing path.

**This is what makes five groups on five mouse buttons worth having**, and it is
the only reading of the computer's own *Group fire engaged* a pilot will expect.

**Back to the original:** `MERCS_GROUP_FIRE=classic`, which keeps the
one-weapon walk whatever the toggle says.

### A Mech is shot where it is standing, not where it spawned

Built 2026-09-11, unflown. **A repair, and it is ours rather than the
module's.**

The owner reported on 2026-09-10 that a prone Mech's drawn hit volume lies
where the Mech lies, while shots register against where it was standing
before it fell — and that a previous session had told him otherwise. He was
right.

The projectile pass builds each actor's swept box from the **placement
record**, and the step republished only the Mech's position into it, never its
heading. So every actor's box was turned to the heading it spawned at for the
whole mission, the player's included. **Standing, that is nearly invisible**:
the box is a tall column, roughly symmetric about its own vertical axis, so
turning it changes little and it still covers the Mech. **Prone, it is the
whole fault**: a pitched box is long and thin along the body, so the heading
decides which way across the world it lies, and a Mech that had turned since
spawn was tested against a box lying in a different direction from the one it
was drawn in.

The heading is republished now, beside the position. **The soak's fingerprint
moved** — `0xe5922c76cd45e8fb` to `0xe6fa3b9a626c71d4` — which is what a change
to where shots land must do.

---

## The stand-ins that change play

Each is a choice standing in for something not yet recovered or not yet built,
and each names what would retire it.

### The MercNet panel chimes on an event the original has no panel for

**Built 2026-09-20, unflown.** The owner asked for the ComStar chime when the
MercNet panel opens. The original has no MercNet panel: `0x10074399` launches
`mercnet.exe` as a separate process, calling `_AIL_shutdown` first, and that
executable is 16 KB with no audio in it at all.

The **sound** is recovered and is not a guess. Item 84 is the ComStar
terminal's chime, which the owner identified from the archive; the original
holds it in the Starport at level 20 and plays it on the route to the terminal,
blocking until it finishes. This client's MercNet panel *is* that terminal — its
focus was already named `ComStarTerminal` before any of this. So the item and
the level are the original's and only the **event** is this client's.

Two readings from the binary missed before the owner settled it: item 80,
because the screen carrying a ComStar-branded control looked like the panel —
it is the registration screen, and item 80 says *"Enter callsign"*, which is
what he heard — and item 117, the archive's one unplayed tone of roughly the
right shape. The binary can say which screen holds a sound and at what level.
It cannot say what the sound is.

**No lever**, because the original's answer is silence and
`MERCS_SHELL_SOUND=off` reaches it.

### The Dropship's briefing panel announces itself, and the original's does not

**Built 2026-09-20, unflown.** The owner asked for the original's panel sounds,
naming the MercNet chime and *"the dropship computer panel for briefing and
such"*. The first is recovered and wired: the original starts a 1.6-second
announcement as the screen carrying its ComStar control comes up, and this
client plays the same item when the MercNet panel opens.

**The second has nothing behind it.** None of the original's four
dropship-side screens starts a sound on arrival — that is a recovered
negative, not a gap in the reading, and it is in
[shell-audio.md](behavior/shell-audio.md) under *Interface sounds*. The
closest recovered thing is a 7.6-second announcement that one of the two
mission-world screens plays, but only when the career's screen word reads
`0xC01B`, and **which screen that is has not been recovered**. It is pushed by
the Mech bay and by the office, which is why the briefing is the guess.

So the Briefing plays it and the choice is labelled at its site, in
`crates/mercs-client/src/shell_sound.rs`, with a test that fails if the
stand-in flag is cleared without the recovery behind it.

**What would retire it:** recovering screen `0xC01B`. If it is the briefing
this becomes a recovered binding; if it is not, the row goes and the Briefing
is silent, as the original's dropship is.

**No lever**, because there is no recovered behaviour to put back — the
original's answer here is silence, and `MERCS_SHELL_SOUND=off` reaches it
along with everything else.

### `TARGET_AT_RETICLE` casts a ray, and the original's rule is not recovered

**Built 2026-09-12, and it replaces an older stand-in rather than a recovered
rule.** The `q` key used to take the nearest hostile whose **ground bearing**
was within ten degrees of a direction read off `MissionRuntime::aim` — a field
written only when the player's weapon cycle emits a shot, so it held the
direction of the *last shot fired*. Elevation was not consulted at all, ten
degrees is the AI's firing window rather than a crosshair, and the nearest
hostile in the cone won however far off the aim it was. The owner reported the
key as *very flakey, if at all functional*, which is all three faults at once.

It now casts the ray a shot would take from the player's aim origin and names
the first actor the ray meets, through the same `projectiles::segment_hit` and
the same swept volumes a projectile is tested against, so the key's answer
cannot disagree with what a shot would hit. Scenery and the ground are among the
candidates, so an aim into a wall names nothing rather than naming what stands
behind it.

**Neither rule is the module's.** The acquisition keys' own selection is not
recovered — `sensor-contacts-and-target-lock.md` records the *contact ring* the
cycling keys walk and the validator that gates it, and nothing yet says how the
original resolves "what is under the crosshair". What would retire this is
reading that; until then the ray is this project's answer and it is a better
one, not a recovered one.

No lever, because the behaviour it replaces was also invented and there is
nothing recovered to put back.

### A spawn's fall does no damage

A spawn's first landing charges nothing. It was written (2026-09-07) when
`iva5scn1`'s spawns, over ground the support walk did not yet cover, fell
29,000 units and **the two lightest Mechs died before the mission had
started**, and it blamed the coverage. **That reading was wrong** (G10,
2026-10-20): both builds place a spawn at its marker's height and let it
fall, and what spares an early landing in the original is its damage gate,
shut until the first Mech's start-up is running; this stands in for that
gate. Since `RULE` version 46 every spawn starts on its ground (the entry
*Spawns set on their ground*, above), so nothing falls for it to spare; it
still covers `MERCS_SPAWN_DROP=fall` and every recording made before 46.

**Back to the original:** `MERCS_SPAWN_FALL=harmful` (and the gate is not
modelled).

### Sounds fall off with distance

The recovered volume law is flat within a mission and the owner's flights of
the original say it is not. Until the reading finds where the difference is
made, the client scales a placed sound by its distance and drops it past a
cutoff. It lives in the client and nowhere lower; the sim's laws stay as read.

### Two AI behaviours are suppressed rather than invented

- **The circle-strafe's yaw is off.** The recovered contribution is `±450 << 16`
  added to a leg-yaw field whose full scale is `1024` — 28,800 times full
  deflection, with no clamp between it and the yaw rate, which would turn a
  Mech's heading into noise. The arm is gated behind a torso-pan limit that no
  store in the module ever writes, so the original almost certainly never runs
  it. Everything else about the manoeuvre is reproduced.
- **AI actors are taken to carry no jump jets.** The selection reads a field on
  the AI object this project does not populate, so manoeuvre 5 becomes
  manoeuvre 0. `false` suppresses a manoeuvre rather than inventing a jump.

### A sensor or arm-actuator critical does not damage the cockpit

The rest of the installed-equipment families are built (see *The repairs*).
What is left of this stand-in is one arm: `0x10017BD1`, which for the local
player steps each of the thirty-four HUD elements to a damaged form on a draw
— half of them on a sensors critical, a fifth on an arm actuator's. This
project carries no damaged form for a HUD element, so those two families cost
the slot and the message and nothing else.

It is also a divergence in the **shared random stream**, because the draws are
not taken: `StepReport::criticals_unbuilt` counts these so the gap stays
visible rather than silent.

---

## The defects deliberately not reproduced

Two, both on the campaign's transaction surface, both recovered to the
instruction and both **without a lever**, by the owner's decision of 2026-09-11
recorded in the campaign plan section 11 and argued in
[ADR 0023](decisions/0023-recovered-defects-the-campaign-does-not-reproduce.md).
They are declared where the code is, at
`crates/mercs-campaign/src/lab.rs:13`–`:17`.

**Neither is flyable yet**: the store and the repair screen are milestone 5's,
and what is decided here is what those screens will do.

### The store's repair does not stall for 150 ms, and cannot hang

[The lab transactions specification](behavior/campaign-lab-transactions.md),
*Repair*. Recovered and confirmed.

**What a pilot would have seen.** A repair in the store pauses for about a
sixth of a second before anything happens, every time — and, if the machine
has been up for close to 49.7 days, does not come back.

The delay is a spin against a millisecond timer whose comparison is unsigned
and takes no account of the counter's wraparound. Begun close enough to the
rollover, the comparison never becomes satisfied on the expected side and the
loop does not terminate promptly. The specification's own recommendation is
that a reimplementation must **not** reproduce the unsigned comparison; this
one omits the wait entirely, since there is nothing the sixth of a second was
for.

Everything else about the repair is the original's, the parts that make the
economy: the scan takes the **last** damaged match rather than the first, and
the stored value is left alone, so repair-then-sell converts a 15% credit into
a 60% one for 15% spent.

**Back to the original:** nothing. A switch for a defect nobody wants is dead
code, and this one is a hang.

### A repair selection that costs nothing does not trap the screen

[The lab transactions specification](behavior/campaign-lab-transactions.md),
*The zero-cost stall*. Recovered and confirmed.

**What a pilot would have seen.** A repair selection that happens to net to
exactly zero leaves the screen's pending flag set. The balance is untouched,
which is right, but the screen prompts again on the next attempt to leave, and
again, and does not stop.

It is reachable whenever a selection's cost comes to exactly zero, which the
specification lists among the edge cases a reimplementation has to cover rather
than as a curiosity. Here the zero case takes the same path as any other cost:
computed, charged, and the screen closes.

This is the one the owner was asked about directly, and the answer is the one
quoted above: the defect is omitted everywhere and gets no lever, because
nobody would turn it on.

**Back to the original:** nothing.

---

## The additions

### Weapons converge on the crosshair — **built 2026-09-11**

[ADR 0018](decisions/0018-weapon-convergence.md), accepted. It was listed here
while it was a decision with nothing behind it; it is now two entries above,
*Weapons converge on the crosshair, and an AI Mech can shoot uphill*, split
between the departure it is and the repair that rides in with it.

**What this entry said, and what was wrong with it.** It first recorded that
the owner remembered the original as converging, then withdrew that: asked
directly on 2026-09-11, the owner remembered arm lasers landing wide at close
range and closing in with distance, which was read as parallel fire and as
confirming the reading. **Corrected 2026-09-19**: the reading had stopped one
call short, and the original converges on its aim distance (`0x1006DD6D`).
The owner's memory fits that too, since over open ground the distance rests at
50,000 and the fire is nearly parallel. The first memory was nearer the mark
than the reading. What remains a departure is the choice of point; see the
entry above.

### The shell's Mech bay is geometry this project authored — **built 2026-09-12, unflown**

[ADR 0022](decisions/0022-authored-geometry-for-the-shell.md). Accepted.

**This is the first polygon in this project that was not decoded out of
`MW2.PRJ`**, and it is the reason this register's opening sentence needed a
caveat: it is a register of *rules* changed, and this is the one place where
*content* was added.

The campaign shell's backdrop is `assets/bay/mech-bay.scene`, a text file this
project wrote, read at load. The owner asked for it after flying the hall built
out of the archive's own Mech bays and finding the game's set-dressing "a bit
hammy".

Four things keep it from spreading:

- **A mission may not draw an authored polygon**, which is the whole content of
  the decision. `architecture::no_mission_crate_knows_the_authored_scene_format`
  is the check.
- **No archive bytes are in this repository.** A scene names a `CEL` symbol and
  the client resolves the image from the player's own archive, through the same
  decoder and the same two gates a mission's face image goes through.
- **The archive-assembled hall is still runnable**, behind `MERCS_HANGAR=archive`.
- **Nothing here reaches `mercs-sim`**, so the simulation cannot see it and the
  soak cannot move on it.

Two changes in `mercs-render` ride in with it and neither moves a mission.
`device::VertexShading` lets a submission ask for its light to be interpolated
across the primitive rather than taken from its first vertex; it defaults to
`Flat`, every mission pass issues `Flat`, and the vertex record did not change —
both devices were already carrying three intensities per vertex and using one.
`raster::Lighting::directional` scales the directional half of the recovered
`ambient + (1 − ambient) × lambert`; it is **one** everywhere but the bay, where
it is turned down because the recovered expression has no handle for a room.

### The hangar says what its market is — **built 2026-09-13, unflown**

[ADR 0021](decisions/0021-the-shell-ui-system.md), which accepted that every
campaign screen is new work rather than a reproduction. No new decision is
needed for this and none was taken; it is listed because it is **new text on
screen that the original does not have**, and the register is where those go.

The hangar's FOR SALE list carries a line over it: *this market is the current
contract's; what is not bought, and what is sold back, goes when the next
contract opens*. The constant is `MARKET_NOTE` in `mercs-shell`, and its own
doc comment says the same thing this row does — the original says nothing.

**It is there because the rule behind it is invisible and expensive.**
`Offered` belongs to the contract and is replaced whole every time a definition
loads, which is recovered behaviour and is not changed here: a Mech sold back
to the bay stands on that list until the next contract opens and is then gone
for good. A player who cannot see that the market turns over cannot make the
decision the rule asks of them, and the original left them to find out by
losing a Mech.

**Back to the original:** nothing, and no lever is offered. The screen the text
sits on is this project's own composition under ADR 0021, so there is no
original screen for a switch to restore — the only thing a lever could do is
blank a caption.

### A Mech on the FOR SALE list shows no pilot — **built 2026-09-13, unflown**

[ADR 0021](decisions/0021-the-shell-ui-system.md). A **presentation** choice,
sitting above a recovered write that is left exactly as it is.

Every Mech row the shell draws carries a pilot line — that line is the shell's
own addition, part of the composition ADR 0021 accepted. On the offered half it
is deliberately blank, in `Shell::offered_mech_line`, and what it is hiding is
real recovered state.

**What the engine holds.** `bay_sell` clears the **crew** record's assignment
and leaves the sold Mech's own `assigned_crew` alone; only the next `bay_buy`
resets it. That asymmetry is the module's, read to the instruction in
[the lab transactions specification](behavior/campaign-lab-transactions.md)
under *Mech bay transactions → Sell*, and it is reproduced here. So a Mech
sitting in `offered.mechs` after a sale still names a pilot who is back on the
roster and drawing a salary, and `Shell::mech_line`, which resolves that
identity against the roster, would print the live name on a Mech the company
does not own.

**The choice is which layer lies.** Clearing the handle in the engine would
make the screen honest by making the save wrong, and the recovered writes are
the thing this project protects; so the suppression is in the view, one
function wide, and the record underneath still says what the original's says.

**Back to the original:** nothing. There is no original screen to restore, and
the state a lever would expose is still there — a save written after a sale
carries the stale handle exactly as the module's would, which is the property
that matters and is the one a test can check.

### The shell plays music, one bed per room — **built and flown 2026-09-20**

[ADR 0030](decisions/0030-the-shell-music.md). Accepted.

The original played CD audio tracks. This client plays the owner's own eight
instrumental pieces, which are committed under `assets/shell-music`, and
chooses between them by the room the shell is showing: the MechBay, the
office, the starport and the Dropship each have their own. Two of the eight
are placed by situation rather than by room, both his: *Preemptive Tension*
joins the Dropship's rotation between the missions of a multi-mission
deployment, and *Repair and Rearm* fades in over whatever is playing while the
player works in the MechLab or at repairs **on deployment**.

`MERCS_MUSIC=off` is the switch back to a silent shell, which is what this
client did before today. `MERCS_MUSIC_VOLUME` sets the level, default `0.55`,
and `MERCS_SHELL_MUSIC` moves the directory.

Music gives way to the briefing, the takeoff movie and the endings, ducking in
0.35 s where a room change takes 1.4 s. **Nothing of it reaches `mercs-sim`**:
the player is owned by the shell's window handler, which is dropped before a
mission is built, so a mission silences it by construction and the soak cannot
move on it. Since 2026-10-13 the bed fades out over that 0.35 s as it is
dropped, and the mission plays its own CD track from the moment it goes live
(*A mission's CD track plays from the remade soundtrack*, above).

The decoder is a vendored libopus 1.5.2, BSD 3-clause, linked into the client
rather than run as a helper the way libsmacker is — the reasons are in the
ADR, and they are the licence and the fact that a bed decodes continuously
where a movie is converted once.

---

### The cockpit zoom

[ADR 0012](decisions/0012-cockpit-zoom.md). Accepted.

`Z` steps the magnification through `1`, `2`, `4`, `8` and wraps; `SHIFT+Z`
returns it to `1`. The steps are invented and their constant says so. It
applies to the cockpit view alone and to the world rather than to the cockpit's
structure, and nothing of it reaches `mercs-sim`, so the simulation cannot see
it and the soak cannot move on it.

### The compass turns with the torso

The owner's account (2026-09-25): the original's compass strip turns with
the torso's facing and its green band points at the legs. The binary's
overlay pass reads as the legs on the strip and the twist on the band,
and the client drew that until his report. It now draws what he
describes. Whether this is a departure or a correction is open until the
actor's `+0x60` yaw is read; see `behavior/hud.md`, *The compass*. The
radar's map cone, which reads the same two figures, is unchanged.

---

## The ruleset switch, which these become entries in

[ADR 0019](decisions/0019-the-ruleset-switch.md). Proposed 2026-09-10.

Every departure above arrived with an environment variable of its own, and a
player who wants the original's rules has to know all five. The shell will carry
a **Ruleset** section instead: one preset with **Classic**, **Enhanced** and
**Custom**, over the individual settings. Touching any one moves the preset to
Custom, so the page never lies about what is running, and a career records which
it was played under.

**Classic sets durability back to one**, which is why a preset is worth having:
the doubling exists to answer repairs that are still in place under Classic
rules, so leaving it doubled would make a Classic fight interminable rather than
faithful. Stand-ins are deliberately outside the preset, and so is presentation.

**Classic hit registration was considered and declined**, with the numbers in
the ADR. The original's defect is real and read to the instruction — a
projectile's first collision tick sweeps a garbage segment — but no weapon class
in the game covers even 100 m inside one tick, so the defect costs a shot the
first 0.1 to 6 metres of its travel and cannot be what made the original miss.

## Every lever, in one place

The MechLab preview uses anatomical side IDs above the recovered OBJL tags,
at the owner's request after reviewing the screen on 2026-09-13. Paired geometry
bounds resolve the sides, including Linebacker's opposite arm convention.
[ADR 0024](decisions/0024-anatomical-sides-in-the-mechlab-preview.md) records the
94-pair census and the presentation boundary. The simulation retains its tags.

The gameplay ones. Rendering and diagnostic levers are in
the earlier project notes and
the GPU plan.

| Set this | To get |
| --- | --- |
| `MERCS_DURABILITY=1` | the archive's own armour and structure |
| `MERCS_MUSIC=off` | a silent shell, as before 2026-09-20 |
| `MERCS_MUSIC_VOLUME=0.0`…`1.0` | the music's level, default `0.55`, over the one the mission menu keeps |
| `MERCS_SOUNDTRACK=originals` | a mission's CD track from the player's own originals, not the remade set |
| `MERCS_ORIGINAL_MUSIC=<dir>` | where those originals are |
| `MERCS_MUSIC_LOOP=disc` | a mission's track looped as the CD was, its gap kept |
| `MERCS_MUSIC_ROLL=off` | a mission's track never rolls into another, whatever the pairing list says (M10) |
| `MERCS_MUSIC_PAIRING=<file>` | another pairing list than `pairing.txt` beside the remade soundtrack |
| `MERCS_MUSIC_SEED=<integer>` | the roll's seed, so a flight's rolls are heard again (the log gives it) |
| `MERCS_MUSIC_TAIL=<seconds>` | an instrument: every mission track from that many seconds before its end |
| `MERCS_SHELL_SOUND=off` | a shell with none of the original's own one-shots, as before 2026-09-20 |
| `MERCS_SHELL_SOUND_VOLUME=0.0`…`4.0` | a master over the original's own levels, default `1.0` (they are the original's until the owner's calibration sweep) |
| `MERCS_SHELL_BED_UNSET=classic` | the three room beds the original never sets a level on, back at its default of `1` in `127` — inaudible, as it has them |
| `MERCS_LEG_LOSS=classic` | the module's per-hit leg draw |
| `MERCS_DISABLE_ON_LEG=deadline` | a disable objective granted only at a missed waypoint leg's deadline, the original's (Classic's); `leg` grants it on the target's lost leg too (Enhanced's) |
| `MERCS_RELIEF_AI=recovered` | the recovered AI over the ground relief, Classic's: a crest holds an attacking actor's fire for as long as its manoeuvre lasts; `aware` sends it to close after two seconds (Enhanced's) |
| `MERCS_RELIEF=off` | the original's flat floor under Enhanced (Classic's); a number flies the relief at that strength, `on` at the career's |
| `MERCS_RELIEF_CLIFFS=0` | Enhanced's relief without recipe 6's cliffs (recipe 5's ground to the bit); `<height>,<frequency>,<steepness>` shapes them, `1,0.5,0.5` the default |
| `MERCS_ARMOUR_FACING=classic` | the legs deciding the armour facings |
| `MERCS_AUDIO_PAN=classic` | the hard-over pan law |
| `MERCS_SPAWN_FALL=harmful` | a spawn's fall damage |
| `MERCS_PLACE_PLAYER=0` | the player at the world origin |
| `MERCS_HITBOXES=1` | every actor's collision geometry drawn over it |
| `MERCS_NUKE_MARKERS=solid` | the nuke markers' invisible spheres stopping Mechs, as the original's sweep has them |
| `MERCS_PAIR_FRAME=positions` | the actor sweep's pair test at this project's positions, before `RULE` 30: a Mech's feet against a vehicle's frame, so `AIRCRFTA`'s sphere sits on the ground under it; `origins` compares two Mechs at their origins too, both builds' rule in full |
| `MERCS_FLYER_CLASS=rest` | Enhanced's give-way taking flyers by their rest height alone, before `RULE` 30, which leaves `AIRCRFTA` out |
| `MERCS_HEAD_THROW=kept` | a head kill that throws nothing, this project's before `RULE` 30 |
| `MERCS_FLYER_WRECKS=hover` | a flyer killed in the air left hovering where it died, burning, as both original builds leave it, before `RULE` 32 |
| `MERCS_WALK_OFF=follow` | a Mech walking off a cliff's top held to its face by the ground-follow band, this project's before `RULE` 32 |
| `MERCS_BUZ1_MESA=authored` | `buz1scn1`'s mesa 1,859 m tall with the play on its top, as both original builds draw it, before `RULE` 34 |
| `MERCS_BUZ1_MESA=w12` | `buz1scn1`'s mesa lowered as W12 built it, before `RULE` 44: its western wall split along a seam, slits under five rim notches, flat planes over its pits' ramps (drawn and stood on) and its runway 92 cm over the top |
| `MERCS_SPLASH_CENTRE=position` | a splash measured from the actor's frame on the ground, this project's before `RULE` 36: a burst on a helicopter's model never reaches it |
| `MERCS_WRECK_BURN=at-death` | a wreck's fire left where the death lit it (only a falling flyer's following it, and going out after ten seconds wherever the wreck is), this project's before `RULE` 36 |
| `MERCS_ROTOR=flipbook`, `spun` or `blur` | a helicopter's rotor disc as the 8-bit build's keyed blur flipbook (Classic's), the spun blades (Enhanced's) or the remade blur, against the flight's column (drawing only) |
| `MERCS_ROTOR_DEPTH=written` (or `unwritten`) | a helicopter's rotor disc writing the depth of every texel it draws, as before ADR 0150, so the water, plumes, sprites, beams and trails drawn after it behind it are hidden even where the disc is clear or faint; `unwritten` a disc that writes no depth at all, even at its blades; unset, both presets, the blades and hub (texel alpha 200 and over) alone write it, as the 8-bit build's far-to-near keyed draw covers what is behind only with drawn texels (drawing only) |
| `MERCS_THERMAL=whole` or `glass` | the light amplification read back over the whole picture, the cockpit with it (Classic's, the original's display), or through the remade cockpit's glass alone, the interior glowing (Enhanced's), against the flight's column; `MERCS_THERMAL_GLOW=<strength>` the glow, 1.5 by default since B13 (`0.6` B12's, `0` none; drawing only) |
| `MERCS_MECHS=archive` or `remade` | the archive's Mechs and cockpit (Classic's, the original's) or the remade wherever a chassis has a package, the archive's elsewhere (Enhanced's since B13, `RULE` version 51), against the flight's column; hardware only (drawing only) |
| `MERCS_ROTOR_SPIN_DOWN=0` (or seconds) | a spun rotor on a wreck stopped at once and unturned, V11's picture; any other number of seconds the spin-down's time (5) (drawing only) |
| `MERCS_WORLD_CLASS2=flat` | the world's class 2 faces (bet4's and wol1's rotor craft, mcc1's and mcc2's lattice towers) in class 2's flat colour, as before V12 (drawing only; under Enhanced the towers' lattice is steel whatever this says, `MERCS_WORLD_LATTICE`) |
| `MERCS_WORLD_LATTICE=keyed` | mcc1's and mcc2's lattice towers (standing, stump and thrown parts) as V12's keyed panels under Enhanced, not the steel V13 builds; Classic's always (drawing only) |
| `MERCS_BUZ1_OVERLAPS=authored` | both faces drawn where two of `buz1scn1`'s top sheets coincide, as authored: they fight in this project's depth buffer (drawing only) |
| `MERCS_WORLD_COINCIDENT=authored` | both faces drawn where a resource included again lays a terrain sheet over its own earlier copy (`med1scn1`'s streets), as authored: they fight in this project's depth buffer (drawing only) |
| `MERCS_PATH_REPAIRS=before` | the path tasks as before `RULE` 38: spa2's carrier unposed (not a number) for its last climb, the fly-on measured in the authored frame (spa2's JumpShip flies off its harpoons), spa2's cages carrying their Mechs up |
| `MERCS_SPLASH_SPHERE=origin` | a splash reaching by the farthest corner of its effect's model from the model's origin, this project's before `RULE` 40 (893 for a missile's impact), not the model's stored sphere (564), both builds' |
| `MERCS_LANDING_CREDIT=player` | every Mech's landing, and a death it causes, credited to the player, as both builds credit it, not to the last unit that damaged the Mech (a lever only; no career stores it) |
| `MERCS_BLAST_CREDIT=wreck` | a wreck's death blast and its pops, and a death they cause, credited to the wreck itself (nobody's tally), this project's before D8, not to the wreck's killer, both builds' (a lever only; no career stores it) |
| `MERCS_COLLISION_CREDIT=nobody` | a Mech that dies running into a wall, a building or the terrain credited to nobody, as both builds credit it, not to the last unit that damaged the Mech (a lever only; no career stores it) |
| `MERCS_FACE_TASKS=off` | every face a face task (`TSK` type 1) rewrites drawn as authored: spa2's cages grey boxes, the blinkers still (drawing only) |
| `MERCS_PALETTE_FACES=standin` | the world's class 0 and 1 faces in the invented class colour, lit, as before E6: sol1's beams grey, no glow (drawing only) |
| `MERCS_ARENA_GLOW=off` | sol1's and sol4's beams and beacons with no halo and no light, lit as Enhanced's other class 0 faces, and sol1's billboard lit (drawing only) |
| `MERCS_ARENA_BEACON=e6` (or a strength) | sol1's and sol4's corner beacons' halo and light at E6's strength (1) rather than the default 6, or at the strength given (drawing only) |
| `MERCS_ARENA_BEACON_SIDES=one` | each corner beacon's face and halo seen only from the side it faces, as both builds and E6, and its halo not pulled towards the eye: from inside the arena none shows (drawing only) |
| `MERCS_ARENA_BEACON_PULL=<metres>` | how much nearer the eye a beacon's halo is drawn so it clears the wall's top, 40 by default; 0 at the beacon (drawing only) |
| `MERCS_ARENA_BILLBOARD=lit` | sol1's billboard lit by the arena's light under Enhanced, as before E7, rather than at its own colours (drawing only) |
| `MERCS_ARENA_BEACON_BLINK=together` (or intervals) | sol1's four beacons blinking in step at the original's pace under Enhanced, as both builds blink them, rather than out of step with three slower; a list such as `3,5,4,7` sets each beacon's ticks a step (drawing only) |
| `MERCS_ARENA_SKY=day` | sol1's original day dome (blue fill, cloud sheet, sun) through the roof, as the 16-bit build draws it, rather than the night sky under Enhanced and the 8-bit build's black under Classic (E8b); `MERCS_ARENA_SKY_STARS=off` the night fill without stars, a number their density (drawing only) |
| `MERCS_ARENA_SKY_LIGHT=day` | under sol1's night sky (Enhanced) or black (Classic), the Mechs' windscreens, the remade cockpit's daylight and light, the frame's fill and a pane's sky on the mission's authored day sky, as before E8b, rather than the night's (drawing only) |
| `MERCS_ARENA_BEACON_APART=sol1` | sol4's three beacons blinking in step at the original's pace under Enhanced, as before E8b, while sol1's stay out of step (drawing only) |
| `MERCS_ROTOR_CENTRE=authored` | every rotor disc with its authored texels, in both presets: the blur and the spun blades off the hub (by 3.5 texels on `S_1AHUEY`), as before E8 (drawing only) |
| `MERCS_SOL1_FOG_TUNING=map` (or a gain) | sol1's red fog at every map's Enhanced range (1.25 km) rather than its own 750 m (drawing only) |
| `MERCS_SANDSTORM=off` | mcc3 and mcc6 at every map's Enhanced fog range (1.25 km) and sky, as build 35 drew them, rather than the sandstorm's 250 m with the sky veiled (drawing only) |
| `MERCS_ACTOR_GRAVITY=standard` | every AI actor on the compiled gravity 1.0 and climb divisor 100,000, this project's before `RULE` 43, whatever its map authors |
| `MERCS_SPA2_REPAIRS=before` | spa2 as before `RULE` 43: its Merc Mechs off the radar and the target keys for the mission, its carrier on its tail (G8's `atan2`) at its authored 305 and 2,198 units a tick |
| `MERCS_CAGES=black` | spa2's cages drawn black and the Mechs in them drawn, G8's look (drawing only) |
| `MERCS_SPAWN_DROP=fall` | every spawn left at its marker's height to fall from the first tick, both builds' drop and this project's before `RULE` 46 (gra1's Dread Legion and town tanks from 280 m, the `mis` scenes' player from 100 m) |
| `MERCS_MANOEUVRE_GATE=every` | the manoeuvre selection's jump gate asked of every class, this project's before `RULE` 49: an aircraft attacking a static object takes manoeuvre 0 and circles it in the unstick (spa2's fighters ramming each other to death at the station) |
| `MERCS_HELD_CRAFT=drawn` | buz1's, big1's and mcc4's and mcc7's DropShips drawn from the start, where their path tasks hold them (801 m over buz1's mesa, 500 m and 63 m up), as both builds draw them (drawing only) |
| `MERCS_OBJECTIVE_REPAIRS=authored` | the mission tables as authored, both builds' and this project's before `RULE` 52: mcc1scn1's hidden "Rendezvous with Rebel Mech at Nav Beta" holds the end, so a pilot who skips the optional meeting at Nav Alpha finishes both primaries and the mission runs on |
| `MERCS_OBJECTIVE_REPAIRS=corrected` | in either preset, the tables as both builds read them with mcc1's repair alone, the rule before `RULE` 144: gra5scn1's hidden protect of the building, which nothing marks successful, holds the end, so the flight runs on after the building is identified and the three Mechs destroyed |
| `MERCS_CRAFT_SPACING=off` | under Enhanced, nothing keeps craft of one flight apart but their collision spheres, the rule before `RULE` 145: spa2scn1's two fighters fly abreast 32 to 36 m apart and cross at their target 30 m apart |
| `MERCS_MASC=off` | in either preset, a pilot's MASC does nothing and its key is dead, the rule before `RULE` 147 |
| `MERCS_MASC=original` | under Enhanced, a pilot's MASC is the original's, as Classic's column has it from `RULE` 148 |
| `MERCS_MASC=online` | under Classic, a pilot's MASC is MechWarrior Online's, Enhanced's column |
| `MERCS_TRAP_MARKERS=windows` | in both presets, lut1scn1's two Boom groups stand at their own markers, 1,300 m east of the dummy Atlases, as both Windows releases place them, the rule before `RULE` 146: the trap's blast hurts nobody |
| `MERCS_TRAP_MARKERS=full` | in both presets, lut1scn1's two Boom groups stand on the dummy Atlases with the nuke effect's whole splash, as the DOS release has them: its spreading fire, about 500 m in ten seconds, destroys the Loki, the LineBacker and the four Elementals too, and the player at his start (18.3 s) or backing away at full throttle (19.8 s) |
| `MERCS_CLAN_JENNER=isjenner` | in both presets, dom1scn1's Clan Jenner stands on the Inner Sphere Jenner's chassis, as every release has it, the rule before `RULE` 155 |
| `MERCS_ARENA_STARTS=titanium` | in both presets, sol1scn1's three champions start together in the middle of the arena, as the 16-bit Titanium archive places them, the rule before `RULE` 154 |
| `MERCS_AMMUNITION_CREDIT=victim` | an ammunition explosion's blast, and a death it causes, credited to the exploding Mech itself (nobody's tally), this project's before G12, not to whoever's blow set the bin off, both builds' (a lever only; no career stores it) |
| `MERCS_WORLD_COLLISION=before` | the world's collision as before `RULE` 55: a destroyed static's colliders still swept and its surfaces still stood on (mcc1's destroyed wall sections still block), and a polygon of either facing stood on (an actor set on spa3's overhanging cave walls and walked out through them) |
| `MERCS_UNBOUND_TARGETS=pending` | a mission record that bound no target kept pending for good, this project's before `RULE` 61, not answered on its first evaluation as both builds answer it: spa3scn1 and bet3scn1 never end with their hostiles dead (spa3's nuke fails it at four minutes), mcc1's raiders stand 35 s, and mcc7's POW camp protects bind nothing; `MERCS_UNBOUND_TARGETS=recovered` answers it as both builds, a protect that guards nothing failing at once (mcc7's two at the first second) |
| `MERCS_HIDDEN_FAILURES=authored` | mcc7scn1's hidden "Do not destroy POW Barracks" kept hidden when a barracks is destroyed, as both builds keep it (unseen in the objectives display, the HUD's list and the debrief), not shown, failed, on the pass it fails (a lever only; no career stores it) |
| `MERCS_BINDING_CORRECTIONS=authored` | the mission tables bound as both builds bind them: dom1scn1's hidden "inspect the Leader" binds nothing, is done at the first second and its line is spoken as the mission opens, and Titanium's mcc4scn1 "Do not destroy POW Barracks" watches all 32 buildings of the camp, any of which destroyed fails the mission (a lever only; no career stores it) |
| `MERCS_MISSION_VERDICT=off` | nothing on screen at a direct launch's end, as before G15: no verdict box under the Enhanced HUD, Classic's bar reading *Exiting Mission Area...* alone (drawing only; the log's verdict lines are written whatever it says) |
| `MERCS_HELD_WAKE=authored` | lut4scn1's ravine group (a Timber Wolf and two Hellbringers), its two other dormant groups, and lut2scn1's and lut5scn1's timed holds held as both builds hold them and as before `RULE` 67: asleep, however close the player comes, until their record (the ravine group's 100 seconds; the next two groups the player's destroying the group before; lut2's and lut5's 90, 160 and 210 seconds) or he shoots them, not waking when he comes inside their 400 m or 500 m |
| `MERCS_CRAFT_DEFENCE=authored` | wol1scn1's Clan Mechs sent at the rescue helicopter only by the table's own order, as both builds and as before `RULE` 67 (Nav Alpha's pair, once the player is within 500 m of them), not each defender that is not engaging sighting it inside its 400 m or 500 m while no hostile is inside that range, nor one on it turning on the player or a lancemate who comes inside it |
| `MERCS_DEPENDENCY_REPAIRS=authored` | the mission tables' dependencies as authored, both builds' and this project's before `RULE` 68 (a placeholder): gra3scn1's deserter who reaches Nav Alpha with the Draconis Mechs alive ends nothing (the hidden "Clear the ship of Enemies" holds the end), where both presets end it there as the bribe's failure |
| `MERCS_SPA3_PACE=original` | spa3scn1's actors at both builds' pace and this project's before `RULE` 69, every one's movement over the station's 0.3 g: the Catapult 40 m/s, the Commando 60, a second of jets at a run 583 m in plan; not over 1.0 g as on a ground map (12 m/s, 18, 175 m); a share from 2 to 99 tries that share of both builds' speed (`ground` or `on` the column's) |
| `MERCS_AI_STEERING=recovered` | the original's avoidance pass under Enhanced, as before `RULE` 50: a quarter throttle on every refresh the way ahead is blocked, the probes from the actor's centre, the steering handed back at the goal as soon as the way ahead clears (Dead-Eye slows at tra3's lip; bet4's vehicles crawl along and into the city's buildings); its side is `MERCS_AI_SIDE`'s, the clear one unless that says centre |
| `MERCS_AI_SIDE=centre` | the recovered avoidance pass (Classic's, or Enhanced's under `MERCS_AI_STEERING=recovered`) turns toward a new obstacle's centre, both builds' and this project's before `RULE` 54, not to its clear side (bet4's SRM Carrier turns into the building it skirts) |
| `MERCS_SPAWN_PLACEMENT=authored` | an actor authored inside a building starts there, both builds' and this project's before `RULE` 54, and is pushed out through a wall when it first moves (bet4's Armored Scout and SRM Carrier at 6.4 and 7.3 s, bet2's Jenner at 7.2 s, bet5's Panther when it first fights; bet3's stays inside), and an actor authored inside a hill or a mountain starts there too |
| `MERCS_AI_JUMP=anywhere` | an AI jump's jet pushes it wherever it points, both builds' and this project's before `RULE` 62, so a jump attack can carry it into a building's side and drop it in an alley it cannot turn in (bet3's Rebel Panther in the owner's stage 10 flight, 13 s pressing) |
| `MERCS_AI_JUMP=exact` | an AI jump kept out of a narrow gap by R12's three-second forecast, this project's from `RULE` 62 to 66, stepping the actor's movement up to 543 ticks a jet write, where both presets now read the landing off a straight line (it lets bet3's Panther in at #30's corner) |
| `MERCS_TANK_DRIVE=held` | bet2's friendly tank keeps the fight it turned to when its order sends it toward the player's start, both builds' and this project's before `RULE` 66 (it flees at 35 s and dies at 50 s, 770 m from the player in his stage 11 flight) |
| `MERCS_TANK_DRIVE=ordered` | bet2's friendly tank on its way as its order comes but holding fire, as every actor in go-direct does in both builds (R15's first build's) |
| `MERCS_TANK_DRIVE=fighting` | bet2's friendly tank's turret fighting on its way on the rounds its fight left it, not filled as it goes (R15s's, `RULE` 66 to 74; since the LBTs' flee holds it fires nothing on its way) |
| `MERCS_TANK_DRIVE=armed:<f>` | bet2's friendly tank's bins filled as it goes to a ration of the rounds it was built with, `armed:0.25`, `0.5` or `0.75`, not all of them (R15u's option for the owner, in no column: with `MERCS_TANK_ARMOUR=rear:1.75` and half its rounds it lives when he comes and dies when ignored in both presets) |
| `MERCS_TANK_ARMOUR=authored` | bet2's friendly tank on its chassis' own armour, both builds' and this project's before `RULE` 66, its rear bare on five of eight sections, not its rear as its front four times (`doubled`, R15's first build's, `rear:<x>` to the nearest quarter, R15u's, or a factor from 2 to 127, R15r's 20, tries another) |
| `MERCS_SPAWN_PLACEMENT=beside` | R11's rule alone, this project's from `RULE` 54 to 59: a start inside a building a metre beside it, not out in the road, and a start inside a hill or a mountain left there (sig3's player 13.1 m inside `TL1WHAMO`, walking out through it) |
| `MERCS_AI_REACH=centre` | the recovered avoidance pass casts every probe from the actor's centre, both builds' and this project's before `RULE` 57, so a vehicle whose probe is no longer than its own size (bet4's Armored Scout and its chassis) never sees the wall it drives at square on and presses it |
| `MERCS_CRAFT_CLIMB=update` | a class 8 craft's height stepped up to 300 units a tick toward its controller's aim, this project's before `RULE` 63 (a placeholder), where both builds step 300 an update: a fighter climbs 27 m in 50 ms when its throttle drops as it turns, and rises 54 m in 19 ticks at its spawn, and a collision pushes it as far as the solver throws it (50 m in one tick measured) |
| `MERCS_CRAFT_PATROL=held` | a fighter waiting in the air stands still until it is sent, both builds' and this project's before `RULE` 63 (a placeholder), not circling 200 m round where it stood; `fighters` circles the fighters alone, every DropShip hovering (R13's first rule) |
| `MERCS_CRAFT_TRAIL=nose` | a class 8 craft's smoke shed 10 m ahead of its root, at the nose, this project's misread before `RULE` 70 (a placeholder), not from behind its engines as both builds shed it |
| `MERCS_CRAFT_PATROL=aerodynes` | a waiting fighter circles from where it waits, on the ground or through dow2's crashed DropShip, R13's rule from `RULE` 63 to 69, not only where its ring clears the ground and scenery by its own size after climbing to it (`circle` the same) |
| `MERCS_CRAFT_PATROL=clear` | a waiting fighter climbs straight up over its field to its clear ring before it circles, R18's rule from `RULE` 70 to 72 (a placeholder), a vertical lift-off of 1 to 3 s (dow2's 24 s), not climbing out along its ring from its field, straight up only as far as that climb needs (R18b, `RULE` 73), and big1's fighter 5 circles under the DropShip held 500 m over its field instead of climbing over it |
| `MERCS_FIGHTER_START=authored` | a fighter that starts inside scenery starts where its marker puts it, both builds' and this project's before `RULE` 76 (a placeholder; `MERCS_SPAWN_PLACEMENT=clear` the same): big1's fighter 4 on Nav Beta's point inside `S_BNUCBA`, rising through its roof for 211 ticks, not on clear ground 55 m east from which its climb out passes nothing within its size (R18d) |
| `MERCS_PLAYER_ATTACK=aimed` | the player counts as attacking only what lies under his reticle, and only on a tick his weapons fire, for the reactive acquisition that turns an asleep or busy actor on him: this project's stand-in before `RULE` 71 (a placeholder), not both builds' mark, the actor his shot last struck or the opposing actor he last touched, until another or his death (R19, a recovery in both presets); and entering `flee` leaves the order flags as they were, so a fleeing actor can be turned back, not both builds' write of 1 (R19r) |
| `MERCS_LBT_FLEE=authored` | bet2's three LBTs withdraw into `flee` once none of their weapons can fire, both builds' and this project's before `RULE` 72 (a placeholder), not staying in their fight (one drives a kilometre off at about 14 s, its weapons destroyed by the friendly tank, and waits there) |
| `MERCS_DEBRIS_GRAVITY=one` | every debris card, thrown part and wreck's piece thrown and dropped as at 1 g on every map, and a card's mover dropped with its slot: this project's rule before `RULE` 74 (a placeholder), not both builds' throw `1/m` as fast, fall at the map's gravity and hidden card carried on past its slot (R17b, a correction in both presets; 47 of the 108 scenes differ) |
| `MERCS_ENTRY_FLAGS=before` | entering state 11 leaves an actor's order flags as they were, and a member of the player's group keeps every flag bit whatever state it enters: this project's rule before `RULE` 77 (a placeholder), not both builds' two writes (R19s, a recovery in both presets), so a lancemate he orders to shut down wakes and turns on whatever attacks it instead of staying shut down until he orders it again |
| `MERCS_DEBRIS_ROOF=through` | a debris card, thrown part or wreck's piece rises through any scenery above it, both builds' and this project's rule before `RULE` 78 (a placeholder), not bounced off the first face above it that points down, mirrored about it and halved along its normal, and falling from there (R17c, the owner's departure in both presets; spa3's cave, and a few cards under structures on 11 other scenes) |
| `MERCS_CRAFT_COURSE=cached` | a flying craft re-probes its way 90 ticks after meeting something and 181 after not, both builds' and this project's before `RULE` 63 (a placeholder), not at the player's 10: sig3's and sig4's DropShip weaves to Nav Alpha |
| `MERCS_FORMATION_FRAME=before` | every formation slot turned as the archive's frame reads it by the scene's heading, this project's misread from 2026-09-12 to `RULE` 64 (a placeholder): 137 members in 51 scenes mirrored across their group's facing, 142 facing otherwise, every campaign wingman in a mirrored seat, gra3's DL Flashman 1,200 m east of the wreck's other half both builds put it in |
| `MERCS_SPLASH_HEAT=delivered` | a splash's heat into the struck Mech's heat, this project's before `RULE` 59 (a placeholder), not to the field nothing reads, both builds': every fire a flamer or an inferno sets heats the Mech it rides by 1/64 a tick for its five seconds, up to ten fires a flamer's cycle (143 heat for one trigger pull where the projectiles give 30, measured with the eight fire slots a scene binds), and the nuke's blast heats what it reaches |
| `MERCS_FLAMER_HEAT_CAP=off` | a flamer's projectile adds its 3, and a PPC's bolt its 3.5, to the Mech it strikes at any heat, both builds' and this project's before `RULE` 65 (a placeholder), not only up to 90 and none at or above it (the owner's cap, both presets; the PPCs from D10b); `MERCS_FLAMER_HEAT_CAP=<n>` (a whole number, 1 to 255) caps both at `n` instead, `on` at 90. `MERCS_TARGET_HEAT_CAP` is the same lever by a name that covers the PPCs, with the same words; it wins when both are set |
| `MERCS_AI_HOLD=handed` | the recovered avoidance pass (Classic's, or Enhanced's under `MERCS_AI_STEERING=recovered`) hands the steering back to the pursuit as soon as the way ahead clears, both builds' and this project's before `RULE` 56, so an actor whose goal is still behind the obstacle is turned straight back into it (bet4's SRM Carrier pressed into a building's corner) |
| `MERCS_BILLBOARD=frames` | sol1's billboard drawn from P11's 32 remade frames, 1,024-texel images (170.7 MiB on the device, made on the first flight), as before P12, rather than from its strokes (124,544 bytes) (drawing only) |
| `MERCS_BILLBOARD_HALO=off` (or a strength) | sol1's billboard's lettering with no halo, as before P12, or its halo at the strength given (0 to 1; 0.55 by default) (drawing only) |
| `MERCS_SPACE_BODIES_ROUND=painted` or `moons` | spa1's and spa2's remade moons and planets in the outlines S11 fitted to the original's image, taller than wide on the sky, as before P12; or the moons alone drawn round, the planets as painted (P12's first default), rather than every body round (drawing only) |
| `MERCS_DAMAGE_SHADE=classic` | the map's own arm: a hurt section washed white on 21 maps and black at once on the other 47 |
| `MERCS_EFFECT_DEPTH=classic` | effects and ground glows drawn in front of the whole world, as the original's devices draw them |
| `MERCS_CONVERGENCE=classic` | every shot aimed at the aim distance along the aim, as the original's creator aims it (the AI's always are) |
| `MERCS_CONVERGENCE_MINIMUM=<units>` | how near a volley may converge; `off` for no floor |
| `MERCS_HANGAR=archive` | the shell's backdrop assembled from the archive's own Mech bays, as `aedba8c` built it, instead of the bay this project authored |
| `MERCS_LAB_SIDES=authored` | the lab preview's raw recovered OBJL section IDs, before its anatomical display mapping |
| `MERCS_ENGINE_REFIT=classic` | the original XL engine writer overwrites destination criticals even when returning their equipment was refused; the default keeps the entire draft unchanged on refusal ([ADR 0025](decisions/0025-engine-refits-preserve-refused-inventory.md)) |
| `MERCS_BAY_SCENE=<path>` | a different scene file for the authored bay, so its proportions and lighting can be changed without a rebuild |
| `MERCS_HEAT_OVERRIDE=classic` | the module's own override arm: an unwinnable trial that destroys a dry Mech when it does win |
| `MERCS_HEAT_OVERRIDE_SHARE=<0..1>` | how much of the centre torso one override episode costs; a third by default, a half kills on the second |
| `MERCS_GROUP_FIRE=classic` | a group command walks its group one weapon at a time, whatever the toggle says (the port's walk; the module sweeps, see the correction above); under Classic's sweep (`RULE` 129) it changes nothing |
| `MERCS_GROUP_KEYS=walk` | the player's group keys, `;` and the promoted trigger fire one weapon a press, as before `RULE` 129 (Classic's column sweeps the group, from `RULE` 133 fires the chain trigger as the original with one cursor, and from `RULE` 134 makes a group key the chain trigger on its group under chain fire); `sweep` gives `RULE` 129's sweep with the number keys' cursor beside it; `cursor` (or `original`) gives 133's, a group key sweeping under either state; `toggle` (or `classic`) gives 134's; `groups` gives 135's (a fire mode a weapon group, one key's press at a time), `together` (or `both`) 137's, Enhanced's column (every held group key fires its own group), and `walk` (or `mech`) under Enhanced is the whole Mech's one toggle as flown to 134; any against the column is a Custom flight |
| `MERCS_MG_ROUNDS=one` | a machine gun fires one round for each unit of its ammunition, as before `RULE` 138 (Enhanced's column fires three, 20 ticks apart, a third of the unit's damage each, the critical chance a unit kept); `three` (or `tracers`) gives three under Classic too, a Custom flight ([ADR 0276](decisions/0276-a-machine-gun-fires-three-rounds-a-unit.md)) |
| `MERCS_BOT_REACT=off` | a net game's bot keeps its target when a human pilot hits it, as before `RULE` 136 (both columns turn it on him for 10 s after his last hit); `pilot` (or `on`) gives the column; on a server `--bot-react off`, the match then Custom ([ADR 0268](decisions/0268-a-net-game-s-bot-turns-on-the-pilot-who-hits-it.md)) |
| `MERCS_CYCLE_SOUND=off` | the weapon cycle (Tab, the pad's and the stick's next weapon) silent, as before 2026-12-08; by default it plays the original's `MECWPTG1` (`0x112`, volume 50) on every press, both presets ([ADR 0260](decisions/0260-classic-s-chain-trigger-and-one-weapon-cursor.md)) |
| `MERCS_START_WEAPON=none` | a mission started for play selects no weapon, as before 2026-12-08 (the trigger fires nothing until a number key, Tab or a group key); by default the pilot's first input selects weapon 1, as the original's cursor starts on slot 0, both presets (under Classic's one cursor the simulation's cursor starts there whatever the lever says) ([ADR 0260](decisions/0260-classic-s-chain-trigger-and-one-weapon-cursor.md)) |
| `MERCS_PATH_END=classic` | a one-shot path that ends in flight out of sight stops there, as the original does, instead of flying on |
| `MERCS_AUTOPILOT_THROTTLE=classic` | engaging the autopilot leaves the throttle alone, as the original does, instead of opening it to full |
| `MERCS_GLANCE_DEGREES=<degrees>` | how far a cockpit glance turns, 90 by default; `MERCS_GLANCE_HOLD=left` or `right` holds one, for a headless render |
| `MERCS_COCKPIT_JOLT=<degrees>,<units>` | the Enhanced HUD's kick for a full blow, 6 and 15 by default; `off` no hit jolt in either ruleset |
| `MERCS_DRESSING_ROAD_PROPS=kept` | the dressing placed as before 2026-12-08, where the triangles of a remade sheet's road are ground like the rest and props and trees may stand on it (read once, as the ground is made); by default none stands on a road, a tree refused by its centre alone ([ADR 0252](decisions/0252-a-roads-own-surface-inside-a-covered-sheet.md), Enhanced, picture only) |
| `MERCS_SHEET_COVER=roads` or `roads-bare` | a covered remade sheet's road drawn with its own surface, the snow encroaching at its edge and thin over it (`roads`), or as bare asphalt to the triangles' edge, as flown on checklist 6 (`roads-bare`); unset, `on`, `off`, `anew` and a number are as they were ([ADR 0252](decisions/0252-a-roads-own-surface-inside-a-covered-sheet.md), Enhanced, off by default, unflown) |
| `MERCS_ROAD_SNOW_TUNE=edge=<x>,surface=<x>` | under `roads`, how far the snow encroaches on the road (`edge`) and how much of the road it thinly covers (`surface`), each 0 to 4 and 1 by default ([ADR 0252](decisions/0252-a-roads-own-surface-inside-a-covered-sheet.md)) |
| `MERCS_IMPACT_FLASH=ground` or `all` | a short point-light flash where a laser or a machine gun strikes, ranked under every other light: `ground` for a hit on the ground, a wall, a building or a vehicle, `all` for a hit on a Mech's armour too, which then lights the Mech hit; `off` is the default, and Classic is offered none ([ADR 0255](decisions/0255-a-flash-of-light-at-a-lasers-and-a-machine-guns-hit.md), Enhanced, picture only, unflown) |
| `MERCS_IMPACT_FLASH_LOOK=soft` or `bright` | the flash's strength and reach: `soft` peaks at 1.5 over 8 m, about a tracer's light, `bright` at 3.0 over 15 m ([ADR 0255](decisions/0255-a-flash-of-light-at-a-lasers-and-a-machine-guns-hit.md)) |
| `mercs-server --packages <folder>[;<folder>...]` (else `MERCS_SERVER_PACKAGES`) | a net game collides with the remade sheets the server's folders name, and the handshake names them to every client; a server started without it plays on the archive's sheets alone, as before ([ADR 0251](decisions/0251-a-net-game-collides-with-the-remade-sheets-its-server-names.md)) |

**And two keys, which are defaults rather than levers.** The settings will carry
a keybind utility with a **classic** configuration and a **modern** one; until
it does, these are what this client binds and what the original binds beside
them.

| Action | Here | The original's `GAMEKEY.MAP` |
| --- | --- | --- |
| `FIRE_WEAPON_GROUP` | `;` | `;` |
| `FIRE_ALL_WEAPONS` | `G` | `SHIFT+p` |
| `TOGGLE_AMS` (`RULE` 112) | `SHIFT+G` (beside the alpha strike; chosen on reach, not MW5 parity) | `CTRL+a` (`CTRL` is the trigger here and `A` a leg) |
| `STARMATE_MENU`, the Command Computer, **Enhanced** ([ADR 0231](decisions/0231-the-lances-radial-command-overlay.md); chosen by the owner, not on MW5 parity) | `B` **held**: the radial overlay, the mouse pointing, let go to send; a **tap** of `B` (under 0.2 s) leaves it open for a click, A or `Esc`; the pad's existing View + R3 opens it in tap mode | `b` on a **press**: the list, picked by number (kept exactly in **Classic**, with the `CTRL+F` keys and the `ALT` shortcuts) |
| `TOGGLE_MASC` (`RULE` 147) | `J` (free here; chosen on being free, not on MW5 parity) | `v` (which switches the view here; the original's `j` fires the jump jets, `Space` here) |
| `FEET_TO_TORSO`, **Align legs to torso** (tester feedback item 21): the legs turn under the torso, which keeps its facing; the inverse of recentring the torso on `Home` | `F` (the owner's choice, 2026-12-16; not on MW5 parity). `M`, the original's, is this client's shot marks | `m` |
| `TARGET_FRIENDLY`, nearest friendly | **no default key** (the owner, 2026-12-16: `Q` targets a friendly under the reticle, and `F` went to the alignment). Still in both editors to bind, and a profile that had bound it keeps its key | `f` |
| `NEXT_WEAPON_GROUP` | `'` | `'` |
| `ADD_WEAPON_TO_GROUP_1`…`_5` | `SHIFT+1`…`SHIFT+5` | `SHIFT+1`…`SHIFT+5` |
| `TOGGLE_GROUP_FIRE` | `\` | `\` |
| `FIRE_CYCLE_WEAPON_GROUP` | `SHIFT+;` | `p` |
| fire group 1…5 (this client's own) | the five mouse buttons, and `[`, `]` for one and two | — |
| the trigger | Left `CTRL` (either `CTRL` before tester feedback item 29, 2026-12-17; under rules without shared groups Right `CTRL`, the grid's toggle, still fires) | — |
| the weapon grid's cursor up / down / left / right (this client's own, `RULE` 142, item 29) | the arrow keys (free before; the jets' directions held them before 2026-11-01). The original's own use of the arrows in `INPUTW.MAP` and `GAMEKEY.MAP` was not read for this | — |
| put the grid cursor's weapon in its group, or take it out (this client's own, `RULE` 142, item 29) | Right `CTRL` (the trigger's second key before; a profile that bound it keeps it and this comes unbound) | — |
| strafe left / right in a hovercraft seat (this client's own, `RULE` 143, Enhanced, item 30; the Pegasus on `sig2scn1`) | `A` / `D`, the keys that turn every other seat ("Turn left", "Turn right"); the pad's left stick across. No default moved | — (the original has no sideways drive; `A` / `D` turn there, as `legs_pan` in `INPUTW.MAP`) |
| turn the hull in a hovercraft seat (this client's own, `RULE` 143, item 30) | the look controls: the mouse's horizontal, keypad `4` / `6` ("Pan left", "Pan right"), the pad's right stick across, the touch look area. Keypad `4` / `6` are the keys' way to turn there | — (the Pegasus's pan limit is 0: the original's pan does nothing in it) |
| `throttle_plus` / `throttle_minus` | `=` / `-`, keypad `+` / `-`; with the player's *Decrease throttle also reverses* on (off by default, both presets; `throttle_through_zero.rs`) each stops the lever at zero and a second press takes it through, `-` into reverse and `=` out of it | the same, from `INPUTW.MAP`; the lever stops at zero and reverse is `REVERSE_DIRECTION`'s alone |
| `THROTTLE_STOP` … `THROTTLE_FULL` | — (the number row selects weapons) | `1` … `0` |
| full throttle while held (this client's own) | `W`; `S` held is full-speed reverse and wins over `W`, and released the Mech stops (the owner's word of 2026-12-01; before it `S` stopped). Not while `SPACE` is held: then the throttle keeps what they set when it went down | — |
| `jumpjet_enabled`, held: the jets on, straight up | `SPACE` | `J`, from `INPUTW.MAP` (each direction key below also enables the jets) |
| `jumpjet_fire_forward` / `_backward` / `_left` / `_right`, held | `SPACE` with `W` / `S` / `A` / `D`, which while `SPACE` is held steer the jets and neither turn the legs nor move the throttle (the owner's chord, 2026-11-01, both presets; the arrows with `SPACE` before it, free since) | grey `Home` / `End` / `Insert` / `PageUp`, each also `jumpjet_enabled`, from `INPUTW.MAP`; it also puts `legs_pan` with `jumpjet_enabled` on grey `Delete` / `PageDown`, a turn in the air, which no key here does |
| the cockpit's mode, Active and Quiet (this client's own, Enhanced HUD) | `End` | — |
| `SHUTDOWN_MECH` / `STARTUP_MECH` | `P`, one key: down, or up once shut down (the original's two keys write the same toggle). `P` was this client's pause, gone 2026-10-01: the Esc menu pauses; the gamepad's Pause action is Power now, an old binding of it reading as the mission menu | `s` / `CTRL+s` |
| `NEXT_RADAR_MODE` | `F2`; **nothing under the Enhanced HUD**, whose radar is always on (`F2` goes to the lance when the keys are reworked) | `F2` |
| `RADAR_ZOOM_OUT` | `SHIFT+x`; **under the Enhanced HUD one step back round the in key's cycle**, a labelled fix (the original's out arm halves to zero; project notes, item 2) | `SHIFT+x` |
| the renderer switch (this client's own) | none in a flight since 2026-11-12 (the owner's word); the title's Graphics page, from the next start. Was the mission menu's options, and `F10` (the original's `ORDINANCE_VIEW`) before them | — |
| the scripted nuke (this client's own test) | none (was `F11`, the original's `TOGGLE_HUD`); `MERCS_NUKE_AT` | — |
| `TOGGLE_WEAPON_DISPLAY` | `F9`; **under the Enhanced HUD `F9` steps the dash's left display's page** instead | `F9` |
| `ORDINANCE_VIEW`: the camera on the player's newest missile ([external-camera.md](behavior/external-camera.md), *Mode 3*), the missile itself not drawn; **under the Enhanced HUD in the image enhancement view** (the owner, 2026-10-01) | `F10` in Classic; **`Shift+F10` under the Enhanced HUD** (the owner, 2026-10-01), where `F10` steps the dash's centre display's page | `F10` |
| `TOGGLE_HUD` | **under the Enhanced HUD `F11` steps the dash's right display's page** (not built otherwise) | `F11` |
| the HUD hidden and shown again (this client's own, the owner's key, 2026-10-01; the cockpit's screens still draw) | grey `PageUp` | `TOGGLE_HUD` is `F11`; grey `PageUp` is `jumpjet_fire_right` (and `jumpjet_enabled`) in `INPUTW.MAP`, not built here |
| `glance_left` / `glance_right`, held, in the cockpit view only ([ADR 0044](decisions/0044-the-pilot-sits-inside-the-remade-mech.md)), the original's 70 degrees and 0.2 s time constant since 2026-10-01 (90 and a 0.3 s smoothstep before) | keypad 7 / 9, not with keypad 0 held (was `,` / `.` until 2026-10-01) | keypad 7 / 9, from `INPUTW.MAP` ([external-camera.md](behavior/external-camera.md), *Mode 0: the glance*) |
| free look, held: the mouse turns the head, springing back ahead on release (this client's own, 2026-10-01) | `C` | — (`c` is the original's `COCKPIT_VIEW`, which this client's `V` does) |
| `COCKPIT_VIEW`: the cockpit and the outside camera, toggled (the original's mode 1 since 2026-10-01, [external-camera.md](behavior/external-camera.md)); refused once the Mech is destroyed, as the original | `V` | `c` |
| `FREEEYE_VIEW`: the free camera, **a player's here** (the original's is a developer's, behind a debug launch switch or the cheat "be"; the owner, 2026-10-01), at the original's rates ([external-camera.md](behavior/external-camera.md), *Mode 2: the free camera*); `V` returns to the cockpit | `Shift+V`; while it runs the keypad drives it: 4 / 6 turn, 8 / 2 forward and back, 7 / 1 up and down, 9 / 3 tilt, 0 held with 4 / 6 slide | unbound (debug builds only); its inputs on `CTRL` with the grey arrows, keypad 7 / 9 and `z` / `SHIFT+z` in `INPUTW.MAP`, slide and tilt unbound |
| `EJECT`: the pilot out, the Mech destroyed, the ejection view ([external-camera.md](behavior/external-camera.md), *Mode 4: the ejection*); under the Enhanced HUD the view starts after the cockpit's 1.8 s hold (the owner, 2026-10-01) | `Alt+E` (the owner, 2026-10-01: `CTRL` fires here) | `CTRL+ALT+e` |
| the outside camera's orbit, `eyepoint_pan_minus` / `_plus` | keypad 7 / 9 alone, as the original; and keypad 4 / 6 with keypad 0 held. **Both turn the other way from the code's literal reading** (`_minus` lowering the orbit angle), the owner's flights of 2026-10-01: this client's handedness | keypad 7 / 9 and `CTRL` with grey left / right, from `INPUTW.MAP`, the file the game reads; the keypad-0 chords are from `KEYBOARD.MAP`, which it never loads ([external-camera.md](behavior/external-camera.md), *Which key file the game reads*). `CTRL` is this client's trigger |
| its distance, `track_distance_minus` / `_plus` | keypad 8 / 2 with keypad 0 held, from `KEYBOARD.MAP` (the owner kept them, 2026-10-01) | `z` / `SHIFT+z` (this client's zoom), from `INPUTW.MAP` |
| its height, `track_height_minus` / `_plus` | keypad 1 / 7 with keypad 0 held, from `KEYBOARD.MAP` (the owner kept them, 2026-10-01) | `CTRL` with grey down / up, from `INPUTW.MAP` |
| its tilt, `eyepoint_tilt_minus` / `_plus` | — (its rate is not recovered) | none in `INPUTW.MAP`; keypad 3 / 9 with keypad 0 held in the unloaded `KEYBOARD.MAP` |
| the torso nudge (this client's own) | keypad 4 / 6 / 8 / 2, **not while keypad 0 is held** | — |
| the head recentred in a headset (this client's own, VR only, [ADR 0046](decisions/0046-vr-through-openxr.md) section 10; without a headset nothing) | keypad 5 | keypad 5 is the original's four resets in `INPUTW.MAP`, `torso_tilt_reset`, `pilot_tilt_reset`, `torso_pan_reset` and `pilot_pan_reset`: the pilot's look and the torso set straight; not built here, where `Home` recentres the torso. `GAMEKEY.MAP` binds nothing to it |

**The throttle keys' rate is this client's own**, two seconds from stop to
full while held, and the owner, flying it on 2026-09-18, judged it about
right. The original's integration of `throttle_plus` was not found;
reference run 0005 recorded only where it settled.

**Only `FIRE_CYCLE_WEAPON_GROUP` moved**, and only because `p` is this client's
pause. `TOGGLE_GROUP_FIRE` was on `SHIFT+\` for a day and is back on `\`, the
original's own key, since the mouse took the fire groups off the keyboard.

**The five mouse buttons fire the five groups**, at the owner's direction of
2026-09-11 and as a candidate preset: left, right and middle are groups one to
three, and the two thumb buttons — the ones a browser binds to forward and back
— are four and five. **The left button is no longer the trigger**, which it was;
a button cannot be both without firing twice, so `CTRL` keeps it.

**Five groups rather than three is a widening, not an invention.** The module
bounds the same field three different ways: its group *select* clamps to `0..=2`
(`0x1006CFF2`), its assignment writes `0..=4`, and its advance walks `0..=13`.
Five is the assignment's bound, and it is the one that matters here because
`ADD_WEAPON_TO_GROUP_1`…`_5` is what puts a weapon in a group at all. A pilot
who assigns to groups four and five could not fire them under the select's
clamp.

**Two renderer levers became defaults on 2026-09-09**, on the owner's flight, so
their environment variables now read the other way: the hardware device filters
its textures unless `MERCS_TEXTURE_FILTER=nearest`, and the palette's fades from
black and from white are shown as arithmetic unless `MERCS_FADES=lookup`. The
opening fade-in, which this project never showed, is on by default because of
the second.

---

## M6 campaign presentation and recovery (2026-09-14)

M7 update (2026-09-14): native briefing/ending media uses the original SMK files
through a replaceable libsmacker helper. The authored ORDR text and same-stem
video reference come from the contract's presentation field; absent video leaves
text available. Modern PAUSE/RESUME/REPLAY/SKIP controls use no new global keys.
Media state is presentation-only and is not saved or consumed by simulation.
The bounded PCM device resamples to the host output rate; no claim of Miles
device bit equivalence is made. Decoded source PCM/RGB matches the reference.
The helper's omitted-tree/error-propagation fixes and process limits are decoder
robustness decisions, not compatibility levers. See ADR 0026 and the M7 review.

Company crest import is owner-authorised identity outside the compatibility
kernel; optional CRST pixels replace authored decal materials for company Mechs.
REMOVE restores original markings. See ADR 0027. No simulation or economy lever.

Salvage retains recovered capacity/duplicate/yield quirks in both rulesets. Its
random input is a separate CRT-style stream seeded from mission ticks and persisted
once, replacing the wall-clock seed without touching simulation RNG. Out-of-range
roll reads and the unreachable CASE converter branch use bounded defined results
instead of unsafe memory. These mechanisms are documented in ADR 0028; unsafe
memory is not exposed as a ruleset option. Settlement is never rerun on accept.

Keybind register: M6 adds no global keyboard bindings or mission-control changes.
Personnel/salvage/crest use pointer controls and existing focused-widget keyboard
input. Image-file drops feed the crest path entry and IMPORT remains explicit.
Music remained out of that leg under PLAN_CAMPAIGN section 9; M6 introduced no
music player. **Superseded 2026-09-20**: the shell now plays the owner's own
tracks per room, under ADR 0030 and the entry above. It is still not the
original's CD audio, and it adds no keybinding.

---

## Window-filling FMV, 2026-09-21

| Change | Reason | Lever | Record |
| --- | --- | --- | --- |
| Playing/paused movies stretch across the viewport with overlay controls; briefings excepted since 2026-09-23, which play in the briefing screen's panel as the original's did | Owner's explicit presentation choice | `MERCS_FMV_ASPECT=original` preserves decoded frame aspect instead | [ADR 0033](decisions/0033-window-filling-fmv.md) |

No decoded media or simulation state changes.

## Random contract generation, 2026-09-22

- Bound the C RNG helper's exceptional upper endpoint to the requested maximum;
  the original can return maximum + 1 and address beyond a compiled table.
- Bound selection/retry loops and report missing/corrupt dependencies before an
  offer can launch. No filesystem BWD scratch files or original DLL execution.
- Save generated mission resources and briefing values, with independent offer
  seeds allocated from a host-seeded stream. This does not promise the original
  clock/global-RNG offer sequence or legacy-save seed compatibility. Given an
  input seed, the recovered selection and packing rules use the CRT stream.
- Present a concise generated briefing using runtime catalog names, rather than
  reproduce the original DLL's prose formatting. Authored objectives and contract
  economics remain in force. Faction logos are not exported to scratch CEL files;
  the shell uses its existing faction presentation.

- The volumes: the original's *Audio Ctrl* menu has two, sound effects and
  music. Ours has a master, effects, speech, music and interface, and a switch
  for the shell's music. Each sound is given its kind where it is started
  (`mercs_audio::Kind`), and a level multiplies the voice's own gain, so with
  every level at full the mix is the same samples as without them. A film's
  sound is one mixed track and follows the master alone; a contract's briefing
  and the founding letter are speech.
- Instant Action's seed (ADR 0274, for the owner's word): the original seeds
  the stream with the clock and shows no seed. Ours shows one and mixes the
  typed seed (`instant_action::mix_seed`, MurmurHash3's `fmix32` over the seed
  plus `0x9E3779B9`) before the generator runs, so a typed seed is the same
  mission on every machine and small seeds spread over the years. A career's
  seeds are not mixed.

These apply to both presets, with no gameplay lever. See
[random contracts](behavior/campaign-random-contracts.md).

## Related

- [ADR 0007](decisions/0007-classic-numerical-behaviour.md) draws the line each
  departure crosses on purpose.
- [Damage resolution](behavior/damage-resolution.md) is the recovered
  specification the damage entries here depart from or repair toward.
- the earlier project notes carries what each change measured
  and what is left to fly.

### Wave 3 A3: actor textures and asset renderer selection

Owner D10 withdraws the automatic archive-actor albedo replacement under
`MERCS_TEXTURES=remade`. Archive actors retain original images even when
world surfaces share their keys; only explicit `MERCS_TEXTURES_ACTORS=remade`
restores the diagnostic replacement. Fully remade Mechs retain their maps.
See ADR 0047's A3 decision. No recovered Classic function changes.

### Authored scene light in both presets (L1)

Owner D7 adopts 16-bit SKYGND RGB lights under Classic as well as Enhanced;
the 8-bit parser has no such keys. Missing records reset to the compiled table
rather than prior mission globals. Models retain the world-normal/flat-face approximation rather than the traced
original baked vertex-normal chain;
ground keeps its distinct absolute-Y consumer. MERCS_SCENE_LIGHTS=legacy
restores the earlier stand-in. Recovery,
[ADR 0047 decision 14](decisions/0047-remade-textures.md).


### Wave 3 W3u: remade world UV charts

Remade world packages may use bounded metric cliff UV charts and repaired
structure reveals, selected through the existing world-assets/package-path
levers. This is a presentation-only extension of ADR0049. It preserves
triangle position bits, winding, boundaries and collision digests; owner D5
explicitly rules out smoothing the steep walls. Original/Classic assets are
unchanged. The candidate texel scale and final appearance await owner review.


### Missing sky channels in both presets (S1)

Owner D12 corrects the existing 16-bit-style backdrop in both presets: an
unbound textured shell is omitted, exposing the other layers and mission
fill. The old invented class-colour fallback is withdrawn for the backdrop.
Classic still uses the 16-bit-style textured sky; this is not a claim of
8-bit horizon parity. Recovery,
[ADR 0047 decision 15](decisions/0047-remade-textures.md).


### Wave 3 V5: VR panels and depth-correct aim

With VR active, the Enhanced HUD sits on a 2.0 m virtual canopy panel and the
mission menu on a 1.5 m window (80 and 60 degrees wide respectively). A separate reticle uses
the existing simulation aim ray's actual hit depth per eye; a miss displays
at 1500 m without changing any simulation rule. Active instruments remain on
the physical dash. `MERCS_VR_HUD=off` hides the VR HUD, not the usable menu.
Desktop drawing and recovered Classic routines are unchanged. These authored
presentation choices remain Proposed under ADR 0046 section 12 pending the
owner's headset flight.

### W5b: visual detail for remade carved sheets

Optional sidecar levels reduce only the drawing of the existing remade
sheets, with continuous endpoint geomorphs selected once for both eyes.
The original model, collision and recordings remain unchanged; borders and
UV/material seams are pinned. `MERCS_WORLD_SHEET_LOD=off` restores full
resolution. The policy is part of opt-in remade world assets, not an edit to
any recovered original function. See [sheet LoDs](world-assets/lods.md)
and ADR 0049; owner appearance/headset review remains required.

### G4b: explicit exposed substrate on Enhanced terrain

Owner D13's remade terrain materials pair the original surface identity with
an explicitly selected exposed stone recipe, including grass cities and
Luthien's valley. These are reviewable art choices, not recovered planet
geology. `MERCS_SLOPE_MATERIALS=off` restores the earlier texture path;
`MERCS_RELIEF_STEEP` and `MERCS_SLOPE_REPEAT` tune the review candidates.
The shared steep sampler uses world-space triplanar coordinates. No triangle,
UV asset, simulation height or collision is changed by this material blend.
See ADR 0048's G4b appendix and `docs/world-assets/slope-materials.md`.

## VR comfort and seated camera feeds (V7)

Under VR, the measured cockpit clamp gains a smooth black fade as the head's
own eyes go past the cockpit's faces, never within ordinary seated movement
(`MERCS_VR_FADE=on|off`, default on; full black at 10 cm; ADR 0333).
Unpausing and putting the headset back on recentre the head
(`MERCS_VR_RECENTRE_ON_RESUME=on|off`, default on). Optional turning vignette
(`MERCS_VR_VIGNETTE=on|off`, default off) follows cockpit heading speed,
excluding physical head turns. Outside/free/ordnance views temporarily use
the remade centre display while the head stays seated; selected instruments
return on exit. No original VR behaviour is claimed. This implements the
owner's stage-A D1-D3 and seated-camera decisions; ADR 0046 section 13 records
the parameters and virtual-panel fallback for archive cockpits. Desktop and simulation
rules are unchanged.

### T3f: Enhanced fog visibility and selective glass response

The Enhanced linear-filter presentation path uses a reviewable 1.5 range
multiplier and preserves fully zero authored density as clear. This is an
owner-directed policy, not a claim that the original accelerated table-fog
path followed the engine's zero-distance byte. Nearest/Classic remains as
before. MERCS_FOG_TUNING=legacy or explicit MERCS_FOG_DISTANCE supplies controls.

Remade facade glass may reflect a broad lighting environment and emit through
a deterministic subset of panes in authored low-energy night scenes. Source
RGB energy selects night; fog colour does not. Repeated occupancy selects five
tiles per aligned 4x4 authored-UV block; this is an Enhanced art policy.
MERCS_WINDOWS=off restores the
response control; original textures, signage alpha, actor textures and the
three-map budget remain unchanged. See ADR0047 decision16 and the T3f recovery.
### D3b prop placement and LoD tuning (D14, 2026-10-04; Proposed)

Presentation-only dressing now stands on authored raised kind-5 terrain and
full remade sheet models, with structure/road/route/marker/spawn exclusions,
30-degree slope rejection and sampled footprint continuity. No collider,
support list, classic function or simulation state changes. Grassland's x4
candidate grass clusters are a review candidate; all other biomes default
to their existing x1 density. Per-biome `MERCS_DRESSING_GRASS_<BIOME>` selects
0 to 8; x1 preserves the original candidate sequence. The original library
models remain unchanged. Centre-eye complementary spatial coverage replaces
hard mesh/impostor switches (`MERCS_DRESSING_TRANSITIONS=off` restores them),
with a shared strict triangle budget. This is an owner-requested Enhanced
art choice, not original-game parity. See ADR 0050's D3b appendix and the
worker's evidence report.

### Unbound textured world faces draw nothing, in both presets (N02)

A correction towards the original. A world face of class 5, 6 or 7 whose
image identifier was never bound is left out of the drawing, as both builds'
textured submitters leave it (`0x10001081` and `0x10001090`); this project
drew it flat in its class colour, which put two tan sheets, 58 and 39 m
across, over sig2scn1's cooling towers. Only the never-bound reason is
taken; the backdrop keeps S1's rule. Collision and support are unchanged.
`MERCS_WORLD_UNBOUND=flat` restores the flat drawing. See
[sig2's towers and vehicles](world-assets/sig2-towers-and-vehicles.md) and
ADR 0049's N02 section.

**Corrected in wave 5 (E5):** N02 counted 19 such faces in 14 scenes and
said both builds draw nothing there. That holds for Titanium's 16-bit build
over its own archive. The 8-bit build reads an archive of its own, whose map
libraries bind all 19: the smoke and fire cards to looping animations, the
road line, the road and the billboard to palette images. What is drawn of
them now is the next entry's.

### Classic's smoke and fire cards, and the road line and billboard in both presets (E5)

The 8-bit build's map libraries bind two blocks of image identifiers that
Titanium's 16-bit archive leaves out: the effect cards `0x196..0x1B8`
(looping fire and smoke) and the scenery `0x1E5..0x1EE`, `0x1F2` (the road
line `TL1LINEB`, the road `TL1ROADI`, the billboard `S_1BILLB`'s 32-frame
animation). So the 8-bit original draws a smoke column over each
`sig2scn1` cooling tower and fire on the fire cards, and the 16-bit build
draws nothing. Where a mission's closure leaves one unbound, it is now
bound as the 8-bit library in that closure binds it (a table generated from
the 8-bit archive, `mercs_app::restored_images::table`), with its frames
from the 16-bit archive the client loads, animated by the registry's frame
clock at its authored period:

- **the cards in Classic only** (the owner, 2026-10-12: "For classic mode
  the smoke plumes and fire cards should be displayed as we've now
  recovered them"), `Presentation::effect_cards`,
  `MERCS_WORLD_EFFECT_CARDS=recovered|off`. Enhanced leaves them out and,
  since item 9 (2026-10-25), stands lit particle plumes of smoke and fire in
  their place ("particle plume* is actually the correct way to go ... for
  enhanced"; [ADR 0100](decisions/0100-enhanced-plumes-of-smoke-and-fire.md)).
  7 faces in 5 scenes;
- **the scenery in both presets** ("Yes, we should restore the road line
  and the billboard"), its palette images decoded through the scene's
  palette with index 255 clear. 12 faces in 9 scenes.
  `MERCS_WORLD_UNBOUND=omit` is Titanium's omission, the control.

Two choices the 16-bit frames force: the smoke cards, texelled over the
8-bit 83×103 frame, are mapped onto the whole 64×64 frame, as Titanium's
artists re-authored the fire cards; and a palette image takes the mode word
a hi-colour image of its content would carry. See
[effect-cards.md](world-assets/effect-cards.md) and ADR
[0054](decisions/0054-effect-cards-and-scenery-images.md) (number a
placeholder). **Since 2026-10-14 the cards turn to face the viewer, and
under Classic the fire and the billboard glow** (the second entry of this
document).

### A vehicle hull stands on its own wheels, drawn and simulated, in both presets (N02, A5)

A correction of a data bug Titanium shipped, in Classic and Enhanced alike
(wave 5, A5; `RULE` version 16). The
archive authors `V_BFLEEF`, the hull of the vehicles beside `sig2scn1`'s
spawn and of `sig4scn1`'s, `mcc4scn1`'s and `mcc7scn1`'s (eleven
placements), 7.23 m along its length, 0.44 m low and 1.08 m to one side of
the frame its roof parts, light mount, stub and wreck are authored in: its
three wheel pairs sit exactly 723 units from its wreck's wheel linkages.
Both Titanium builds draw it there (N02 read both), so Titanium's turrets
float beside the hull. The owner, 2026-10-12: "They may have been
misaligned in titanium, if so, that was a bug. I'm pretty sure that they
were correct in the original mercenaries so it's likely a mistake left by
the developers that wasn't fixed before the game was shipped. We don't need
to go digging to be sure, we know that we're right about this so we'll lock
it in and move on." And on its volumes (Q1): "they should follow the drawn
hull."

So the hull's vertices move by that offset before anything is built from
them: it is drawn, stood on, shot and boxed where its wreck and roof parts
are. Its frame and origin, already the wreck's, do not move. Wave 4 (N02)
moved the drawing alone and only under a non-Classic presentation.
`MERCS_WORLD_REALIGN=off` puts it back where the archive puts it, drawn and
simulated, as Titanium has it (the rule `HullAlignment::Authored`, so the
preset reads Custom); a flight recorded before version 16 replays with the
volumes authored and the drawing as wave 4 had it. A census of every
standing model against its wreck over all 108 scenes found no other
vehicle authored off its frame
([vehicle-alignment-census.md](world-assets/vehicle-alignment-census.md)).
See ADR 0049's N02 section and its A5 addendum.

### Mechs pass through the nuke markers, in both presets (C6)

A correction, in Classic and Enhanced alike (`RULE` version 20). Sixteen
spawn records place a `DUMBFUCK` actor, HUD label
*Boom*, as the invisible anchor of a scripted nuke. They are in `lut1scn1`,
`med1scn1`, `sig2scn1`, `spa3scn1` and `wol1scn1`. Its model is one flat
triangle and its collision radius is 100. The original's actor sweep
(`0x10034973`) has no skip that leaves it out, so every Mech and vehicle is
stopped by a sphere of nothing: 740 units across a Catapult's centre. The
owner was stopped this way on `sig2scn1` on 2026-10-14
([actor-collision.md](behavior/actor-collision.md#an-invisible-actor-still-blocks)).
The owner, 2026-10-14: "Yes, lets have mechs pass through the nuke markers
in both classic and enhanced as a correction."

So every mover's sweep leaves the markers out. A marker is picked out by its
flat model, which `DUMBFUCK` alone has. It is not picked out by its hidden
contact bit, which `spa2scn1`'s three hidden Merc Mechs share. Shots,
splash, the AI's line of fire, targeting and the scripted nuke's spawn at
the marker are unchanged. `MERCS_NUKE_MARKERS=solid` restores the
original's wall, as the control, and the flight reads Custom. A flight
recorded before version 20 replays with the markers solid. See ADR 0041's
addendum.

### The supply vehicle's wreck keeps all its parts, in both presets (A6)

A correction, in Classic and Enhanced alike (`RULE` version 23, a
placeholder). `V_BAPRTA`, the supply vehicle (`dom1scn1` and five more
placements), dies into `VCEAPRTA`, whose sixth part, `vc6aprta_0`, a 4 m
piece, the archive hangs 44 m from the truck while the other five hang
inside it. Both Titanium builds draw it there, and the removal throws it
from there. The owner's Q23, 2026-10-14: "correct it."

So the part is moved, before anything is built from it, by the least move
that puts it wholly inside the truck's footprint: the one corner no other
part takes, its height unchanged. Where it lands is this project's rule,
shown to the owner in renders. It is thrown, struck and splashed from
there, so a flight recorded before version 23 replays with it authored, and
`MERCS_WRECK_PARTS=authored` puts it back where the archive hangs it, as
the control (the flight reads Custom). A census of every wreck part over
the 108 mission scenes finds no other vehicle's wreck with a part hung
away from the rest
([wreck-parts-census.md](world-assets/wreck-parts-census.md)). See ADR
0049's A6 addendum.

### tra1's and tra2's road lies on the ground, in both presets (A6)

A correction, in Classic and Enhanced alike, drawing only. The road
`TL1ROADI` that `tra1scn1` and `tra2scn1` place (`TRA1ARE1#0`,
`TRA2ARE1#0`) is a flat face whose block scales it five times upward, and
whose translation cancels its height only at a scale of one: as authored it
floats 242 m over the ground, and both builds draw it there, since both
scale the vertices and add the translation unscaled as this project does.
The owner's Q12, 2026-10-14: "No I don't it should be on the ground. So
either a bad recovery resulted in it being displaced, or it may be a
mistake by the original game's developers. Either way, we should resolve
it." It is the developers': the road is built at a scale of one, which puts
it 1.15 m up, on the ground. Nothing stands on it or meets it (node kind 4),
so the simulation is unchanged and no recording needs a version.
`MERCS_WORLD_ROAD=authored` restores the archive's placement, as the
control. See ADR 0049's A6 addendum.

### The city towers' walls reach their roofs, in both presets (W9, W10; wave 5, to fly)

A correction in Classic and Enhanced alike, drawing only (W9 built it as an
Enhanced departure; the owner's Q8 of stage 4 made it both presets': "yes,
this was a mistake on the part of the developers. Classic gets the fix
too."). Every city tower on `bet1`-`bet5`,
`lut1`, `lut2`, `lut5`, `mcc4` and `mcc7` (912 of them) ends in a 6 m crown
band of four faces under its roof cap, bound to `ROOF1`-`ROOF6`: images of
mode 3 whose texels the 16-bit devices draw clear (4,092 of 4,096 at a
transparency of 240 or more). **The original draws the band as nothing**,
and so did this project in both presets: the window walls stop 6 m under
the cap, which floats over a gap. The owner's flight note of 2026-10-16:
"the outer walls need the texture to conclude correctly at the top of the
building geometry". In every preset each crown face now takes its own
tower's `WINDOWn` wall, its texels carried on from the wall's top corner
beneath it, so the window grid runs up to the cap
(`mercs_app::tower_crowns`; his Q9: "Windows all the way up is fine."). The
8-bit build's archive builds its towers otherwise: its `BET1ARE2#1` is a
single box with no crown band, and its image group holds no `ROOFn`.
`MERCS_TOWER_CROWNS=clear` restores the original's band, as the control,
and `wall` stretches the wall's last row up the band instead. See ADR
0049's W9 addendum and its W10 section.

### sig2scn1's cooling towers and transformer stand on the ground, in both presets (W10; wave 5, to fly)

A correction, in Classic and Enhanced alike (`RULE` version 31, a
placeholder). `sig2are2`, the power plant of `sig2scn1`, places its two
cooling towers (the HUD's "Nuclear Reactor", `S_BNUCTR`), its transformer
("Power Transformer", `S_BNUCBA`) and their stubs at `-858` in a block at
`y = 1000`; every model's base sits at its origin (the transformer's 3 units
under it), so they stand 1.42 m over the floor, the transformer 1.39 m, in
both archives, and both builds place a static by its block's transform and
settle nothing: the original floats them, as the owner guessed. Under
Enhanced the relief adds nothing (it is exactly zero inside every
structure's clearance). His flight note of 2026-10-18: "we should fix it and
have them properly settled on the ground", then "yes, they should be fixed
for classic too." So the block's six roots are lowered by 142 before
anything is built from them, and their wrecks and smoke cards with them: the
towers and stubs stand flush, the transformer 3 cm into the floor. Their
colliders, support, bodies and the statics' positions move with them, so a
flight recorded before version 31 replays with the plant where the archive
places it, and `MERCS_WORLD_SETTLE=authored` puts it back, as the control
(the flight reads Custom). Over all 108 mission scenes nothing else moves
under W10's table, and the two turrets beside the towers keep their spawns
and ground (`structure_footing`, `mercs-app`'s archive suite). See ADR
0049's W10 section; W11's census, below, settles the rest.

### Every structure the census finds off the ground stands on it, in both presets (W11; wave 5, to fly)

A correction, in Classic and Enhanced alike (`RULE` version 33, a
placeholder; version 31's footing takes a third value). The coordinator's
stage 6 census measured every root structure of all 108 mission scenes
against the ground under it (the floor, an archive sheet, or the top of the
structure it rests on) in both archives; both builds place a static by its
block's transform and settle nothing, so every gap is the archive's
authoring. Of the floating rows, **68 roots in sixteen resources** are
settled, each by its own least gap, with its destroyed form; its wreck and
smoke follow their parents: buz1scn1's headquarters (1.99 m over the
plateau's sheet) and power supply (1.96 m; the owner's Q4 of stage 5,
"properly settled on the ground in both classic and enhanced modes");
tra1's and tra2's power plant (1.42 m) and hangar (42 cm); rog1's nuclear
complex, sur1's chemical plant and med1's medical facility and its posts
(25 to 29 cm, the "28" family); out1's town (84 and 29 cm); gra1's church
buildings and water tanks (31 and 36 cm over their town's sheet); iva3's and
iva5's ATV (56 cm); lut3/4/6's scrap (16 cm over a sloping sheet); dow2's
downed supply ship (16 cm). His Q20: "check through the maps to find any
other floating structures and properly settle them upon the ground also."
Their colliders, support, bodies and the statics' positions move with them,
so a flight recorded before version 33 replays with sig2's plant alone
settled (before 31, none); `MERCS_WORLD_SETTLE=authored` stands every one
where the archive places it, as the control, and `sig2` gives the older
recordings' world (either reads Custom). **Not settled, the owner's to
decide** with their renders: the raised pipes (big1, sur1), the hovering
DropShips and their shadow cards (rec1, sur1), lut3's and lut6's Aerotechs
416 m up, the crash pieces (sig2-4, dow2), out1's ramps, mcc4's and mcc7's
platform, gra1's boat and the wol1, wol3 and wol5 trees (1.76 m and 11.76 m
up); and every sunk structure (dou1's city 0.82 and 7.06 m down among them).
See ADR 0049's W11 section. (W13 settles the trees and the boat, below; the
owner left the sunk ones and the other doubtful rows as authored.)

### The wol trees and gra1's boat stand on the ground, in both presets (W13; wave 5, to fly)

A correction, in Classic and Enhanced alike (`RULE` version 35, a
placeholder; version 31's footing takes a fourth value). Two of the stage 6
census's doubtful rows, which the owner chose from their renders (his Q14 of
stage 6: "yes, the wol trees and gra1's boat need to be settled."):
`wol1scn1`'s two trees (`S_BTREEA`, destructible statics with a stub each,
not the Enhanced dressing's trees) 1.76 m over the marsh's sheets,
`wol3scn1`'s two and `wol5scn1`'s three 11.76 m over sheets at the same
height (their resources place the trees 1,000 units higher), and
`gra1scn1`'s boat (`S_1BOATA`), whose own model starts 73 cm over its origin
on the dry seabed's floor (no water is drawn there). Each is lowered by its
gap with its stub; what hangs from them follows. Their colliders, support,
bodies and statics move with them, so a flight recorded before version 35
replays with W11's table alone; `MERCS_WORLD_SETTLE=census` gives that world
and `authored` the archive's (either reads Custom). The other doubtful rows
(the pipes, the hovering DropShips, the Aerotechs, the crash pieces, out1's
ramps, mcc4's platform) and every sunk structure stay as authored (his Q14
and Q15). See ADR 0049's W13 section.

### buz1scn1's mesa is 100 m tall, the play lowered with its top, in both presets (W12; wave 5, to fly)

A departure the owner owns, in Classic and Enhanced alike (`RULE` version
34, a placeholder). Both archives author `buz1scn1`'s play area as the flat
top of a mesa 1,859 m tall standing on the floor plane (`buz1are1`'s five
sheets, `TL1CRCLA` to `E`, the top at 185,904), and both builds draw it so:
from the top a pilot looks down 1.86 km onto a plain with nothing on its
horizon, which read to the owner as a play area floating in the air. His
words after the research: "I checked the original and it really is all the
way up there. My only concern is that this makes the rest of the terrain
background below effectively pointless, I also feel that the current
altitude of the mesa is completely unrealistic, so I think making it just a
hundred or so meters high", and of the presets, "lets make it both. I know
it's technically not a change that's true to the 'classic' but I think that
original choice made little sense with broader view distances considered as
they are in our engine ... It doesn't have any real gameplay implications
and is entirely an aesthetic improvement for both. I'll own that choice."
So the top stands at 10,000 (100 m) and **everything of the mission comes
down with it by 175,904**: the runway, the headquarters and the power supply
(after W11's footings, flush on the lowered top), the guard tower, the
player's start and every marker, the Aerotechs' launch paths and the
DropShip's descent, the four `AIRCRFTQ` craft and the absolute height class
2 holds them at (88 m over the top, as before; 188 m over the plain, where
it was 1,947 m). One translation for the whole play, so every distance
between its pieces is the authored one and the mission plays as authored.
The walls keep their shape: each is drawn in towards the rim above it by the
ratio of the two tops, its height with it, so the foot, the wall and the
cliff keep their slopes (66 to 88 degrees) and the foot comes in by up to
464 m; the pits keep their depth. The floor plane, the plain and its relief
stay where they were. A flight recorded before version 34 replays on the
tall mesa, and `MERCS_BUZ1_MESA=authored` is the control (the flight reads
Custom). See ADR 0049's W12 section.

### buz1scn1's top draws one surface where two of its sheets coincide, in both presets (W12; wave 5, to fly)

A correction, in Classic and Enhanced alike; drawing only, so no `RULE`.
Four places on `buz1scn1`'s top hold two sheets' upward faces in one plane
with the same image (`0x5D4A`) under different texel mappings: `TL1CRCLB`
over `TL1CRCLD` (4,109 m2), `TL1CRCLA` over `D` (1,888 m2), `A` over `B`
(529 m2) and `C` over `D` (504 m2). Both builds compare depth `LESSEQUAL`
over a 16-bit range, so the two tie exactly and the face drawn later shows,
steadily; this project's finer buffer settles the tie pixel by pixel, and
the rock shimmers between two copies of itself as the view moves (the
owner's Q4 of stage 5: "a lot of intersecting geometry with competing
textures up on the playable platform"). The earlier sheet's face is now cut
down to what the later sheet's faces leave uncovered (10 faces into 50
pieces, 7,031 m2 no longer drawn twice, no hole), the later sheet's face the
one the original's tie would show if its world list draws in placement
order (not read). The support and the colliders keep every triangle they
had. `MERCS_BUZ1_OVERLAPS=authored` draws both faces, as the control. See
ADR 0049's W12 section.

### buz1scn1's lowered mesa mended: its western wall closed, its pits one surface, its runway 3 cm over the top, in both presets (W14; wave 5, to fly)

The owner's corrections to his own departure, in Classic and Enhanced alike
(`RULE` version 44, a placeholder: version 34's byte takes a third value).
His Q9 of stage 7: "I'm noticing some broken and unclosed geometry along the
western side of the mesa, and some of the pits on top of the mesa have flat
planes overlapping ramped lips of the pit. can we correct these small
anomalies as well? the runway can also be lowered a bit (it's hovering a bit
high off the ground currently, instead it can be just a few centimeters off
the ground plane, enough that we don't have any Z-fighting)."
- **The western wall** split from the foot to the rim, 21 m wide, along the
  seam of `TL1CRCLB` and `TL1CRCLC`: W12's walls drew each sheet's copy of
  the seam in towards its own rim, the copies lying a centimetre apart as
  authored. They are now set together after the walls are drawn in. And at
  five notches where a pit breaks the rim (two on the western wall) the
  16-bit archive leaves a slit 5.54 m tall under the walls' notch corners,
  which stand at the 8-bit archive's pit depth while its pits were cut
  deeper (the 8-bit archive's walls and pits meet); the corners now come
  down to the pits' floor.
- **The pits**: the five sheets overlap on the top, and where one sheet has
  a pit another's flat top (and the sheets' undersides, culled from above)
  runs over it at the top's height, in both archives; both builds draw and
  stand on it so. Every flat face at the top's height is now cut down to
  what the pits leave, in the drawing and the collision alike, so a pit is
  one surface and a Mech walks down into it where a plane held it before.
- **The runway's** strips, authored 92 cm over the top, and its lines, 32 cm
  over the strips, now lie 3 cm over the top and 3 cm over the strips:
  enough for the world's depth buffer to keep them apart from an eye 20 m
  up across the whole top, ten times over. A Mech on the runway stands
  89 units lower.

A flight recorded before version 44 replays on W12's mesa, and
`MERCS_BUZ1_MESA=w12` is the control (the flight reads Custom). See ADR
0049's W14 section.

### spa2's three cages drop their Merc Mechs as they rise, in both presets (G8; wave 5, to fly)

A correction, in Classic and Enhanced alike (`RULE` version 38, a
placeholder). `spa2scn1` spawns its three Merc Mechs on the plates of three
cages, 52 m over the ice, and each cage rises away as the carrier arrives
over it. Both builds keep a Mech on a rising plate only while the plate
climbs less than its support band in one physical update, about 1,500
units; the plate reaches 434 units a tick, so period frame steps of four
ticks or more dropped the Mech to the ice within a frame or two, and even the
original's drop depends on the machine. This project steps one tick, so the
plate carried its Mech up to 7 km, where it stepped off when its hold
expired, fell for forty seconds and died on landing, out of sight, credited
to the player: the owner's "it never does so ... a minute or so later we get
"Enemy mech destroyed"". **Here** each cage lets go of what stands on it
from the first tick it rises (support withdrawn, colliders out of the swept
world query), so the three land on the ice 591 ticks later, whole, and
fight. No other moving support changes. They stay off the radar and the
cycle keys, as in both builds (their spawns author `0x0C00`; nothing clears
`0x0800`), a question put to the owner (his answer, G9's entry below: shown
once they land). A flight recorded before version 38
replays with the cages carrying them; `MERCS_PATH_REPAIRS=before` is the
control. See ADR 0060.

### spa2's carrier flies its last climb, in both presets (G8; wave 5, to fly)

A correction of a data fault Titanium shipped, in Classic and Enhanced alike
(`RULE` version 38). The carrier's path ends with a `rotate` segment that
climbs 95,000 units, more than the 65,536 divisor of the pitch's `asin`, so
both builds pitch it not a number and its matrix is garbage for ticks 7,826
to 9,646: the owner's "after it reaches it's final cube, it disappears".
**Here** a climb steeper than the divisor is pitched by the segment's own
angle, `atan2(dy, hypot(dx, dz))`, 9.9 degrees; every other segment keeps
the original's `asin`, and spa2's carrier is the only `rotate` path the rule
meets. It flies its path out. A flight recorded before version 38 keeps the
carrier unposed; `MERCS_PATH_REPAIRS=before` is the control. See ADR 0060.

### The face tasks run: spa2's cages drawn black, the blinkers blink (G8; wave 5, to fly)

A recovery, not a departure: both builds run `TSK\0` type 1, which rewrites
a node's face words on a period (16-bit `0x1000DF2A`, 8-bit `0x10009850`),
and this project read none. spa2's cages are drawn black against its black
sky (palette entry 0, from the first tick), where this project drew them as
grey boxes; the blinkers of `mcc1`, `mcc4`, `mcc7`, `sol1`, `sol4` and
`wol1` blink (eleven tasks; `mcc2`'s four bind no drawn face and
`MCC7ARE4`'s is in no scene's closure). Drawing only, both presets. **The 324 star twinkles of six
`*STAR` clusters are read and reach nothing**: each star is a one-corner
face, which this project's world does not draw (and whether the original
lights a pixel for one is unsettled). `MERCS_FACE_TASKS=off` draws every
face as authored. See [the face tasks](behavior/face-tasks.md) and ADR 0060.

### spa2's landed Merc Mechs are on the radar and the target keys, in both presets (G9; wave 5, to fly)

A correction of both builds (`RULE` version 43, a placeholder), the owner's
Q20 of stage 7: "Show them once they land", and "Yes, classic gets the merc
mechs on radar as well". `spa2scn1`'s three Merc Mechs author contact flags
`0x0C00` and neither build ever clears `0x0800`, so the original keeps them
off the radar and the cycle keys for the whole mission. **Here** a Mech
spa2's cage let go has `0x0800` cleared, and nothing else, on the tick it
stands a support band below the plate it was dropped from: the radar's actor
pass, the player's validators (the cycle keys, the nearest-enemy key, the
identification step) and the external view's walk take it from then on.
A flight recorded before version 43 keeps them hidden;
`MERCS_SPA2_REPAIRS=before` is the control. See ADR 0065.

### spa2's cages are unseen, and the Mechs standing in them, in both presets (G9; wave 5, to fly)

Drawing only, in Classic and Enhanced alike. Both builds draw each cage
black (its face tasks), a box invisible against the original's black sky
whose faces hid the Mech standing inside it. Against this project's stars
and Titanium's nebula panels behind it, the box showed as a starless square
(the owner: "the cubes containing them are still visible"). **Here** a face
its face task paints palette entry 0 on every frame is not drawn (spa2's 36
cage faces, nothing else in the archive), and an actor standing on a cage
that still holds it is not drawn either: each Merc Mech is first seen as it
falls from under the carrier. The colliders and the support are untouched.
`MERCS_CAGES=black` draws them as G8 did. See ADR 0065.

### spa2's carrier leaves level, at its own cruise speed, in both presets (G9; wave 5, to fly)

In Classic and Enhanced alike (`RULE` version 43), the owner: "the dropship
flying off after dropping the last mech currently does so by tilting to a
very strange angle and then flying off at an impossible speed. lets fix
that too." The carrier's last climb is steeper than its pitch's `asin` can
take. The 16-bit build pitches it not a number, so the carrier vanishes at
its last cage and reappears 6 km off; **the 8-bit build's table `asin`
saturates at 90 degrees** (`0x1002070D`), which the 90 its path authors on
that point cancels, so there it climbs away level. G8's `atan2` stood it 80
degrees on its tail. **Here**, the attitude a recovery of the 8-bit build:
a climb steeper than the divisor is pitched by `asin` of its sine clamped
to one, so it climbs away level; and, a correction of both, its segments
after its last hold are flown no faster than its fastest leg between the
cages, 39.7 units a tick (72 m/s), where both fly its authored 305 and then
2,198, on the authored route. A flight recorded before version 43 keeps
G8's climb; `MERCS_SPA2_REPAIRS=before` is the control. See ADR 0065.

### Every AI actor runs on its map's gravity, in both presets (G9; wave 5, to fly)

A recovery, not a departure (`RULE` version 43). Both builds give every
actor the map's gravity: one per-map global for every fall, and every
actor's movement capacity divided by the map's multiplier once at spawn
(16-bit `0x10038545`, 8-bit `0x10028EEB`), the jump's terminal climb the
map's too. This project's assembly set the map's on the AI actors before it
had installed them, so since August every AI actor ran on the compiled 1.0
and 100,000 while the player ran on the map's. **Here** every AI actor runs
on the map's, so on the 47 maps whose multiplier is not 1.0 it moves (1/g:
3.33 times on the stations) and falls as both builds have it, and on 67 of
the 68 an AI jump climbs at its map's ceiling (57 author half the compiled
climb divisor). spa2's
fighters fly 21.98 units a tick, not 6.59, and reach the station about two
minutes sooner (the owner: "The last two aerotech fighters also take a very
long time to get to the fight"); their 120 s hold and their 3 km are
authored. A flight recorded before version 43 replays on 1.0;
`MERCS_ACTOR_GRAVITY=standard` is the control. See ADR 0065 and
[primary Mech movement](behavior/mech-movement.md#chassis-movement-capacity).

### spa2's fighters manoeuvre as aircraft at the station, in both presets (G11; wave 5, to fly)

A recovery, not a departure (`RULE` version 49, a placeholder; the owner's
Q10 of stage 8: "yes"). Both builds' manoeuvre selection tests the raw
class once for the forced unstick and the jump gate behind it (16-bit
`0x10062B46`, 8-bit `0x10049193`), so an aircraft draws from its own table
(`2, 3`, then `7, 13`) whatever it attacks. This project asked the gate of
every class, and its first answer, manoeuvre 0 for a target that is not an
actor, sent spa2's two fighters (class 2, sent at `SPA2ARE1` #16 on the
station's deck) into arm 0, whose request inside 4,500 units put them in the
unstick: they circled their target in it from tick 35,394, ran into each
other on almost every pass and died of it at 44,500 and 44,796, each
credited to the other, which completed the player's "Defend Command Center"
with him idle at his spawn. The stage 7 rules did the same, later.
**Here** the gate is a Mech's alone: the fighters run 2, 3, 7 and 13,
strike the station and live until killed. Any other non-Mech AI actor
attacking a static or a marker draws from its table likewise.
`MERCS_MANOEUVRE_GATE=every` is the control. See ADR 0070.

### buz1's DropShip is unseen until its path task moves it, in both presets (G11; wave 5, to fly)

Drawing only, in Classic and Enhanced alike (the owner: "The dropship that
lands at the end of the mission on buz1scn1 is visible the whole time up
high, lets have it be invisible until it starts moving", and "Yes, classic
too."). Both builds draw a path task's object where its task holds it;
`BUZ1ARE8` #1 holds 801 m over the mesa for 32,760 ticks (181 s), then
comes down to land. **Here** it is not drawn (its faces, original or
remade, nor the target view's picture of it) until its pose first leaves
its point 0. Its static carries no flag the target keys or the radar take,
and its colliders and path are untouched. Only buz1's: the census of every
object held before it moves is in
[path tasks](formats/bwd-path-tasks.md#an-object-held-before-it-moves-and-buz1s-dropship).
`MERCS_HELD_CRAFT=drawn` is the control. See ADR 0070.

### big1's, mcc4's and mcc7's DropShips are unseen until their path tasks move them, in both presets (G12; wave 5, to fly)

Drawing only, in Classic and Enhanced alike (the owner's Q25 of stage 9:
"Yes, both presets."), as buz1's above. `BIG1ARE2` #1 (`dship1`) holds
500 m over big1's ground for 30,940 ticks (171 s); `MCC4ARE4` #1 (`ds`),
which mcc4scn1 and mcc7scn1 share, holds 63 m up for 72,800 ticks (402 s).
**Here** neither is drawn until its pose first leaves its point 0. Their
statics carry no flag the target keys take, and their colliders and paths
are untouched. The holds on the ground (buz1's fighters on their pads,
mcc1's DropShip, med1's trucks) stay drawn. `MERCS_HELD_CRAFT=drawn` is the
control. See ADR 0078 section 3.

### mcc1 ends when both primaries are done, the optional meeting made or not, in both presets (G12; wave 5, to fly)

A correction of both builds (`RULE` version 52, a placeholder; the owner's
note on mcc1scn1 in stage 9, and "So classic needs the fix too."). Both
builds aggregate the player's group from the records authored mandatory
(the requirement byte `== 'M'`, 16-bit `0x1003FF49`, 8-bit `0x1002E108`)
and end the mission only when every one has succeeded. mcc1scn1's
"Rendezvous with Rebel Mech at Nav Beta" (group 0 record 5) is mandatory and
hidden, and is shown only when the optional "... at Nav Alpha" (record 4)
or a hidden reach near it completes. The owner skipped the meeting, made
both primaries ("See Rebel Command safely to Nav Delta", "Escape to Nav
Delta") by tick 31,470, and the mission ran on to the end of his flight
with Nav Beta alone holding it; he came no nearer than 713 m to its
marker. **Here** that record no longer holds the end: everything else about
it (when it starts, what it asks, the records that wait on it, its
announcement) is the table's, so the meeting plays out as authored when it
is made. Only mcc1's record: the census of the 64 scenes with an optional
objective changes no other end, and sig3's, sig4's, spa1's and spa2's
look-alikes, flown, each show the pilot what holds their end (by a timer or
by the pirate DropShip's own progress) and are left as authored.
`MERCS_OBJECTIVE_REPAIRS=authored` is the
control. See ADR 0078 section 1.

### A class 8 craft climbs at its rate; a waiting fighter circles; a flying craft re-probes at the player's cadence, in both presets (R13; wave 5, to fly)

Two corrections and a departure, in Classic and Enhanced alike (`RULE`
version 63, a placeholder, after G13's 61 and R12's 62; the owner's Q4 and Q5 of stage 10, and "Yes,
classic too" for the patrol and the weave). **The climb**: both builds run
the class 8 vertical controller once a physical update (16-bit `0x100090A7`
from `0x1003983A`, 8-bit `0x10005C80` from `0x10029D3B`) and clamp its step
at 300 units (`[0x100870B4]`; `cmp eax, 0x12C`) with no delta in it; this
project steps one tick an update, so the craft moved 2.5 times as fast in
time: big1's fighters climbed 26.7 m in 9 ticks whenever their throttle fell
from full to 0.467, and every class 8 craft in the corpus moved 20 m or more
inside a tenth of a second (95 times in 200 s over the 108 scenes under
Classic's steering). **Here** the step is held to the craft's full speed at
the controller's ten degrees; the controller is untouched; no craft moves
20 m in a tenth. **The patrol**: a raw class 2 or 8 craft smaller than a
DropShip that waits in idle, rest, shutdown or its spawn state flies a 200 m
circle round where it stood (23 fighters in 8 scenes, 6 to 200 s), its AI
untouched; big1's three are sent up to 11 s sooner or 6 s later, because
their trigger is their sensors' reach. A waiting **aerodyne DropShip**
(`DROPA`, `DROPZ`: a lifting body with wings and fins; the owner's answer,
R13's contact sheet for him to confirm) circles too, on the radius that
holds the fighters' turn at its speed (about 395 m at 74 m/s, never under
200 m), only where it stands its collision radius over the scenery all
round the circle, and leaves it the tick it is sent: sig1's two and rev1's
`DROPA` and wol1's `DROPZ` circle, iva3's, iva5's, sig3's, sig4's and
gra2's hover; every craft is sent on the same tick. **The course**: an AI actor
re-probes every 90 ticks after meeting something (both builds, 10 for the
player's object); a flying craft now re-probes every 10, so sig3's and
sig4's DropShip turns till its way is clear and holds it, its heading
swinging 258 to 297 degrees a minute down the valley against 1,720 to
2,707, and reaches Nav Alpha 5 to 6 s sooner. Under the same climb rule a
collision's vertical push on a class 8 craft is held to the controller's 300
units a tick (the solver threw out2's wingmen 21 to 26 m, and a fighter
pressing on the owner's Mech 50 m, in one tick). `MERCS_CRAFT_CLIMB=update`, `MERCS_CRAFT_PATROL=held` and
`MERCS_CRAFT_COURSE=cached` are the controls. See [ADR 0087](decisions/0087-the-flying-craft-climb-at-their-rate-circle-while-they-wait-and-fly-their-course.md).

### A class 8 craft's smoke from behind its engines; a waiting fighter's ring clear of the ground, in both presets (R18; wave 5, to fly)

A correction and a departure, in Classic and Enhanced alike (`RULE`
version 70, a placeholder, after R17's 69; the owner's Q8 and Q9 of stage
11). **The smoke**: both builds carry a class 8 craft's trail points, the
model's own `(0, 0, -1000)` and `(0, 0, -1300)`, through its model node's
world matrix (16-bit `0x10009214` by `0x1005AFCD` and `0x10031730`; 8-bit
`0x10005D40` by `0x10043C80` and `0x10023A20`), and `AIRCRFTC` is authored
nose at `+Z` (nose spike to `+1233`, wings, fins and engine block from
`-700` to `-1289`), so the smoke leaves from behind its engines; this
project shed it at `+1000` along the heading, the nose's tip. **Here** both
builds' points. The shed takes its sixty draws from the random stream only
within the viewer's reach, which a recording keeps, so the rule is stored:
a recording made before version 70 replays with the smoke at the nose.
**The ring**: under R13's circle a waiting fighter circled from where it
waited, and every `AIRCRFTC` waits on the ground (out2's four, wol2's two,
big1's three), dow2's through its crashed DropShip (`V_1DROPX`, 55 m). **Here** its circle is looked
at once, at the 97 points R13's DropShip check reads: its floor is the
highest top under it of the scenery in the band it flies in (its height and
its resting height over its support, 97 m for `AIRCRFTC`, and up through
whatever it then meets) and its own collision radius; a fighter lower climbs
straight up at its climb rate, level, then circles, held no lower than the
floor. Ten of the 42 flying craft change (both presets alike): big1's three
climb 7.5 to 18.8 m in 1.2 to 2.9 s and are sent 0.7 to 3.0 s later (their
trigger is their sensors' reach of the player), out2's four and wol2's two
climb 7.5 to 9.5 m in 1.0 to 2.0 s, sent on the same ticks, and dow2's climbs
to 62.3 m in 24 s and circles 16 m or more over the DropShip; none meets
anything. big1's fighter 5, which R13's census read 600 m "under a top",
stands under big1's held DropShip, 500 m up; that is over its ring, so it
circles from 18.8 m. `MERCS_CRAFT_TRAIL=nose` and
`MERCS_CRAFT_PATROL=aerodynes` are the controls. See [ADR 0098](decisions/0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md).

### A waiting fighter climbs out along its ring, and over a craft held over it, in both presets (R18b; wave 5, to fly)

A departure, in Classic and Enhanced alike (`RULE` version 73, a
placeholder: 63's patrol byte's value 4, nothing appended; the owner's Q15
of stage 12, "they should probably climb out as they're not VTOL designs").
Neither build moves a waiting fighter at all (R13's circle is this
project's); under R18's clear ring it climbed straight up over its field.
**Here** its ring and floor are R18's, but it climbs to the floor along its
ring at its climb rate (6.5 m/s for `AIRCRFTC` at 0.8 g), held no lower than
that climb. The climb is looked at once, before it begins, tick by tick
along the ring exactly as it will be flown: at every point nothing under it
(the scenery whose foot lies no higher than it) may stand higher than its
own size below it, nor, until it has climbed its own size, higher than its
field. Where the climb from the field fails, it climbs straight up first only
as far as a whole tick's climb at a time makes the climbing ring pass (the
lowest such height, found by halving). A craft a path task holds over any
point of its ring raises the band its floor is read in to that craft's top.
The census (every scene, 200 s, both presets' steering alike): ten of 43
flying craft change, none passes through anything it did not already start
inside. out2's four, wol2's two and big1's fighter 3 climb out from the
ground and reach their floors on the same ticks as R18's straight climb;
big1's fighter 5 climbs 9 m straight up (1.4 s, an 11.3 m structure beside
its turn out) then out along its ring toward 646 m (over the held DropShip,
`V_BDROPE`, 500 m to 639 m), 252 m when it is sent at 5,721 (R18's 6,018);
big1's fighter 3 is sent at 5,280 (R18's 5,415, R13's 5,280); dow2's climbs
54 m straight up in 21 s, then 3 s out along its ring to 62 m, its floor on
R18's tick; big1's fighter 4, placed inside `S_BNUCBA` (a 7.6 m building of
the plant, `BIG1ARE1#35`), still climbs straight up through its roof, as
under R18. Once its floor is reached it is held there while it waits, the
DropShip gone or not. `MERCS_CRAFT_PATROL=clear` is the control. See
[ADR 0098](decisions/0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md),
section 3.

### A flamer's fire heats nobody; its projectiles heat their target once each, in both presets (D9; wave 5, to fly)

A recovery, in Classic and Enhanced alike (`RULE` version 59, a
placeholder; the owner's flamer note of 2026-10-22). Both builds add a
projectile's `+0x48` to the struck Mech's heat input once (16-bit
`0x100114BA`, 8-bit `0x1000BF76`) and a splash's heat to `+0xDC8`, which no
other instruction in either build names (16-bit `0x10012CFF`, 8-bit
`0x1000D1F8`). This project delivered the splash's heat, so the fire effect
10 sets on a flamer's or an inferno's target heated it by 14.1 over its
905 ticks; one trigger pull of a flamer, 30 by its projectiles, came to 143,
and an AI Flashman's took a stood player from cold to 127.5. **Here** the
fire heats nobody. `MERCS_SPLASH_HEAT=delivered` is the control. See
[ADR 0085](decisions/0085-a-splash-s-heat-reaches-no-mech.md).

### A flamer or a PPC brings a Mech's heat no higher than 90, in both presets (D10, D10b; wave 5, to fly)

A departure, in Classic and Enhanced alike (`RULE` version 65, a
placeholder; the owner's Q1 of stage 11 and "Yes, classic too for the
flamer's 90 cap."; of the PPCs, "Yes, cap them at 90 if so also. The
nuke, no"). Both builds add a flamer projectile's 3, and a PPC bolt's 3.5,
to the struck Mech's heat input at any heat. **Here** a projectile of
weapon type 8 (`FLAMER`, `cFLAMER`) or 6 (`PPC`, `erPPC`, `cerPPC`) adds it
only up to 90, counted with what the Mech's input already holds that
update, and none at or above 90, on the player's Mech and every AI's
alike; every other heat, the nuke's 50 included, is untouched. The 90 is
the internal heat, which both builds' cockpit shows over a scale of 100
and this project's HUDs show unchanged. `MERCS_FLAMER_HEAT_CAP=off` (or
`MERCS_TARGET_HEAT_CAP=off`) is the control. See
[ADR 0092](decisions/0092-a-flamer-brings-a-mech-s-heat-no-higher-than-90.md).

### gra3's deserter on Nav Alpha takes the bribe, in both presets (G15r; wave 5, to fly)

A correction of both builds' table (`RULE` version 68, a placeholder; the
owner's "Yes, fix the hole." of the Dread Legion's offer). Both builds
leave a deserter who reaches Nav Alpha with the Draconis Mechs alive
flying: gra3scn1's group 0 record 10, "Destroy Draconis Support" (a reach
of Nav Alpha), waits on both Draconis deaths, which already fail the
mission by record 12, so its record 11 (fail the group) never comes.
**Here** record 10 waits on record 4, the turn back, so the deserter's
dust-off completes it and record 11 fails the group on that pass (outcome
code 3: the bribe's debrief `gra3dbff`, `gra3cam1`'s award B); a record 20
appended to the group fails record 10 once the ship is cleared, so a
deserter who goes back and clears it still wins. Only gra3's table: the
census of every scene in the archive changes no other.
`MERCS_DEPENDENCY_REPAIRS=authored` is the control. See ADR 0094,
*gra3's bribe taken at the DropShip*.

### An ammunition explosion's blast is credited to whoever's blow set it off, in both presets (G12; wave 5, to fly)

A recovery, in Classic and Enhanced alike (no `RULE` byte; the owner's Q7
of stage 9: "Yes."). Both builds spawn the blast of a bin going up (effect
7) with the critical handler's attacker as its owner (16-bit `0x10036FD4`,
8-bit `0x1002818F`), so a neighbour it kills is the kill, tally and salvage
of whoever's shot, splash or collision set the bin off. This project owned
it by the exploding Mech until G12, which is nobody's tally. A heat
override's cook-off keeps the Mech's own, as both builds pass it.
`MERCS_AMMUNITION_CREDIT=victim` is the control. See ADR 0078 section 2.

### Spawns start on their ground, in both presets (G10; wave 5, to fly)

A correction of both builds (`RULE` version 46, a placeholder; the owner's
note 1 of stage 7: "we should fix this either way, and for any other
missions that exhibit this behaviour also"). Both builds' group placement
writes the marker's height and asks for no ground (16-bit `0x10040733` into
`0x1002A44B`, 8-bit `0x1002E5C0` into `0x1001DFE0`), and the physical update
lets a raised actor fall from the first frame. **Here** every ground actor
(every raw class but the aircraft, the DropShips and the emplacements) and
the player whose feet stand more than the ground-follow band over its
support is set down on it before its first update, by the runtime's own
support query (the remade sheets, the relief and spa2's cage plates count),
at the height its fall would have landed it. gra1's five Dread Legion Mechs
and three town tanks stand in the town from the first frame instead of
landing from 246 to 263 m on ticks 607 to 1,268; the `mis` scenes' player
starts on the floor instead of 100 m up. `MERCS_SPAWN_DROP=fall` is the
control. See ADR 0067 and
[group placement](behavior/group-placement-and-formations.md).

### Every shot turns along its path, in both presets (Q11; wave 5, stage 4)

Drawing only, in Classic and Enhanced alike. Both builds turn a projectile's
node onto its launch direction when they create it (16-bit `0x1005AACC` at
`0x1006DFBE`, 8-bit `0x100438A0` at `0x10061D86`), and only a homing shot's
steer re-aims it each update (16-bit `0x10011A5E`, 8-bit `0x1000C370`): an
unguided round keeps its launch angle for its whole flight, so a ballistic
round arcing under gravity flies on pointing up its launch line ([weapons
and projectiles](behavior/weapons-and-projectiles.md), *The node*, read by
W9). This project re-aims every shot by its velocity each frame
(`mercs_app::projectiles::orientation` from the shot's own direction), so a
round that arcs pitches over along its path. The owner's Q11 of stage 4: "I
think turning it along it's path is probably better." Kept as built, with
no lever: nothing the simulation reads changes (the shot's position,
velocity, light and glow are the same either way), and only rounds that
fall under gravity show it.

### A static's target box: retired, the 16-bit sphere adopted (A6, 2026-10-15)

This project drew a static's target box half an extent over its placement, a
stand-in from before the static arm was read (it covered a static whole 21%
of the time). Both builds draw it around the node's world sphere (16-bit
`0x100340EF` its radius either side, 8-bit `0x10025C50` half of it, each held
to half the view across). After the side by side renders, the owner
(2026-10-15): "The sphere target boxes (16-bit titanium) are definitely the
best of the bunch and we should use that." The 16-bit sphere is now the
default in both presets, the original's rule, so no divergence remains;
`MERCS_STATIC_BOX=placement` draws the old stand-in and `sphere8` the 8-bit
build's, as controls.

### An actor's target box at every bearing: retired (A7, 2026-10-15)

This project sized a Mech's or a vehicle's target box by projecting its
point moved along the world's `x` axis, so a target due east or west of the
eye drew the eight-pixel floor whatever its size or range (found by A6).
Both builds size it by the extent over the point's view depth (16-bit
`0x10033E92`, 8-bit `0x10025A90`, the same rule), so from every bearing.
The owner's Q23 of stage 2b: "Yes, fix it in both presets." It is now the
original's in both presets, in the desktop HUDs and each headset eye, so no
divergence remains; `MERCS_ACTOR_BOX=axis` draws the old rule as the
control. The eight-pixel floor itself is this project's: neither arm floors
the box ([hud.md](behavior/hud.md), *The target boxes*). **Since B8 (the
owner's Q16 of stage 3, "we'll follow the original under classic") it is
the Enhanced HUD's alone**: under the original's HUD, Classic's column, a
far target's corners close in until they meet, as both builds draw them
(16-bit `0x1003402B`-`0x100340E3`, 8-bit `0x10025BEE`-`0x10025C40`), and
the original HUD's own two-pixel hold is gone with it. The Enhanced HUD
keeps eight, under its brackets' 22 to 60 pixels.
`MERCS_TARGET_BOX_FLOOR=8` (or `none`) sets it for a flight. No `RULE`
version: the floor follows the HUD the career already records, and the box
reaches no recording.

### A section a loadout authors empty stands until struck: retired (A7, 2026-10-15)

This project's catch-all settle destroyed every section at or below zero
structure on the first tick, so sig2scn1's two Clan turrets, whose loadout
`TUR00MLA` authors both side torsos and both legs empty (the only two of
the corpus's 572 spawns that author an empty section), were wrecks before
the player saw them. Neither build has that sweep: the section handler is
entered from a hit that leaves the struck section's structure at or below
zero, a critical's draw of 12, an ammunition explosion, and the shared
family's start-of-mission sweep of the player's side
([damage resolution](behavior/damage-resolution.md), *Sections a loadout
authors empty*). The owner checked the original (Q24 of stage 2b): "they
remain until the player fires upon them". Fixed as a recovery in both
presets, `RULE` version 27 (a placeholder): a recording that predates it
replays with the turrets lost on the first tick, as flown, and
`MERCS_EMPTY_SECTIONS=lost` is the control (the flight reads Custom).

### N04: a point light's box gates a remade sheet's mesh, not each face (Proposed)

The original lights a mesh by a dynamic light when the light's box holds any
vertex of the mesh, and then lights every vertex of it by the positive
cosine, with no box per vertex (recovery,
*The box gates a mesh, not a face*). The stage, under both presets and both
world renderers, tests the box against each face's centre instead. That is
the original's answer on a small model and not on a large one: on SIG2's
remade canyon sheets it lit a box-shaped patch with a toothed edge, the
owner's "geometric shadows". Under the Enhanced GPU world a remade sheet's
draw is now gated by its mesh and lit per fragment by the positive cosine
(`MERCS_LIGHT_GATE=mesh`, the default; `face` restores the per-face box).
So one impact near a sheet lights all of it, as the original's mesh rule
does; a neighbouring sheet that no box reaches stays unlit, so a seam can show
at a sheet border. Unchanged and still per face: Classic, the CPU stage,
archive geometry (an original sheet's large faces still switch whole) and
remade structures. The 8-bit build gates by the mesh too (`0x10021E90`,
read in wave 5's D5), lighting per face where the 16-bit build lights per
vertex; this follows the 16-bit build, as the authored scene light does
(owner D7). See ADR 0045 section 11.

**No longer a divergence (wave 5, D5, the owner's Q10):** the stage lit a
face by a point light from behind as from in front (the cosine's `abs`).
Both builds light only the side that faces the light, and so does every
path here now, in both presets and both world renderers.

### D5: the archive's geometry gated by its mesh under Enhanced (Proposed)

The owner's Q9 ("Yes it should"): the mesh gate above now covers every
ordinary draw of the Enhanced GPU world as well, the archive's faces, the
original sheets drawn with the ground detail off and remade structures.
Each draw is a placement's mesh (or a run no placement claims); the lights
that reach it light every face of it **per fragment**, by the positive
cosine, under the falloff by the fragment's own distance. Under the
original's box that is the original's mesh rule, so a light whose box
reaches an original canyon sheet lights all of it; under the falloff (the
Enhanced default) it removes the last whole-face switching, faces the
vertex stage lit at their centre. A run that spans several models is gated
as one mesh. The floor keeps the stage's term. Classic and the CPU stage
are unchanged and still per face. `MERCS_LIGHT_GATE=sheets` restores N04's
gate alone, `face` neither. See ADR 0045 section 13.

### N09: a ground detail strength past the cap broadens its forms (Proposed)

Not in the original, which has no relief. The project's ground detail (ADR
0048) held its amplitude at the slope cap, reached at strength 3.2 to 6.4, so
the owner's 20 and 30 drew the same ground as 5. Under recipe 2 a strength past
the cap is given as asked, with the hills and the masks' rise broadened by the
same factor, so the proven slope bound stays at 30° and the realised slopes
stay under 15°. Strength 20 on a 4 m class is 80 m of amplitude with forms
4.14 times broader; 30 is 120 m and 6.22 times. Within the cap nothing changes.
A recording names its recipe, and a replay keeps it. `MERCS_RELIEF_RECIPE=1`
holds the amplitude at the cap again. Luthien's three ground materials take a
steep band of their own, 15-30° (`MERCS_RELIEF_STEEP=5,12` restores the shared
band). See ADR 0048 section 10.

### A modern sky under Enhanced (N13, a prototype; Proposed)

*Enhanced's sky since wave 5's S7, without the farther range: see* S7: the
modern sky is Enhanced's sky *below.*

The original's sky is the mission's flat fill behind a dome of shells: a
ring of painted mountains, a scrolling cloud sheet, a sun and a moon panel
(the backdrop); the 8-bit build has a
flat fill above a horizon line. With `MERCS_SKY=modern` (off by default),
the Enhanced linear path draws none of the dome's faces and draws instead a
sky read from the mission's records: a gradient from the `sky` fill to the
fog colour, the sun or moon at the key light `wa` (not at the dome's sun
panel: on `mcc2scn1` the moon moves from the panel's azimuth -146° to the
light's 90°), stars on an authored night, three cloud layers (the low one
at the dome's sheet height, cover and drift direction, a quarter of its
speed; two new above), the ring's skyline drawn again with its own painted
rock, a finer grain, the key light and a farther range, and the world's fog
through a layer of fixed angular height. A review lever picks a fixed
weather, a storm among them (visual, lightning in the clouds only). Classic
and the nearest filter keep the original's backdrop; nothing the simulation
reads changes. Levers: `MERCS_SKY=original|remade|modern`,
`MERCS_SKY_CLOUDS=layers|march`, `MERCS_SKY_WEATHER=auto|clear|fair|cloudy|overcast|storm`,
`MERCS_SKY_DISTANT=uplift|off`, `MERCS_SKY_WIND=<share of the authored
drift>`, `MERCS_SKY_DEBUG=taps`. See
[the sky and distant silhouettes](world-assets/sky-and-distant-silhouettes.md)
and ADR 0047 decision 17.

### N11: Enhanced fog to 1.25 km on a ramp, and tinted night windows (Proposed)

Both original builds fog by a straight line in depth: the 16-bit engine's
vertex byte and its device's table fog (mode 3, linear), and the 8-bit
build's ground depth cue through its `FOG` light ramp
(recovery, *N11*). Under the
Enhanced linear filter the fog now completes at 1.25 km (2.5 times the
device's 500 m; wave 3 was 750 m) and ramps by a smoothstep by default, with
the original's line and an ease-out as the other review candidates. The far
distance reaches the tuned fog where a scene authors less (16 of 108 scenes
at 1.25 km), so the world does not end before its fog completes. The modern
sky takes the same curve through its fog layer. The lit night windows'
subset is unchanged, and each lit tile now takes warm yellow, harsh white or
light cyan by its rank in its block (two, two and one of five); daylight is
unchanged. Classic and the nearest filter are unchanged. Levers:
`MERCS_FOG_TUNING=<gain>|1.5|legacy`, `MERCS_FOG_CURVE=smooth|linear|haze`,
`MERCS_FOG_FAR=fog|record`, `MERCS_WINDOW_TINTS=mixed|warm`. See ADR 0047
decision 18.
**sol1 alone** (E6, ADR 0076): its red fog completes at 750 m (1.5 times),
the owner's choice from rendered comparisons; `MERCS_SOL1_FOG_TUNING=map`
takes every map's range.
**The sandstorm, mcc3 and mcc6** (fixes-37, the owner's checklist 35: "this
mission implies a bit of a sandstorm is raging ... we need to also have the
fog effect appear much closer in"; mcc6, mcc3's alternative, "will also need
the closer fog distance"): the two `SKYGND.PAR` records alone of 94 author a
fog of 8,000 units (80 m; `fog=134,113,93 density=4000,0,4000`), the next
shortest the iva maps' 40,000. Their fog completes at 250 m (0.5 times the
device's) and the modern sky's fog layer is as high as the fog distance, so
the whole sky is drawn in the fog's colour and no shape stands cut out
against a clear sky: his pick from the stills ("250 m, sky veiled"). Classic
keeps the device's 500 m and the original's sky. `MERCS_SANDSTORM=off` draws
them at every map's range and sky; `MERCS_SKY_FOG_HEIGHT=<share>` sets the
sky's layer outright (a review lever).

### N10: props change level by morphing, and tufts and shrubs are larger (Enhanced, Proposed)

The original draws no props; this is an Enhanced presentation choice. The
prop library gains a nested form whose coarser levels are subsets of the
finer, with morph targets that slide each level onto the next before it
changes, so a branch grows out of its parent rather than appearing in
blocks; a tree's far card still meets its last mesh by D3b's blocks. Grass
tufts and shrubs are drawn 1.3 times their library size by default, with
1.15 and 1.5 as the owner's other candidates; their placement and density
are unchanged, and trees and rocks keep their size.
`MERCS_DRESSING_TRANSITIONS=dither` with `MERCS_DRESSING_SCALE=1` restores
wave 3's look exactly. See ADR 0050's N10 section.

### N16: the ground detail varies by region, plains, rolling ground and hills (Proposed)

Not in the original, which has no relief. Under recipe 3, now the current
one for a flight with ground detail on, each map's ground is cut into
regions of plains, rolling ground and hills a few kilometres across, with
borders a few hundred metres wide and every 4.8 km block holding all three.
The plains keep half the land's long swell and little else; the rolling
ground is recipe 2's; the hills add a second, narrower field of the same
height (up to 120 m) whose breadth is set by a measured slope of 35° rather
than the proven 30° bound, as the owner approved for the hills. The whole
ground is held to a measured 35°, under the AI's walkable 40°, so every hill
can be walked; the authored sheets stay the only walls. The noise's
lattices are turned, which ends the square-cornered swells, and the masks
meet between different things in a smooth minimum, which rounds the creases
between pads; what a mask held flat stays flat. At strength 20 on a 4 m
class the hills reach a 95th percentile of 11° and a median of 5° (rolling
ground 4° and 1.5°; plains 3.6°, from their borders, and 0.7°). A recording names its
recipe and a replay keeps it; `MERCS_RELIEF_RECIPE=2` gives N09's ground and
`1` the reviewed wave 3 build's. See ADR 0048 section 11.

### N17: a fog band at the horizon over the original and remade skies (Proposed)

The original draws its dome unfogged, so under Enhanced's 1.25 km fog the
fully fogged distant world stood as flat fog-coloured shapes against a clear
sky. Under the Enhanced linear filter, after the backdrop, the original's
dome and the remade sky now take the world's fog colour through the modern
sky's own layer (half fogged 3° up, by the world's ramp), over whatever lies
at or beyond the fog's distance; the nearer world is left to the pixel, and
the remade sky's own 5° band gives way to it. On by default as the owner
recommended; a Graphics row (*Fog band at the horizon*) and
`MERCS_HORIZON_FOG=off` turn it off, which draws the skies as before. Classic
and the nearest filter are unchanged. See ADR 0047 decision 19.

### N17: the modern sky's weather from the missions' records (Proposed)

Under `MERCS_SKY=modern` only, the weather is no longer the dome's cloud
cover alone: a committed table generated from each mission's records
decides it, rule by rule ([sky weather](world-assets/sky-weather.md)). What
falls is the original's own `WTHR` record, which both builds read and draw
as rain or snow about the eye (what falls);
the modern sky draws its expression of it, a deck and veils of rain, snow or
ash in the sky, not the original's falls about the eye. The air's haze is
the fog's colour and distance, night and dusk the authored lights and fill,
and a night's clouds take the brightness the original's unlit dome sheet
shows. Neither preset drew the original's near falls; since wave 5's W7
Classic draws them and Enhanced a modern near-field pass (the two W7
entries below).
Levers: `MERCS_SKY_WEATHER=auto|dome|clear|fair|cloudy|overcast|storm|rain|snow`.
See ADR 0047 decision 20.

### N17: the distant spires as geometry under the modern sky (Proposed)

The original's spires are painted on its dome's ring, which follows the
eye. Under `MERCS_SKY=modern` they are now a ring of mountains built from
each map's painted skyline (`mercs_texgen::spires`) and standing in the
world beyond its farthest face: seen from the world's middle each crest
stands where the painting does and nothing rises above it, and away from the
middle they shift as real geometry does. They take the key light, the
painted rock's colour and the world's fog through the sky's layer (or by
distance alone with `MERCS_SKY_SPIRES_FOG=distance`), and the painted range
is not drawn while they stand. `MERCS_SKY_SPIRES=off` draws N13's painted
range. The original and remade skies keep the painted ring. See ADR 0047
decision 21.

### S7: the modern sky is Enhanced's sky (wave 5; to fly)

The original draws its dome as flown in both builds (the 8-bit build a flat
fill above a horizon line). Enhanced now draws N13's modern sky with N17's
weather table and distant spires by default (`Presentation::sky`, Enhanced's
column; the owner, 2026-10-14), wherever the mission's backdrop is a
planet's dome; a space station's dome or an arena with none keeps the
original's backdrop, with the horizon's fog band over it where the world is
fogged. The painted range is never drawn where the spires stand, and N13's
paler, farther range behind it is gone (the owner's Q47). Classic keeps the
original's dome: its column chooses it, and Classic's look builds no other
sky whatever is chosen. An older career takes its preset's column; a
recording made before `RULE` version 24 replays under the original's sky.
Nothing the simulation reads changes. Levers: `MERCS_SKY=original|remade|modern`,
the Options page's Presentation switch, the review launcher's `-Sky`. See
ADR 0047 decision 23.

### S9: the Solaris arenas keep the original's dome under the modern sky, and the green maps' spires take less haze (wave 5; to fly)

Two exceptions inside Enhanced's modern sky, both the owner's (2026-10-15).
**The arenas** (Q8, "Original dome."): the six Solaris VII scenes
(`sol1`-`sol6`) all have a planet's dome by the modern sky's rule and drew
its clouds above their walls; where the modern sky is chosen they now draw
the original's dome, as flown in both builds, with the horizon's fog band
over it where the world is fogged (only `sol1`). This is the original's
behaviour restored, not a departure, but it departs from the modern sky's
own rule, so it is listed here. **The green maps' spires** (Q6, "Yes
please."): on bet1, bet3, bet5, dou1, rev1, rog1, sur1 and wou1 (grassland
maps whose spires read lighter than the original's painted range by 9.8 to
22.4 L*), and on mcc4 and its twin mcc7 (named), the distant spires are
spared part of the air's and the fog's paling (a per-map row of
`crates/mercs-texgen/data/sky-spire-haze.csv`, 0.65 to 1), so their band
sits near the painted range's lightness. Classic is untouched (it never
draws the modern sky); every other map's frames are as before. Nothing the
simulation reads changes, and no `RULE` version is needed (the career stores
the sky's column, not what it draws on a scene). Levers:
`MERCS_SKY_ARENAS=modern` (the arenas as S7 drew them),
`MERCS_SKY_SPIRES_CLEARING=off` (every map's spires as N17 drew them) or a
number for every map. See ADR 0047 decision 23, S9's addendum.

### W9: the spires' tops climb smoothly and keep their texture (Enhanced; wave 5, to fly)

The original has no spires: it paints its range on the dome. Under the
modern sky (Enhanced's) N17's spires climbed in flat-topped steps a texel
of the painted skyline tall, with a dark notch under every step, and the
face under the ridge streaked vertically (the owner's Q13 of stage 3). Now
the crests run on the line through each step's middle, and the painted
strip is draped by height over each column's top fifth and held inside the
painted mountain, so neither the notches nor the streaks are drawn; the
faces below keep N17's and S9's look. Classic is untouched. Drawing only,
no `RULE` version. Levers: `MERCS_SKY_SPIRES_CRESTS=texels` and
`MERCS_SKY_SPIRES_DRAPE=centre` (N17's spires), `guard` or `height` (two
other drapes, for review). See ADR 0047 decision 21, W9's addendum.

### W13: the spires close round, keep every column's height and stand to the ground (Enhanced; wave 5, to fly)

The original has no spires. Three faults of this project's spires under the
modern sky, from the owner's flight note 4 of stage 6, mended: the ring's
wrap at due north sampled the whole painted strip backwards inside one
column (vertical lines up the spire there); a painted texel one step under
the mountain level ended its column's height (gra1's and gra4's spire fell
to the ground at due west between two tall columns, with sharp sides); and
nothing stood under the innermost row, about 70 m up under the tallest
crests, so the sky showed under the spires' feet from the ground (gra4).
The wrap now has corners of its own, a column's mountain is read through
holes of up to two texels, and a skirt hangs from the innermost row below
the floor. Classic is untouched. Drawing only, no `RULE` version.
`MERCS_SKY_SPIRES_SEAMS=authored` (or `wrap`, `holes`, `skirt`) gives the
spires as before. See ADR 0047 decision 21, W13's addendum.

### W14: the spires' feet reach the ground (Enhanced; wave 5, to fly)

The original has no spires. A fault of this project's spires under the
modern sky, from the owner's Q16 of stage 7 ("one spire out to 55 degrees
... looks like it's floating above the ground"): the mesh left out its
flat quads, the innermost rows under each spire, so from an eye a few metres
up a strip under each foot stood open, and where the relief ground stopped
short of it (seen on gra4 from the plain north of its remade ground) the
sky showed through under the spire. Those quads are now drawn down to the
innermost row under every spire; the gaps between spires keep the sky.
Classic is untouched. Drawing only, no `RULE` version.
`MERCS_SKY_SPIRES_SEAMS=feet` gives the feet as before. See ADR 0047
decision 21, W14's addendum.

### W13: buz1scn1's runway keeps its own image under Enhanced's slope materials (Enhanced; wave 5, to fly)

A correction to an Enhanced departure. Both builds draw `buz1scn1`'s runway
strips in `BUZ1GRO3`, the pale pitted stone, against the top's `BUZ1GRO1`.
Enhanced's slope materials (D13) are chosen by the image, and the BUZ pair
made `BUZ1GRO3`'s remade texture as its shallow material, the top's cracked
dirt, so the runway vanished into the ground under the remade textures (the
owner's flight note 2 of stage 6). A flat sheet laid within 2 m over another
in an image a pair would replace is now a marking and draws a copy of its
image made from the image's own recipe, with no pair; the mesa's pits, in
the same image, keep the pair. Over the 108 mission scenes that is buz1's
three strips alone; the paved roads and lines elsewhere draw their own
recipe already. Classic, the original textures and the nearest filter draw
the archive's images as before. Drawing only, no `RULE` version.
`MERCS_SHEET_MARKINGS=ground` is the runway in the pair's material, as
before. See ADR 0049's W13 section.

### W7: Classic draws the original's falls, as a correction (wave 5; to fly)

Both original builds fall rain, snow or ash round the camera where a
mission carries a `WTHR` record (rain on `wol1`, `wol2`, `wol4`; snow on
`iva1`, `iva2`, `iva4`; a dark brown fall, ash, on `mcc3`, `mcc6`), and
this client drew none. Classic now draws them as both builds spawn and move
them (what falls, *The falls, read to the
draw*): nine cells round the camera, the record's rate a second each, at
most 45 alive, starting 100 m above the world's zero and freed at it, with
no splash. A rain fall is two streaks drawn as the 16-bit build draws them,
a sliver white at an eighth (the 8-bit build's streak, a shade off the
pixel it crosses, needs the frame's palette indices, which a true-colour
frame does not have). A snow or ash fall is a dash in its colour table's
palette entry for its depth, as the 8-bit build draws it; **the 16-bit
build computes that entry and then draws a fixed grey**, so Titanium's
`MCC` ash is grey: the 8-bit build's colour is taken, the 16-bit build's
loss not reproduced. What differs from both builds:
- **the draws are this client's own stream**, not the simulation's shared
  one (the 16-bit build takes about two hundred draws from it as a fall
  spawns, three for each of its 64 points, the 8-bit build about a
  hundred, and both one a fall a frame), so a fall
  changes nothing a tick computes; and only the two points ever drawn are
  kept;
- **a line is one of the original's 480 lines wide**, scaled to the frame;
- **the falls are tested against the world's depth**, as every Classic
  effect has been since the owner's corrections (both builds' rain writes a
  depth of one, which their devices do not test).
`Presentation::falls`, Classic's column the recovered falls (`RULE` version
26, a placeholder). An older Classic career takes them; a recording made
before version 26 replays with nothing falling. Levers: `MERCS_FALLS=none`
(the control, as flown before), `recovered`, `modern`; the review
launcher's `-Falls`. See ADR 0047 decision 24.

### W7: Enhanced's near-field rain, snow and ash, and lightning on the rain maps (wave 5; to fly)

Enhanced draws the eight missions' falls as a modern near-field pass in
place of the original's cells: drops and flakes in a box of 28 by 16 by
28 m about the eye, the weather table's kind and its share of a full field
(the record's rate), drifting along the record's own sideways-to-down
ratio, the ash in the record's first palette colour; drawn in the world,
depth-tested, each view from its own eye, so a headset's two eyes see one
field with its parallax. The speeds, sizes and colours of rain and snow are
the pass's (rain at 9 m/s, not the original's 100). **Lightning** on the
rain maps, which no record carries (the owner's Q64): strokes at
intervals, deterministic from the tick, each lighting the sky's clouds,
the scene's ambient, the fog's colour and the cockpit together, in one to
three pulses at least 0.35 s apart (no more than about three flashes a
second, for photosensitive pilots).
**No thunder is played**: neither archive carries a thunder sound, and none
is invented; each stroke's clap comes due after its sound's travel and
goes to a hook. Nothing the simulation reads changes. Levers:
`MERCS_FALLS`, `MERCS_LIGHTNING=off` (a comfort switch),
`MERCS_LIGHTNING_AT=<seconds>`; the Options page's Presentation switch; the
review launcher's `-Falls`, `-Lightning`, `-LightningAt`. See ADR 0047
decision 24.

### W8: the owner's thunder on the rain maps, at full depth (Enhanced; to fly)

**The thunder W7 left as a hook now plays** (the owner's Q9): his three
claps (`assets/sounds/`, `assets/thunder/` until item 10; 44.1 kHz mono 16-bit), one a stroke, the one the
stroke names from the scene's seed, when its sound's travel has brought it,
as loud as the stroke is near and from its bearing, held with the menu, the
pause key and a lost focus. Neither archive carries a thunder sound, so
there is nothing of the original's to keep; Classic has no storm and no
thunder (his Q10). **The project's own sounds play at 16 bits**, on three
voices of their own after the one-shots' sixteen and the sound tasks'
eight, where every original voice is unsigned 8-bit mono; the archive's
sounds keep their 8-bit path exactly (an archive-backed test holds their
samples and mix to the build before). A clap takes no fight's voice and no
fight's sound takes a clap's. **Lightning's comfort switch is an Options
row** (Presentation, beside the falls; kept in `graphics.json`), on by
default: off, no flashes, and the rain and the thunder go on. Sound and
light only. Levers: `MERCS_THUNDER=off` (none),
`MERCS_SOUNDS=<directory>` (`MERCS_THUNDER_SOUNDS` until item 10), `MERCS_LIGHTNING=off` (over the row).
See ADR 0047 decision 24, *The thunder and the comfort row* (W8).

### N18: modern shadows under Enhanced, from the key light (Proposed; owner-approved departure)

The 16-bit original's shadow (recovery) is
an actor's upward faces flattened straight down onto the one height its
light-pool mark carries, black at alpha 128, whatever the light; this
project drapes those corners on the support (its own labelled divergence)
and draws none for static objects. On N08's finding that the drape cost 2.1
ms of the CPU's frame under the remade sheets, the owner asked to "remove the
original game's shadow placement system and replace it with a proper modern
efficient shadow system instead". Under Enhanced, on the GPU world, the
shadows are now a shadow map cast along the mission's **key light** (its
first authored light; the legacy stand-in's sun with `MERCS_SCENE_LIGHTS=legacy`):
cascades fitted once a frame to the views' enclosing cone and shared by
both eyes in VR, snapped to their texels, filtered softly. Mechs, vehicles,
structures and remade world assets, the ground relief and the remade
sheets, and the props (casting into the first cascade only) cast and
receive. A shadow takes away only the key light's share of
a surface's light, so an authored night's moon casts a faint one by the
mission's own numbers; the fill light and every point light cast nothing.
The drape and its support queries do not run at all. Classic, the CPU world
(the reference), the software renderer and the nearest filter keep the
draped shadows. Not changed: the simulation, collision, replays. Levers:
`MERCS_SHADOWS=modern|draped|off` (unset: modern under Enhanced, draped
under Classic; `draped` under Enhanced is the launch base's frame to the
pixel), and the map's shape, `MERCS_SHADOW_CASCADES`, `_SIZE`, `_DISTANCE`,
`_SPLIT`, `_SOFTNESS`, `_PROPS`. See ADR 0045 section 12.

N19 corrects two things in the same departure, neither a claim about the
original. The cascades are fitted about the eye rather than ahead of it
along the view, so a shadow no longer comes and goes as the head turns (the
owner's report); `MERCS_SHADOW_FIT=view` keeps N18's fit. And the
receivers read the same tent filter by four gathered comparisons instead of
nine bilinear ones, the same shadow for a fraction of the cost
(`MERCS_SHADOW_FILTER=taps` keeps the nine). `MERCS_SHADOW_REFRESH=2`, the
default since the owner's Q74, draws the last cascade only every other frame
(`1` every frame). See ADR 0045
section 12.

G7 takes the same departure two steps further, at the owner's word, neither
a claim about the original. The remade cockpit interior's sun now goes dark
where the world's map says a building or the ground hides it (his Q72,
"Yes"), its key light's share alone, read at each of its points moved
towards the light past the player's own body so that the interior never
shadows itself; `MERCS_COCKPIT_SHADOW=off` keeps only the interior's own
sun tiles. And the props cast past the first cascade, out to the shadows'
800 m, each by a cheap caster (a tree's card turned to the light, any other
prop's last level; never the grass) where the cascade's texels can resolve
it; `MERCS_SHADOW_FAR=off` keeps N19's props in the first cascade alone.
See ADR 0045 section 12.

### N12: a second ground material blended into the first (Proposed, off by default)

Neither original build draws more than one image on a face. Under
`MERCS_MATERIAL_BLEND=landform|noise|mask`, a pilot that is off by default,
the Enhanced GPU world blends a second seamless material into a slope pair's
shallow layer: on the SIG maps, SIG1GROU's laterite takes ROG1GRO3's
red-brown gravel where a world-space mask says so (recipe 3's hills, a
procedural noise, or an authored image), with the two materials' heights
leading a soft edge. A larger-scale variation brightens or darkens the ground
over tens of metres and draws the laterite a second time, turned and at 19 m,
in patches, which breaks its visible 16 m grid. The steep rock and its band
are applied over the result exactly as before; the simulation, the relief and
recordings are untouched. With the lever off every frame is the launch base's
to the pixel. See ADR 0047 decision 22.

### N21: dead snags keep every branch at every distance (Proposed)

The original draws no props; this is an Enhanced presentation choice.
Under the props' morph, a dead snag keeps every branch and twig card of its
finest level at every level, as cheaper tubes (the kept form, the owner's
choice, Q83), so no branch grows out of its parent as the eye comes near.
The card is drawn from a level that keeps every branch.
`MERCS_DRESSING_SNAGS=full` draws the finest level itself out to the card
instead (at most 41,504 triangles a view on the snag maps, 2% of the props'
budget; the default until Q83). `MERCS_DRESSING_SNAGS=n10` restores N10's snags, and
every frame is then the launch base's. Every other prop is unchanged. See
ADR 0050's N21 section.

### T5: the ground detail's rise keeps one width, and the arenas and stations take none (Proposed)

Not in the original, which has no relief. Under recipe 4, now the current
one for a flight with ground detail on, the rise from a mask's edge to the
full relief is 500 m at every strength, where recipe 3 widened it with the
strength (100 m at 1, 414 m at 20, 622 m at 30 on a 4 m class), so a
mission's play area is the same size at every strength and only the land
beyond it grows (the owner's terrain census decision 4). 500 m, not 100 m,
because at one width the rise steepens with the strength: 100 m put up to
11% of the rise past the AI's walkable 40° at strength 30, and 500 m is the
narrowest width that keeps every rise under the ground's measured 35° on
every map at every strength the Options row offers. And the Solaris arenas
and the space stations take no relief at all (decision 3): `sol5scn1` and
`sol6scn1` had 6 m of rock relief inside their walls, `spa1scn1` 4 m of
snow. Everything else is recipe 3's. A recording names its recipe and a
replay keeps it; `MERCS_RELIEF_RECIPE=3` gives N16's ground. With ground
detail off, the default in both presets, nothing changes. See ADR 0048
section 12.

### T5: the relief ground and the archive's faces take a steep band each (Proposed)

The remade steep material is an Enhanced look (ADR 0048 *9*, N09). Its band
was one per material pair, and `MERCS_RELIEF_STEEP` moved it on the relief
ground, the archive's faces and the authored and remade sheets at once. Now
the relief ground takes its own (`MERCS_RELIEF_STEEP`) and the faces and
sheets theirs (`MERCS_SHEET_STEEP`), each `map` or `<from>,<to>`, so the
owner's Q25 variants can move the band on the new hills and leave the
canyon and valley walls as they are (decision 5). Both per-map defaults are
today's band (Luthien's pairs 15-30°, every other 5-12°), so at the default
every frame is as before. See ADR 0048 section 12.

### T6: past strength 5 the relief ground is textured as at strength 5 (Proposed)

Not in the original, which has no relief and no remade steep material. With
ground detail on, the relief ground's steep material is chosen by the slope
the ground would have at strength 5's height, its slope times `5 / strength`
past strength 5 (the owner, 2026-10-14: "strength 20 can copy strength 5's
terrain texturing"). The ground keeps its own relief, light and normal maps;
only the choice between the floor's material and the map's rock moves. At
strength 20 on `sig2scn1` the rock that the hills and the rise had taken is
gone, as at 5. At or under strength 5, and with ground detail off, nothing
changes. `MERCS_RELIEF_TEXTURING=relief` is the rule before. See ADR 0048
section 13.

### T6: an archive face's steep material blends over 5 m at its edges (Proposed)

The remade steep material is an Enhanced look. An archive face took it by
its own flat normal, so the material swapped at the face's edge (the
owner's Q25: "a sudden ugly swap at the seam line", on `lut4scn1`). Now
within 5 m of a face's edge its steepness blends toward the edge's, the
mean of the faces that meet there, the same from both sides, and a corner
on the floor's plane meets the floor; a vertical cliff still meets the floor
in a line. The remade sheets and the relief ground already blended and are
unchanged; Classic draws no remade materials and is unchanged.
`MERCS_SLOPE_SEAM=hard` keeps each face's own. The relief ground's band
also takes a per-scene row for the two pairs that span two terrain types
(`MCC1GROU`, `GRASS00`), each today's band until the owner picks. See ADR
0048 section 13.

### M8: the relief ground's material varies by height, shape and patch, and breaks its repeat (Proposed)

Not in the original, which has no relief and draws one image on its floor,
repeated. With ground detail on, under Enhanced, the relief ground's paired
material now varies: valley floors and troughs take a variant of the same
material (its own recipe made again under a new seed, in its map family's
tone: drier for grass and soil, paler for sand, snow and rock, P8 after the
owner's Q14 of stage 4, and 18% darker for ice, P9 after his Q11 of stage
5; M8 first made it 18% darker everywhere, which
`MERCS_TERRAIN_VARIANT_TONE=darker` keeps as the control), which also lies
in broad patches across flat ground; the map's rock shows
on the sharpest ridgelines; high ground is a little paler, troughs a little
darker; and the ground is cut into 32 m cells, each drawing the material
turned, mirrored and offset, the joins blended, with a slow drift of
brightness and saturation on top, so its 16 m repeat no longer reads as a
grid (the owner's T5, T6 and tiling note, 2026-10-16). Each part has its own
lever (`MERCS_TERRAIN_HEIGHT_MATERIALS`, `_SHAPE_MATERIALS`, `_PATCHES`,
`_VARIANTS`, `_MACRO`); `MERCS_TERRAIN_VARIETY=off` is the ground before.
The archive's faces, the sheets, structures, roads and props are untouched,
and so is the floor with ground detail off; Classic draws no remade
materials and is unchanged. See ADR 0048 section 14.

### L8: lut4scn1's valley rebuilt as detailed ground sheets (Proposed)

Not in the original, which draws and collides with its own faces. Under
Enhanced, with the world assets lever on (`MERCS_WORLD_ASSETS=remade`), the
remade packages in `MERCS_WORLD_ASSETS_DIR` and the ground relief on, the
valley's two sides, `TL1LUTRA` and `TL1LUTRB`, are drawn and collided as
remade sheets carved with gullies, ridges, ledges, broken rock and hollows,
on the original's footprint and border, every marker and spawn where it
stood, every face the AI or a Mech walked still walkable; in `lut4scn1`,
`lut3scn1` and `lut6scn1`, which place the same blocks. The valley floor
stays the original's. With the lever off, or the relief off, nothing
changes; Classic flights keep the original's geometry. A recorded flight
names the sheets it collided with (W5). The packages are on the share
(`imports/remake/world/l8/uv-2026-10-16b/packages`), not in git. See ADR
0049's L8 section and [lut4-valley.md](world-assets/lut4-valley.md).

### R8: Enhanced flies the ground relief at strength 20, with ridges, troughs and hills in the play area (wave 5; to fly)

Not in the original, which has no relief (ADR 0048). The owner's T1
(2026-10-16, "Yes."): **Enhanced's column turns the ground detail on at
strength 20**; Classic keeps the original's flat floor. A career saved
before `RULE` version 29 (a placeholder) that stored the relief off at
strength 1, as both columns had it, takes Enhanced's column unless its rules
are Classic's; one that set the relief keeps it; a recording replays on the
ground it recorded. And his T3 ("(b)"): **recipe 5**, now the current
recipe, keeps recipe 4's ground and adds ridges, troughs and hills
everywhere, **the play area included**, held flat only in a clearing round
what a mission placed (structures and pads 10 m, roads 5 m, vehicle routes
15 m, nav markers and spawns 30 m, sheets to their edge) and rising from it
no faster than 25°, its own faces measured to the 30° cap (his T4 (a)); 20
m tall at strength 20 on a 4 m class. A recording names its recipe and its
levers (`MERCS_RELIEF_FEATURES=<size>,<sharpness>,<density>`) and a replay
keeps them. **Back to the original:** `MERCS_RELIEF=off`, or Classic;
`MERCS_RELIEF_RECIPE=4` gives T5's ground with the play area flat. See ADR
0048 section 15 (a placeholder number).

### R8: under Enhanced, an attacking AI Mech closes on a crest that holds its fire (wave 5; to fly)

Not in the original, which neither has relief nor holds an AI's fire for
the world (ADR 0035 is Enhanced's). The owner's T3: "it might require some
improvements to the AI so that it knows how to navigate those changes also.
We'll keep this as an enhanced-only change." Measured first: the AI walks
recipe 5's ground exactly as the flat floor (same paths, arrivals, stalls
and contacts on forced legs), but a ridge between an actor and its target
held 52% of the AI's granted shots on `sig2scn1` with the player advancing,
in runs of 14 s and more. **Under Enhanced** (`Rules::relief_ai`, `RULE` version
29, a placeholder) an actor in `attack` whose shots the relief has held for
two seconds in a row is sent to close on its target through the recovered
selector's own close arm (2); the held share falls to 26% and the longest
run to 2.5 s. **Classic keeps the recovered rules.** **Back to the
original:** `MERCS_RELIEF_AI=recovered` (the flight reads Custom), and
every recording made before version 29. See ADR 0048 section 15.

### R9: Enhanced's ground has real cliffs in the play area, and a cliff takes its rock by its own slope (wave 5; to fly)

Not in the original, which has no relief (ADR 0048). The owner's T4
(2026-10-16, "(a) and (c)"): **recipe 6**, now the current recipe, keeps
recipe 5's ground and adds terraces whose risers stand past the AI's
walkable 40° (74° at the defaults), 15 m tall at strength 20 on a 4 m
class, along winding lines broken by a presence field, so they come as
occasional bands and scarps. None stands within a clearing round what a
mission placed or the features' envelope round it; they rise over 150 m
past it. A cliff blocks a Mech as any wall does (its swept query
reflects and slides it) and the AI steers round it; over the 59 scenes
with relief no spawn or marker is walled in. Under Enhanced the cliffs
take each map's steep rock by their own slope, where the rest of the
relief ground keeps T6's reading at strength 5's slope. No rule changes:
the AI is as recipe 5's (measured) and no RULE version is taken.
Recordings name their recipe and its levers
(`MERCS_RELIEF_CLIFFS=<height>,<frequency>,<steepness>`), and a replay
keeps them. **Classic keeps the flat floor.** **Back to the ground before:**
`MERCS_RELIEF_RECIPE=5` or `MERCS_RELIEF_CLIFFS=0`; `MERCS_RELIEF=off` for
the original's floor. See ADR 0048 section 16 (a placeholder number).

### A Mech walking well beneath a helicopter bumps it: retired (V9, 2026-10-18; to fly)

The owner's flight note of 2026-10-18: "It's also possible to collide with
a helicopter (bump into) when walking on the ground well beneath it."
This project's actor sweep compared a Mech's feet against a vehicle's model
frame. `AIRCRFTA` (`bet1`, `bet2`, `bet5`, `iva2`, `iva4`, `sur1`) authors
its root 10,000 up, so its frame, and its 1,000-unit sphere, sat on the
ground under a helicopter drawn 100 m up; a Mech walking under it was
bumped, and under a dead one it scattered the wreck in the air. Both
original builds compare the two actors' origins, each `MGEO` field 0 over
its support ([actor collision](behavior/actor-collision.md#flyers-are-swept-like-everything-else)),
so they never meet it from the ground. Fixed as a recovery in both presets,
`RULE` version 30 (a placeholder): every pair with a shared-family vehicle
in it is compared at its origins. Over the 108 mission scenes that changes
one pair test of 612,080 on the as-built state, the owner's case on
`sur1scn1`. **Two Mechs are still compared at their positions**, a
remaining divergence the owner may retire: both builds compare them at
their origins too, which changes 71 more tests at the edge of the radius
sum, carries a toppled Mech's sphere with its body, and moves three
archive guards (ADR 0041's V9 addendum). A recording that predates it
replays at the positions, as flown; `MERCS_PAIR_FRAME=positions` is the
control and `origins` the full form (the flight reads Custom).

### A head kill throws nothing: retired (V9, 2026-10-18; to fly)

Both builds' head arm, on its one-in-five kill, enters full-unit
destruction and then throws the head's tagged nodes through the centre
torso's tail (16-bit `0x100369F1 jmp 0x10036A10`, the throw at
`0x10036A23`; 8-bit the throw at `0x10027CE5`); this project read the jump
as the arm's end and kept the head on the wreck
([damage resolution](behavior/damage-resolution.md#section-destruction-cascade)).
Found on the way to the owner's helicopter note. 49 placed chassis tag a
head part to throw (one node each on every Mech; `TANKA` two, `TURRETB`
three); `AIRCRFTA` and every other flyer tag none, so no helicopter is
affected. Fixed as a recovery in both presets, `RULE` version 30 (a
placeholder): a recording that predates it replays with the head kept, as
flown, and `MERCS_HEAD_THROW=kept` is the control (the flight reads
Custom).

### A flyer killed in the air falls and comes apart where it lands, in both presets (V10; wave 5, to fly)

A correction, in Classic and Enhanced alike (`RULE` version 32, a
placeholder). Both builds leave a flyer killed by anything but its centre
torso hanging where it died, burning, for good: it rests on its support
`MGEO` field 0 up and is supported on every tick (16-bit `0x10039594`,
8-bit `0x10029B62`), class 2 holds an absolute height and class 8 its
throttle controller with no lifecycle test (16-bit `0x1003980F`,
`0x10039828`; 8-bit `0x10029D21`, `0x10029D31`), and a supported wreck runs
no physical update (16-bit `0x1003884D`, 8-bit `0x1002908F`). The owner's Q14
of stage 5: "Enhanced and classic. A dead helicopter should not be left
hanging in the air, this was almost certainly an oversight on the part of
the game's original developers, so we'll treat it as a bug fix across the
board", and of the two forms, "We'll go with option (a)". So such a wreck is
let go once, rests by its wreck model's lowest vertex (the second detail
level's), no longer held by its class's rule, and falls whole by the map's
gravity, burning, its burn following it as both builds' burn follows the
object; it comes apart where it lands or on anything it meets, through the
original's own rules for a wreck still in the air (the scatter, `KICKCHNK`).
A centre-torso kill already throws the body and is left as it was. A
recording made before version 32 replays with the wreck hovering, and
`MERCS_FLYER_WRECKS=hover` is the control (the flight reads Custom). See
[ADR 0057](decisions/0057-a-flyer-killed-in-the-air-falls.md).

### A Mech that walks off a cliff's top is held to its face: retired (V10, 2026-10-18; to fly)

This project keeps an actor supported while its feet are within a metre
above the ground under its step (`movement::GROUND_FOLLOW_BAND`), so a Mech
can walk down a hill; both builds have no band and drop it off any descent
by the map's gravity, as a jump's descent falls
([mech movement](behavior/mech-movement.md#off-an-edge-no-band-and-a-fall-by-the-maps-gravity)).
On a cliff's face the band held a Mech to the face, supported, dropping its
walking speed times the face's slope each tick from the first (on
`bet1scn1`'s 12.4 m riser, 125 ticks against a jump's 277 from the same
height). The owner's Q3 of stage 5: "the speed with which the mech falls
over the side should stem from standard gravity for the map (matching
falling speed as if the mech had used jumpjets and then fell)". Retired as a
recovery in both presets, `RULE` version 32 (a placeholder): the band
follows a descent only as steep as the swept query's 45-degree ground
contact, and an actor that walks off a steeper one falls by the map's
gravity until it reaches the ground, tick for tick as the jump's descent
does. **The band remains for walkable descents**, a divergence (the
original moon-skips down every slope). A recording made before version 32
replays with the band on the face, and `MERCS_WALK_OFF=follow` is the
control (the flight reads Custom). See
[ADR 0057](decisions/0057-a-flyer-killed-in-the-air-falls.md) section 2.

### A splash measures its reach from the object's origin, in both presets (V11; wave 5, to fly)

A recovery, in Classic and Enhanced alike (`RULE` version 36, a
placeholder). Both builds measure a splash from the node's `+0x50..+0x58`,
the object's origin, `MGEO` field 0 over its support (16-bit `0x10012BBE`,
8-bit `0x1000D104`); this project measured from the actor's frame on the
ground, a Mech's soles and a helicopter's frame 100 m under its model, so no
missile's splash ever reached bet1's helicopter. The owner's note 3 of stage
6 ("8 volleys of LRM 15 fire were required to kill the helicopter on
bet1scn1") and, after the research, "Agreed." The census over the corpus and
the volleys now taken are in ADR 0058. A recording made before version 36
replays from the position, and `MERCS_SPLASH_CENTRE=position` is the control
(the flight reads Custom). See
[ADR 0058](decisions/0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
section 1.

### A splash reaches by its effect model's stored sphere, in both presets (D7; wave 5, to fly)

A recovery, in Classic and Enhanced alike (`RULE` version 40, a
placeholder). Both builds splash by `[[node]+0x6C]+0x40`, the sphere the
loader builds once per model about the middle of the box round its
vertices (16-bit `0x10003EFA`, 8-bit `0x100027A0`), measured from the
burst's point to the actor's origin; this project reached by the farthest
corner from the model's origin, 893 units for a missile's impact against
the stored 564, 2,113 for the death blast against 1,906. Over the corpus a
tenth fewer bursts reach a Mech; bet1's helicopter dies to as many volleys.
The owner's Q4 of stage 7: "Yes, with the original's measure." A recording
made before version 40 replays by the corner, and `MERCS_SPLASH_SPHERE=origin`
is the control (the flight reads Custom). See
[ADR 0062](decisions/0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md)
section 1.

### A unit that dies of a landing is credited to the last unit that damaged it, in both presets (D7; wave 5, to fly)

A correction, in Classic and Enhanced alike. Both builds pass the local
player as the attacker of every Mech's landing (16-bit `0x100396F0`, 8-bit
`0x10029C47`) and keep no last attacker, so a unit that fell to its death,
off a cliff, a cage or a jump, was the player's kill: his tally, his pilot's
record and his salvage (G8 found spa2's three Merc Mechs credited to the
owner). **Here** the landing is credited to the last unit whose damage
reached the Mech, else to nobody (the owner's Q5 of stage 7: "The last to
damage it, else no one seems fair to me."). The pay's kill bonus, which
counts every enemy destroyed, is unchanged. No `RULE` byte: nothing a
recording replays reads the credit. `MERCS_LANDING_CREDIT=player` is the
control. See
[ADR 0062](decisions/0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md)
section 2.

### A wreck's blast and pops are credited to the wreck's killer, in both presets (D8; wave 5, to fly)

A recovery, in Classic and Enhanced alike (no `RULE` byte). Both builds'
burn spawns a dead Mech's death blast and every pop of its wreck with
`[obj+0x13C]`, the attacker the death handler recorded, as the effect's owner
(16-bit `0x1003292E`, 8-bit `0x100247B0`), so a neighbour the blast kills
is the killer's kill, with his tally and salvage, and its own blast carries
him on through a chain. This project spawned them owned by the wreck itself,
which is nobody's tally, until D8. The owner's Q4 of stage 8: "yes, both
presets." The burn still rides the wreck by the wreck's own handle.
`MERCS_BLAST_CREDIT=wreck` is the control. See
[ADR 0069](decisions/0069-a-wreck-s-blast-to-its-killer-a-wall-s-kill-to-the-last-to-damage-it.md)
section 1.

### A Mech that dies running into a wall or a building is credited to the last unit that damaged it, in both presets (D8; wave 5, to fly)

A correction, in Classic and Enhanced alike. Both builds pass nobody (`-2`)
as the attacker of a collision with the world (16-bit `0x100351B7`, 8-bit
`0x10026CB4`), so a Mech you had shot that then died against a building at
speed was nobody's kill. **Here** it is credited to the last unit whose
damage reached it, else to nobody, as a landing is (the owner's Q5 of stage
8: "yes, for consistency with falls"). A collision with another actor still
credits that actor, as both builds do. The pay is unchanged. No `RULE` byte.
`MERCS_COLLISION_CREDIT=nobody` is the control. See
[ADR 0069](decisions/0069-a-wreck-s-blast-to-its-killer-a-wall-s-kill-to-the-last-to-damage-it.md)
section 2.

### A wreck's fire follows the wreck, and a falling flyer's burns until it lands, in both presets (V11; wave 5, to fly)

A recovery and a correction, in Classic and Enhanced alike (`RULE` version
36, a placeholder). Both builds' destroyed arm burns every update at the
object's position as it is then (16-bit `0x1003B6D3` into `0x1003292E`,
8-bit `0x1002AFBE` into `0x100247B0`), so a moving wreck takes its fire with
it; this project left every fire where the death lit it but a falling
flyer's. The owner's Q3 of stage 6: "yes, lets recover that for every
wreck." And a flyer's wreck let go to fall (ADR 0057) now holds its burn
open until it lands or comes apart, then burns its own ten seconds: his Q2,
"Yes, burn until it lands." (both builds' flyer never falls, so this is the
correction's, not a recovery). A recording made before version 36 replays
with V10's fire, and `MERCS_WRECK_BURN=at-death` is the control (the flight
reads Custom). See
[ADR 0058](decisions/0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
sections 2 and 3.

### A helicopter's rotor: the 8-bit build's blur under Classic, a spun rotor under Enhanced, never a flat disc (V11; wave 5, to fly)

Drawing only. The rotor is a disc of class 2 faces (word `0x2447`, id
`0x147`, bound to the nine-frame blur `A9HELE01`-`09`). The 8-bit build draws
it keyed with the id's current frame (its dispatcher's class 2 arm,
`0x1003D125`); the 16-bit build has no class 2 arm and draws nothing; this
client drew an opaque grey disc, neither build's picture (the owner's note
1 of stage 6, "just a grey circle"). His answer after the research: "The
rotor under classic can be the 8-bit original path. For enhanced I think we
can replace it with something new and modern." **Classic** draws the 8-bit
build's flipbook (from the 16-bit archive's frames; a correction of the
16-bit picture); **Enhanced** spins the disc about its hub at two turns a
second with a generated image of four motion-blurred blades over a faint
disc, a wreck's blades still (V12: spinning down, below). A chassis's
class 2 faces only here; the world's are V12's, below. `MERCS_ROTOR=flipbook`,
`spun` or `blur` chooses (`Presentation::rotor`, `RULE` version 36's third
byte). See
[ADR 0058](decisions/0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
section 4.

### A wreck's spun rotor spins down over five seconds under Enhanced (V12; wave 5, to fly)

Drawing only, Enhanced's spun look. Neither original build has a spun
rotor; the 8-bit build's blur keeps cycling on a wreck (its registry pass
`0x10001280` advances every identifier from the mission clock, whatever
draws it), as Classic's flipbook does here. The owner's Q6 of stage 7: "on
a wreck they should spin down from speed to standing still over several
seconds." From the update the craft is first seen destroyed, its rotor's
speed falls evenly to still over `MERCS_ROTOR_SPIN_DOWN` seconds (5), its
blur shortening through eight images to the crisp blades it then stands on;
`MERCS_ROTOR_SPIN_DOWN=0` is V11's picture (stopped at once). See
[ADR 0064](decisions/0064-the-rotor-spins-down-and-the-world-s-class-2-faces.md)
section 1.

### The world's class 2 faces drawn: bet4's and wol1's rotor craft, mcc1's and mcc2's lattice towers (V12; wave 5, to fly)

Drawing only, both presets. The 16-bit build draws no class 2 face (its
dispatcher has no arm); the 8-bit build draws each keyed with its channel's
current frame (`0x1003D125`); this client drew the world's in class 2's flat
colour, neither build's picture (the owner's Q21 of stage 7: "the spinning
helicopter blades weren't present on the rescue helicopter"; his Q8,
"Yes"). Now: the rotor discs of `S_1AHUEY` (bet4's rescue helicopter
`BET4ARE2` #1 and wol1's `WOL1ARE5` #1, both flown by path tasks) take the
flight's rotor look, Classic the 8-bit blur and Enhanced the spun blades
turning while a path task flies the craft (still where none does); the
lattice towers' faces (`*TFBSI`, word `0x24C6`, mcc1 and mcc2) show their
channel's one keyed image, this archive's `M1TWLEGS` and `UTRWLD13` where
the 8-bit archive binds `STRWLD13` (a correction of the 16-bit picture in
Classic, as the rotor is; Enhanced filters and lights them as its world). A
face whose channel binds no frame is left out, never flat. The radar, the
force fields and the moon the archive also carries are placed by no scene of
either archive and stay undrawn. `MERCS_WORLD_CLASS2=flat` is the control.
See
[ADR 0064](decisions/0064-the-rotor-spins-down-and-the-world-s-class-2-faces.md)
sections 2 and 3.

### M9: the remade sheets take the relief ground's variety; the originals stay as they were (wave 5; to fly)

Not in the original, which draws one image on its faces. Under Enhanced,
with ground detail on and the remade sheets drawn (`MERCS_WORLD_ASSETS=remade`
with their packages), the remade terrain sheets (sig2's canyon, the
lut3/lut4/lut6 valley, and each sheet the geometric rollout remakes) take
M8's variety: the variant in its map family's tone in broad patches, in
troughs and on low ground, the map's rock on the sharpest ridgelines, the
32 m turned cells against the 16 m repeat and the slow drift of brightness
and saturation, continuous with the relief ground's across their seam (the
owner's Q15 of stage 4: "only for the original hill faces and sheets that
we have (or will have) remade/enhanced, the originals remain as they
were"). The height and shape are read from the sheets' own surface. A
sheet is chosen by its package being a terrain sheet, never by its image,
so the archive's own faces and sheets and every structure dressed in a
ground image draw exactly as before. M8's levers set its strengths;
`MERCS_SHEET_VARIETY=off` is the sheets before. Classic draws no remade
materials, so it takes none (even where the world-assets lever forced on
still draws remade sheets under it, which Q28's refusal will end) and is
unchanged. See ADR 0049's M9 section.

### P9: ice has a slight sheen under Enhanced (wave 5; to fly)

Not in the original, which lights every face by one flat law and reflects
nothing. Under Enhanced, an ice material (the families table's ice,
`SPAICE1`: the floor of `spa1scn1` and the terrain of `spa2scn1` and
`spa3scn1`) takes a slight reflective sheen on its shallow layer: toward
grazing angles a share of the sky's colour at the horizon, by the Fresnel
of ice, and a soft highlight about the sun's reflection (the owner's Q11 of
stage 5: "if you'd also like to give the ice a slight reflective property,
that would be welcome too"). On the space stations the sky is black, so the
ice darkens a little toward the horizon and brightens about the key light's
reflection. Snow and every other material are untouched.
`MERCS_ICE_SHEEN=off` (the launcher's `-IceSheen off`) is the look before,
to the pixel; a number from 0 to 2 sets its strength, 1 the default. Classic
draws no remade materials and is unchanged. See ADR 0048 section 14, *Ice
its own family, and its slight sheen*.

### L9a: the geometric rollout's first half, tra1, gra4, iva3, iva5 and gra1 rebuilt as detailed ground sheets (wave 5; to fly)

Not in the original, which draws and collides with its own faces. Under
Enhanced, with the world assets lever on (`MERCS_WORLD_ASSETS=remade`), the
packages in `MERCS_WORLD_ASSETS_DIR` and the ground relief on, the ground
sheets of five more maps are drawn and collided as L8 rebuilt lut4's valley
(gullies, ridges, ledges, broken rock, hollows, carved inward on the
original's footprint and border): tra1's 25 dunes (also in tra2scn1,
tra3scn1 and tra4scn1, which place the same blocks), gra4's crags (also in
gra2scn1), iva3's and iva5's highlands and gra1's seabed rises. Every marker
and spawn stands where it stood; every face the AI or a Mech walked stays
walkable; every structure standing on a sheet stands on the original's
ground; iva's painted road and the lines where a floor crosses a sheet are
the original's. With the lever off, or the relief off, nothing changes;
Classic draws and collides with the original's sheets (W10). A recorded
flight names the sheets it collided with. The packages are on the share
(`imports/remake/world/l9a/uv-2026-10-18d/packages`), not in git. See ADR
0049's L9a section and [geometric-rollout.md](world-assets/geometric-rollout.md).

### L9b: the geometric rollout's second half, iva1, sur1 and mou1 rebuilt as detailed ground sheets (wave 5; to fly)

Not in the original, which draws and collides with its own faces. Under
Enhanced, with the world assets lever on (`MERCS_WORLD_ASSETS=remade`), the
packages in `MERCS_WORLD_ASSETS_DIR` and the ground relief on, the ground
sheets of three more maps are drawn and collided as L8 rebuilt lut4's valley
and L9a the first half (carved inward on the original's footprint and
border): iva1's three snow-wastes ridges, sur1's ten grey hills, and mou1's
mountain with the five hill blocks rec1scn1 places too (so rec1scn1 changes
with it). mou1's dish, a metal mesh in the mountain's crater, stays the
original's and stands on ground the remake does not move, as do the HPG
station and the dish's mount on the mountain. Every marker and spawn stands
where it stood; every face the AI or a Mech walked stays walkable. gra2scn1's
only sheet is the one L9a remade; spa3's ice was surveyed and is left as it
is, the owner's choice pending. With the lever off, or the relief off,
nothing changes; Classic draws and collides with the original's sheets. The
packages are on the share (`imports/remake/world/l9b/uv-2026-10-18a/packages`),
not in git. See ADR 0049's L9b section and
[geometric-rollout.md](world-assets/geometric-rollout.md).

### terrain-2: sig1's mesas and the mountains of med1, dom1, myb1 and rog1 rebuilt as detailed ground sheets (round twenty-four; to fly)

Not in the original, which draws and collides with its own faces. Under
Enhanced, with the world assets lever on, the packages in
`MERCS_WORLD_ASSETS_DIR` and the ground relief on, sig1scn1's nine red
mesas, the 16 dry mountains med1scn1, myb1scn1, dom1scn1 and rog1scn1 share
(beside the 17 terrain-1 remade for the out maps) and rog1's spire are drawn
and collided as the rollout's sheets are, carved inward on the original's
footprint and border. Every marker and spawn stands where it stood; dom1's
ATV and mobile HQ, med1's road under five of the mountains and rog1's five
ledges stand on ground the remake does not move, and stay the original's.
With the lever off, or the relief off, nothing changes; Classic draws and
collides with the original's sheets. The packages are on the share
(`imports/remake/world/terrain-2/uv-2026-11-14e/packages`), not in git. See
ADR 0049's terrain-2 section and
[geometric-rollout.md](world-assets/geometric-rollout.md), *Batch 1*.

### terrain-3: the mountains of dou1, rec2 and wou1 and the snow ridges of iva2 and iva4 rebuilt as detailed ground sheets (round twenty-four; to fly)

Not in the original, which draws and collides with its own faces. Under
Enhanced, with the world assets lever on, the packages in
`MERCS_WORLD_ASSETS_DIR` and the ground relief on, the 13 grass mountains
dou1scn1, rec2scn1 and wou1scn1 share and the three snow ridges of iva2scn1
and iva4scn1 are drawn and collided as the rollout's sheets are, carved
inward on the original's footprint and border; the marker on iva's long
ridge stands where it stood, and no structure stands on any of them. With
the lever off, or the relief off, nothing changes; Classic draws and
collides with the original's sheets. The packages are on the share
(`imports/remake/world/terrain-3/lods-2026-11-15e/packages`), not in git.
See ADR 0049's terrain-2 section, *Batch 2*, and
[geometric-rollout.md](world-assets/geometric-rollout.md), *Batch 2*.

### L10: the remade ground's 45-50 degree faces smooth, and lut4's valley under its town as the original's (wave 5; to fly)

Not in the original, which draws and collides with its own faces. Under
Enhanced, with the world assets lever on and the ground relief on, every
remade ground sheet (lut3/4/6's valley, tra1-tra4's dunes, gra4's and
gra2's crags, iva3's and iva5's highlands, gra1's seabed rises, iva1's
ridges, sur1's hills, mou1's mountain and the hills rec1 shares) is carved
as L8, L9a and L9b carved it, but a face of 45 to 50 degrees, a wall to a
Mech's feet, is carved smooth: within 3 degrees of its own slope and never
under 45, where it was broken into facets up to 90 degrees. lut4's valley
(and lut3's and lut6's) keeps the original's ground under every structure,
so the town's buildings, the scrap and the dead Mechs stand on it as they
do on the original. With the lever off or the relief off nothing changes;
Classic draws and collides with the original's sheets. The packages are on
the share (`imports/remake/world/l10/uv-2026-10-19c/packages`, one folder in
place of L8's, L9a's and L9b's), not in git. See ADR 0049's L10 section and
[geometric-rollout.md](world-assets/geometric-rollout.md).

### L10: the terrain sheets are drawn to their whole extent (wave 5; to fly)

The original culls a body whose bounding sphere lies past the mission's
`VIEW` far distance and a face whose every corner does, so on a map whose
far distance is short and unfogged (gra4scn1: 800 m, no fog) the crags
vanish whole from about 1.2 km, and on a fogged one (iva3scn1) the fogged
crests past the far distance go from the sky. Under Enhanced a terrain sheet
(node kind 5) is culled by the view's sides alone and drawn in the far
scenery's pass, with no far distance and the fog as read; every other body
kept the original's cull until L13 drew it as far too (above). Classic keeps
the original's; `MERCS_SHEET_REACH=view` keeps it under Enhanced. See ADR
0049's L10 section.

### L10: an AI actor's avoidance probe follows the ground (wave 5; to fly)

The original's avoidance probe runs level from the actor's feet, and a hit
on ground it may walk over ends the pass, so an actor climbing a walkable
slope toward a steeper face never probes the face and presses into it at
full throttle (Dead-Eye on tra3, against a dune's 47.3 degree face). Under
Enhanced (`Rules::ai_probe`, `RULE` version 37), where the
original's probe would stop on ground the actor may walk over, a second ray
along the ground underfoot (two metres up, tilted by the slope) looks for a
face too steep to walk, and the original's avoidance steers round it;
anywhere else the original's probe stands. Classic and every recording made
before it keep the original's probe; `MERCS_AI_PROBE=level` is the control.
See ADR 0048's section 17.

### R10: an AI actor steers round an obstacle at its speed (wave 5, stage 9; to fly)

The original's avoidance pass (both builds, `0x100643E1` and the 8-bit
`0x1004A330`) writes a quarter of full throttle on every refresh its
straight-ahead probe is blocked and holds it 90 ticks; turns toward the
bearing of the obstacle's position; casts its probes from the actor's
centre, so a vehicle's (halved, floored at 15 m) can be no longer than its
own collision reach; and hands the steering back to the pursuit, which turns
straight at the target behind the obstacle, as soon as the way ahead clears.
Measured on the owner's stage 8 flights: Dead-Eye on tra3 crawled and turned
back along a dune face and pressed its lip (43 s avoiding at 5.0 m/s against
11.9), bet4's SRM Carrier turned into a building and crawled 45 s along it,
and bet4's Armored Scout pressed a building 94 s unseen. Under Enhanced
(`Rules::ai_steering`, `RULE` version 50, a placeholder) the recovered pass
runs as it is with five changes round it: its probes reach the actor's own
collision radius further; a new obstacle's side is the clear diagonal (else
away from its centre); the crawl stands only where the turn at speed cannot
be made; a hand-back whose line to the goal is still blocked holds the
course; and L10's ground-following ray also runs where the level cast met
nothing. Classic and every recording made before it keep the original's;
`MERCS_AI_STEERING=recovered` is the control. See ADR 0068 (a placeholder).

### R11: Classic's AI turns to an obstacle's clear side, in both presets (wave 5, stage 10; to fly)

A correction of both builds (`Rules::obstacle_side`, `RULE` version 54, a
placeholder; the owner's Q11 of stage 9 and "clear-side turn only is
acceptable"). Both builds' side helper (16-bit `0x10064A18`, 8-bit
`0x1004A860`) takes the bearing of the blocking record's own position and
turns toward it. **Here** the recovered pass turns to the fan's 45 degree
diagonal that is clear, cast at the recovered probe's length, and with both
clear or both blocked away from the obstacle's centre, as R10's rule
chooses; its crawl, probe length, cadence and hand-back stay the original's.
Over the corpus (idle, two minutes, Classic's floor) 80 of the 83 sides it
took differ from the centre's, and box contacts fall 6,402 to 4,901 ticks,
other world contacts 5,360 to 3,982; on his tra3 flight Dead-Eye passes the
lip with no contact (21 before) and reaches Nav Alpha at 95.4 s (106.5); on
bet4 the SRM Carrier's new side takes it into a second building's corner
under the original's crawl and hand-back. `MERCS_AI_SIDE=centre` is the
control. See ADR 0080 section 2 (a placeholder).

### R11: an actor authored inside a building starts beside it, in both presets (wave 5, stage 10; to fly)

A correction (`Rules::spawn_placement`, `RULE` version 54, a placeholder;
the owner's Q10 of stage 9, "Start beside them under enhanced.", then "lets
fix it for classic too as it does sound like a bug to me"). Both
builds' placement tests no collider (16-bit `0x1002A44B`, 8-bit
`0x1001DFE0`), so an actor authored inside a building's box stands inside
it until its first step's swept query, starting inside the box, pushes it
out through the wall away from the box's centre. Five in the archive: bet4's
Armored Scout and SRM Carrier, bet2's Rebel Jenner, bet3's and bet5's Rebel
Panther (6.6 to 14.6 m inside); their orders were read first and none is
authored to wait hidden (the Panther's is a standing order that never
expires, the Jenner's a route from the start). **Here**, in both presets,
each is put before its first update at the nearest clear spot beside its
building (its faces out by the actor's radius and a metre, nearest first),
facing as authored, and G10's settle sets it on the ground there. Every
recording made before it keeps the authored start;
`MERCS_SPAWN_PLACEMENT=authored` is the control. See ADR 0080 sections 1 and
4 (a placeholder).

### R11: Classic's AI holds its course while its goal is behind the obstacle, in both presets (wave 5, stage 10; to fly)

A correction (`Rules::ai_hold`, `RULE` version 56, a placeholder; the
owner's "Lets see how classic goes with R10's 'hold the course while the
goal is blocked' as well. ideally we want to resolve most of the poor
behaviour if we can."). Both builds' avoidance pass hands the steering back
to the pursuit as soon as the way ahead clears, with the obstacle still
cached, and the pursuit turns the actor straight at its goal behind it.
**Here** the recovered pass, where the line toward the goal (held to a right
angle, no longer than the goal is far or the probe) is still blocked, holds
the course at the straight throttle until its next refresh, as Enhanced's
steering does; its crawl stays the original's. With the clear side, over the
corpus (idle, two minutes, Classic's floor) box contacts fall 6,402 to 3,879
ticks and other world contacts 5,360 to 3,844; on his flights Dead-Eye
reaches Nav Alpha at 86.1 s (106.5) with no contact, and bet4's SRM Carrier
rounds the city with no contact (35 before). bet4's Armored Scout still
presses the wall its short probe never sees; the next entry frees it.
`MERCS_AI_HOLD=handed` is the control. See ADR 0080 section 4 (a
placeholder).

### R11: a short actor's probe reaches past its size, in both presets (wave 5, stage 10; to fly)

A correction (`Rules::ai_reach`, `RULE` version 57, a placeholder; the
owner's "if it's proving to give a better result then yes"). Both builds
cast every avoidance probe from the actor's centre, halved for a vehicle and
floored at 15 m, so bet4's Armored Scout, 15 m in size, never probes past its
own front and presses the first wall it drives at square on. **Here** the
recovered pass casts a ground actor's probes its collision radius further
where that radius reaches the probe's length (nine actors in four scenes,
every one that chassis); every other actor's probe is the original's.
Measured on top of the held course: the Scout stalls 2 of 81 s against 101
of 112 over two idle minutes and 2 of 72 against 83 of 94 on his flight; no
actor the rule acts on gets worse, mcc5's Mongoose stays free (R10's probe
for every actor had pressed it into a building). `MERCS_AI_REACH=centre` is
the control. See ADR 0080 section 5 (a placeholder).

### S10: spa1scn1's white floor is not drawn, in both presets (wave 5, stage 7; to fly)

A correction of a data fault Titanium shipped. Its 16-bit `spa1plt1` authors
`PLNT +0x48 = 0`, so both builds draw the `SPAICE1` floor quad, white ice,
2 km under the space station; the 8-bit build's `spa1plt1` authors 1, as
`spa2plt1` and `spa3plt1` do in both archives, and draws none. The owner:
"It's a bug in the original so we'll fix it there too." The floor is
suppressed in both presets where the record's bytes are the shipped ones
(`mercs_app::ground::FLOOR_REPAIRS`), and the floor dressing goes with it
(a map whose floor is not drawn takes none, as spa2 and spa3 take none).
`MERCS_SPA1_FLOOR=authored` draws it as authored (the control). Drawing
only; nothing a Mech stands on moves. See ADR 0059.

### S10: the space missions are full of stars, in both presets (wave 5, stage 7; to fly)

Not in the original, whose space sky is the black fill plus, in the 16-bit
build, `TL1STARD`'s painted panels on spa1 and spa2; its authored star
points draw nothing visible. The owner: "the rest of the sky should be full
of stars, with it being the void of space", and for Classic, "both". On a
mission whose records say space (a `PLNT` gravity under half a g under a
black sky: spa1, spa2 and spa3 in both archives) a starfield at infinity
fills the whole sphere where the frame is clear, below the horizon as
above, under the original's panels where they exist. Each star is placed by
an integer hash and spread over at least a pixel with its light kept whole,
so it holds still and does not shimmer as the view turns, in the headset as
on the desktop. Classic draws it as Enhanced does; the software
rasteriser's frames draw none. `MERCS_SPACE_STARS=off` draws the black fill
alone (the control); a number scales the density, and
`MERCS_SPACE_STARS_BRIGHTNESS` the light. See ADR 0059.

### S10: spa3scn1's white fog is black, in both presets (wave 5, stage 7; to fly)

A correction by the owner's word ("Yes."): spa3 authors white fog
(#FFFFFF) under its black sky, which paled the far station to white. A
space mission's fog now takes the void's colour, black, at its authored
distances, as spa1's and spa2's already do (their records author no
colour). Under Enhanced none of the three is fogged, so only Classic's spa3
changes. `MERCS_SPACE_FOG=none` draws no fog at all; `authored` is the
original's white (the control). See ADR 0059.

### S10: the stations' ice reflects the stars under Enhanced (wave 5, stage 7; to fly)

P9's sheen on ice (above) reflected the mission's black sky on the space
stations, so it only darkened the ice toward the horizon. With the
starfield (the owner's Q12 of stage 6, "open for you to experiment with")
the ice reflects the starfield's light instead, a dim cool blue-grey
(`#141c2a`), at strength 1.5 rather than 1, so it reads as polished ice
against the void.
`MERCS_ICE_SHEEN_SKY=horizon` reflects the black sky as P9 did, a colour
`RRGGBB` any other; `MERCS_ICE_SHEEN` sets the strength as before. Classic
draws no remade materials and is unchanged. See ADR 0059.

### S11: the space missions' planets, nebulae and sun remade under Enhanced (wave 5, stage 9; to fly)

Not in the original, whose space dome (`skydom1`, `TL1STARD`, the 16-bit
build only) lays seven 128-texel panels round spa1's sky and six round
spa2's: a galaxy, a swirl of nebula, a blue planet, a brown planet with its
moon and a small violet one, an asteroid field, four moons in a nebula and a
star's flare, each 20 to 57 degrees across. The owner (stage 7's Q17):
"redo the various other celestial textures ... Keep them for classic,
replace them for enhanced." Under Enhanced each is made again at 1,024
texels over its face and drawn at infinity after the stars where the face
stood: the planets and moons as spheres keeping their colours and markings,
lit by the dome's own sun (so the moons show crescents and the blue planet
is nearly full), with an atmosphere on the blue and the violet planets; the
nebulae and haze as soft gas with a fine structure; the asteroids with sharp
outlines, partly lit again; the galaxy's specks as points; the sun as one
smooth corona with its core and rays. spa3 has no dome and is unchanged.
Classic keeps the archive's images to the pixel.
`MERCS_SPACE_BODIES=archive` draws the archive's under Enhanced (the
control); `MERCS_SPACE_BODIES_SUN=eye` lights the planets from the eye, as
the original painted them. Drawing only. See ADR 0074 (a placeholder).

**The moons and planets round since P12** (wave 5, stage 10; to fly): the
owner's Q16 of stage 9, "Round.", and on P12's question, "yes round the
planets too". Every remade body (`SPA1OBJ4`'s four moons, `SPA1OBJ3`'s
moon, the brown, violet and blue planets) is drawn round on the sky as the
player sees it from the deck. Each keeps its area on the sky, its colours,
its atmosphere and its crescent, and its centre except a moon moved in
0.48 degrees, the blue planet 0.77 and the violet 0.37, to stay whole on
their panels.
Before, the moons stood 1.19 to 1.41 times taller than wide and the
planets 1.01 to 1.11. `MERCS_SPACE_BODIES_ROUND=moons` rounds the moons
alone; `painted` draws S11's outlines. See ADR 0074's amendment.

### P10: buz1's runway is paved under Enhanced (wave 5, stage 8; to fly)

Not in the original, whose runway strips on buz1's mesa are the pale
pitted stone `BUZ1GRO3` in both builds (W13 drew them in that image under
Enhanced). Under Enhanced with the remade textures the strips are paved
concrete: slabs about 7.4 by 7.5 m with sealed joints, a tined finish,
hairline cracks, tyre rubber down the middle and the mesa's sand drifted
along the edges (the owner's Q9 of stage 7: "lets make the runway a paved
texture please"; of Classic: "Agreed, enhanced only."). The geometry is
untouched. `MERCS_RUNWAY=asphalt` paves it in asphalt instead, `own` draws
W13's stone (the control). Classic draws no remade materials and is
unchanged. See ADR 0047 decision 25 (a placeholder number).

**Asphalt by default since P11** (wave 5, stage 9; to fly): the owner's
Q18 of stage 8, "Make the runway asphalt in enhanced. It reads better and
the new '07' looks good on it." The strips are sun-faded asphalt laid in
7.4 m lanes with sealed joints, the same rubber and sand;
`MERCS_RUNWAY=concrete` draws P10's concrete, `own` W13's stone. See ADR
0047 decision 26 (a placeholder number).

### P10: the runway number '07' is redrawn sharper under Enhanced (wave 5, stage 8; to fly)

Not in the original, which paints the road line `TL1LINEB`'s `NUM07`, a
64-texel palette image the 8-bit build's libraries bind (restored in both
presets, ADR 0054), over a 33 by 61 m face in eight scenes (buz1, mcc4,
mcc7, sig1, tra1 to tra4). Under Enhanced with the remade textures it is
redrawn: clean shapes rasterised at the remade size in the original's
layout, measured from its pixels, in its colours (black road paint, a worn
brown rim) and with its cracks and chips, its clear areas clear (the
owner's Q9 of stage 7: "remake the '07' decal on the start of the runway
at higher resolution (and the same goes for any other decals/billboards in
the game, preferably)"). Its shadow follows the redrawn outline, as any
keyed face drawn in a remade material now casts by that material's alpha.
`MERCS_REMADE_DECALS=off` draws the archive's (the control). Classic is
unchanged. The other decals the census found already kept their layout in
their recipes; sol1's billboard is not yet remade. See ADR 0047 decision
25.

### P11: sol1's billboard is redrawn sharper under Enhanced (wave 5, stage 9; to fly)

Not in the original. The 8-bit build binds sol1's billboard `S_1BILLB`
(`0x1F2`) to the 32 palette images `LRANIM01`-`32`, "Death or Glory" in
red script written on letter by letter, faded from bright to dark red
across the board and wiped off again, a frame every 45 ticks; the 16-bit
build leaves it unbound, and this project restores it in both presets (ADR
0054). Under Enhanced with the remade textures each frame is redrawn
(the owner's Q22 of stage 8: "yes, with the next texture lane"): the
lettering as smooth round-ended strokes laid along the original's outline
at 1024 texels (the original's 128), each frame painting the strokes its
original paints, in its colours by column. The frames change as the
original's do, at the same period; only their sharpness differs. The
stage draws the frame (an animated world face is the stage's under the GPU
world), lit by its flat light as the original frame is under Enhanced;
Classic's full colour for the billboard (K6) is Classic's, which draws the
archive's frames. `MERCS_REMADE_DECALS=off` draws the archive's frames (the
control). Classic is unchanged. See ADR 0047 decision 26 (a placeholder
number).

**Drawn from its strokes since P12** (wave 5, stage 10; to fly): the
owner's Q4 of stage 9, "I don't want to be spending more than 50 MB of
video memory on it". The same frames are drawn by the shader from the 504
strokes they are made of, sharp at any distance. That is 124,544 bytes on
the device against P11's 170.7 MiB, and nothing is made at load. Since E7
the billboard glows (ADR 0081), and since P12 a soft halo follows its
lettering. `MERCS_BILLBOARD=frames` draws P11's frames;
`MERCS_BILLBOARD_HALO=off` drops the halo. See ADR 0082 (a placeholder).

### W15: a destroyed static is gone, and a polygon is stood on only from above, in both presets (wave 5, stage 10; to fly)

Recoveries, not departures: this project diverged from both builds and now
follows them. **A destroyed static.** Both builds' removal (`0x1005F301`,
8-bit `0x10046630`) unlinks the standing object's node from the grid
lists the swept query and the support walk and frees it; this project
marked its colliders removed for shots, splashes and the draw and still
swept a Mech against them and stood one on their tops, so mcc1's destroyed
"Fortified Wall" sections went on blocking (the owner's flight pressed one
62 times). **A polygon from above.** Both builds' support descent takes a
face only where its plane normal points up (`0x1001AED5`, 8-bit
`0x1001321D`); this project took either facing, so an actor under spa3's
overhanging cave walls was set on a wall's underside, walked out through
it and ended on the ice slab's underside under the floor (the owner's
Enhanced and Classic flights; an AI climbed to 46 m). Under
`Rules::world_collision` (`RULE` version 55, a placeholder, both columns)
both follow the original; every recording made before it keeps this
project's earlier rule, and `MERCS_WORLD_COLLISION=before` is the control.
A destroyed static's destroyed form still collides as its own geometry
does. See ADR 0079 (a placeholder).

### L11: the space station's ice rebuilt as a detailed ground, spa1, spa2 and spa3 (wave 5, stage 10; to fly)

Not in the original, which draws and collides with its own faces. Under
Enhanced, with the world assets lever on (`MERCS_WORLD_ASSETS=remade`), the
packages in `MERCS_WORLD_ASSETS_DIR` and the ground relief rule on, the
station's ice is drawn and collided as L8 rebuilt lut4's valley (carved
inward on the original's footprint and border): the deck the station
stands on in spa1 and spa2 and over spa3's cave, its crags and plate, and
spa3's cave itself, its walls and roof and the ramps of its floor. The
cave's flat floor, the deck under every crag's foot and under the station's
buildings, and every marker and spawn on the deck stand where they stood;
every remade face of the cave's walls and roof faces as its original face
does, so W15's rule holds over it (nobody stands on a wall's underside or
passes through a wall). The darker ice and the variety show on it. With the
lever off, or the relief off, nothing changes; Classic draws and collides
with the original's ice. Where one block's edge rests on another's surface
(the cave walls' foot on the floor's ramps, the ramps' sides on the walls),
the surface under it keeps the original's, so the blocks meet as the
original's do (L11b: L11's first packages left two such seams open by up
to 1.57 m near spa3's start). The packages are on the share
(`imports/remake/world/l11/lods-2026-10-25b/packages`, with level-of-detail
sidecars; L11's first, `lods-2026-10-22c`, kept), not in git. See ADR
0049's L11 section (a placeholder) and
[geometric-rollout.md](world-assets/geometric-rollout.md).

### G13: a mission record that bound nothing is answered on its first evaluation, in both presets (wave 5, stage 11; to fly)

A recovery, not a departure: this project diverged from both builds and now
follows them. Both builds' objective evaluator (`0x1004154A`, 8-bit
`0x1002F230`) starts its target flag at 1 and loops over the record's bound
count, which only the registrar raises; with nothing bound no loop runs, so
the record succeeds on its first evaluation, and a protect, whose "every
target destroyed" flag also starts at 1, fails. This project kept such a
record pending for good. spa3scn1's record 2 (`spa3ens2`) and bet3scn1's
record 5 (`bet3ens3`) name resources that place no actor, and the
shown objective each mission's end waits on is granted only once they and
the real kills have succeeded, so neither mission ended with its hostiles
dead (the owner's stage 10 flights). The census: 406 such records in 58
scenes, 370 of them in the random-mission templates (`mis*`, whose keys a
random contract's generated resources supply), 36 in 18 campaign scenes, of
which 13 move in the first 20,000 ticks: mcc1's groups 4 and 5 and bet3's
group 6 take their next order at once, sig2's groups 3 and 4 too (group 3
fields no actor and group 4's Phantom stays held: his sig2 flights match
every checkpoint), mcc7's two optional protects fail at once under both
builds' rule, and the rest are optional records of the player's that
succeed. Under `Rules::unbound_targets` (`RULE` version 61, a placeholder
appended after D9's 59 and R12's 60, 58 appending nothing; both columns
`Corrected`) every one follows the original **but a protect
that guards nothing, which waits as one with nothing lost (a correction,
the owner's), and mcc7's two protects, bound to the POW camp's three
barracks as the 8-bit archive binds them** (`unbound_targets::REBINDS`); every recording made before it keeps
this project's earlier rule; `MERCS_UNBOUND_TARGETS=recovered` is both
builds' and `pending` the rule before. See ADR 0084 (a placeholder).

### G14: mcc7's POW Barracks record shown when it fails, both presets; the census of records deciding at once (wave 5, stage 11; to fly)

A correction above both builds, which never show a hidden record when it
fails (the announcer `0x10040FBE`, 8-bit `0x1002EDB0`, posts no words for
it and still plays its sound; the objective list `0x1006842B` and the
result writer `0x100424DD` skip it; nothing but the loader and the
visibility control writes `+0x74`). mcc7scn1's optional "Do not destroy POW
Barracks" (group 0, record 15) is authored hidden and nothing shows it: the
owner's "we'll keep it hidden until failed". `mercs_sim::hidden_failures`
names it (`REVEALS`) to `MissionState::shown_on_failure`, and the pass it
fails it is shown, failed. A lever, `MERCS_HIDDEN_FAILURES=authored`, and
no `RULE` byte: visibility is in no checkpoint and nothing stepped reads
it, so no recording moves. mcc7's briefing names no lose condition for the
barracks (mcc4's asks that the prisoners "get away safely"). The census of
every record that decides on its first evaluation (`mercs_app::
objective_census`, every campaign scene in both presets and 25 random
contracts) changes nothing; its five classes wait for the owner. See ADR
0088 (a placeholder).

**The follow-up, at the owner's word**: two bindings corrected, both
presets (`unbound_targets::CORRECTIONS`, `MERCS_BINDING_CORRECTIONS=authored`
the control, no `RULE`: the owner's mcc4 flights replay unchanged).
dom1scn1's hidden discover of the Leader (record 18), which both builds'
registrar leaves unbound (the Leader's spawn authors `0x6`, the record asks
`0x8`) and so succeed at the first pass with its line spoken, is bound to
him and succeeds when he is inspected; mcc4scn1's "Do not destroy POW
Barracks" (records 3 and 15), which the 16-bit archive binds to all 32 of
the camp's buildings, is narrowed to the three barracks the 8-bit archive
binds.

### M10: under Enhanced a mission's track may roll into another, by the owner's pairing list, shipped empty (wave 5, stage 13; to fly)

**The original** plays one CD track a mission and, at its end, the same
track again (ADR 0053). **Here**, under Enhanced's seamless loop, a remade
track that plays to its end rolls on into a track the owner's pairing list
allows to follow it, chosen at random among them by the music's own
generator (never the simulation's stream), and the follower chains on by
its own line; a track with no line loops as before. The list,
`pairing.txt` beside the remade soundtrack, **ships empty, so nothing
changes until he fills it**; a malformed or missing list is empty and
says so on the log. Classic's disc loop never rolls. Sound only: no
recording, checkpoint or frame moves, and no `RULE` byte. See ADR 0030's
amendment, *The roll into a second track*.

**Back to the original's rule:** `MERCS_MUSIC_ROLL=off`, or the list left
empty, or the Classic preset.

### Item 11: under Enhanced, water cools a Mech, and a hot veteran or elite AI walks to it (2026-10-26; to fly)

**The original** cools a Mech by its sinks alone, doubled in shutdown, the
same on every map (`docs/behavior/heat.md`, *Cooling is not
environment-dependent*), and has no water. **Here**, on ground recipe 7
cuts (a river and its lakes on `bet1scn1`, ADR 0103), a Mech's dissipation
rises by up to 60% with the water over its feet (full at 2 m), on top of
shutdown's doubling; and an AI Mech of skill 1 or 2 past the caution band,
not pressed by a target within 300 m, walks to the nearest water within
300 m and stands in it until it is under 40. The recovered heat update and
the AI's own input, state and targets are untouched: the cooling is a heat
input of its own, the AI's way a leg overlay after the wreck clearance. No
`RULE` byte: there is no water but on recipe 7, and recordings pin their
recipe.

**Back to the original's rule:** the Classic preset (no relief), or
`-ReliefRecipe 6` (no river).

**Seen, not a rule** (ADR 0218, 2026-11-25): a Mech cooling in the water
steams from the waterline round its legs, from 40 heat to its thickest at
the overheat threshold, by the share of its cooling the water gives it;
the player's own more thinly. It changes no heat. `MERCS_WATER_STEAM=off`
draws none.

### ADR 0124: a jump leaves a rising slope, in both presets (2026-11-02; to fly)

**The original** snaps a Mech whose step lands below the ground back onto
it and zeroes its vertical velocity on every such update, whatever the
velocity and whether or not the jets burn (both builds,
`docs/behavior/mech-movement.md`, *A jump off a rising slope*). A Mech
walking up a slope is below the ground under its step every update, so its
jets' climb is zeroed as fast as it builds: at the original's frame of about
2.5 ticks a walk leaves only a grade of a degree or two, and at this
project's one tick none. **Here** (`mercs_sim::jump_lift`, `JumpLift::Climb`),
while the jets push the Mech up (straight up, no direction held) the snap
still puts its feet on the surface but keeps the climb, so the Mech leaves
the slope on the first update its climb outpaces the ground's rise: the
Catapult at a walk up 5, 10, 20 and 30 degrees on tick 4, 7, 15 and 23 of
the burn, at a run on 7, 14, 30 and 50. A walk without jets, a skate, a jump
standing, on flat ground, down or across a slope, and every landing are the
original's tick for tick.

**Back to the original's rule:** every recording made before `RULE` version
89 replays with it (`JumpLift::Recovered` on `MissionRuntime::jump_lift`);
no lever sets it in a new game (see the ADR).

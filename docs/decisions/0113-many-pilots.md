# ADR 0113: Many pilots: a map's starts, friend and foe between groups, and the per-pilot laws

- Status: **Accepted**, 2026-10-31, as the multiplayer plan's phase 2
  (project notes, *Phase 2: many pilots*),
  under [ADR 0107](0107-multiplayer-is-planned.md) and beside
  [ADR 0111](0111-the-simulations-session.md). Built on the multiplayer
  night by the `pilots` lane. No `RULE` version: nothing here reaches a
  single-player flight.
- Related: [the phase 2 census](../multiplayer/phase-2-census.md) (its
  decisions D1 to D15 are the questions answered here),
  [netmech.md](../behavior/netmech.md) (the original's MercNet).

## Context

Phase 2 seats several pilots in one `MissionRuntime` (`pilots: Vec<Pilot>`,
census commits 1 to 6). Single player is one pilot and must not move. What
the first six commits left open:

- **A MercNet map has no spawns.** Its scene's groups are empty; every Mech
  comes from the star files the shell writes at launch.
- **Friend and foe are absolute.** Each actor carries its group's `STAR`
  allegiance, 0 the player's side. The original rewrote the group table
  **per machine** around its local player (`0x100739F9`); a server has no
  local player.
- **The laws that ask "the player?"** answer for pilot 0 alone: the AI's
  `PlayerActor` and player-force selectors, the reticle latch's clearing,
  kill credit.

## Decision

### 1. A map's starts, and the star files written for its pilots

Read from the bytes of the thirteen maps and of the random generator's
leftovers beside `MW2.PRJ` (netmech.md, *Starts and star files*): group
`g`'s mission table binds its start file `<id>st<g>1`, one marker of group
`g`, as objective zero, so the ordinary group placement stands the group
there; the scene includes `en<gg>star` for every group. So seating a pilot
is writing his group's star file: `mercs_assets::mwm::star_files(seats)`
writes the 152-byte form (`REV` `1.22`, an empty `DTBL`, one `GPS` per
Mech) and `MercNetMap::seat` lays the map and the star files beneath the
archive, as the original finds a map's members after the archive and a
loose include last. `mercs_session::net_game::assemble_map(bytes,
settings, map, seats)` assembles the match, one pilot per seat, pilot `p`
the `p`-th record in star-file order.

- **Every pilot's record has role 0**, selecting his group as the
  player's: the original reads a player's group from his star file's
  role-0 record (`0x100732E9`), and on a server every pilot is a player.
- **The chassis is named** (`+0x08`/`+0x0A` are `-1`) where the
  generator's leftovers number it; this project resolves a spawn's chassis
  by name. Otherwise our file for `userstar`'s seat is `userstar`'s bytes
  (an archive test).
- On a team map a squad is a group and its star file holds the squad
  (*inferred*; the shell's writer is not read).

### 2. Friend and foe between groups (D1)

`World::relations: Option<GroupRelations>`, a table of relations
`[observer group][candidate group]` over the sixteen groups. **`None` is
single player**: every reader takes the actor's own authored allegiance,
as before. A net game's assembly fills it; on a MercNet map
(`assemble_map`) with `GroupRelations::every_group_hostile()`, a group
friendly to itself and hostile to every other, which is what `0x100739F9`
leaves on each machine (every map authors every group hostile, so the
rewrite's work is the own group's friendliness).

`World::allegiance_seen_by(observer_group, actor)` and
`MissionRuntime::relation_to(p, slot)` answer "this actor, as pilot `p`
sees it". The readers that ask with a pilot as the observer ask it:

| Reader | Asks |
| --- | --- |
| `World::validate_cursor` (every target key, `player_accepts`) | the candidate as the observer's group sees it |
| `mark_player_attack`, `mark_player_hit` | the partner, the observed and the struck as pilot `p` sees them |
| `player_aimed_at` | an actor under pilot `p`'s reticle, an AI actor's or another pilot's, not of his group |
| `allegiance_of(p, struck)`: `announce_kill`, the career's `handoff_kills` | as pilot 0 sees it (the messages are one stream, D6; the career is pilot 0's) |
| `allegiance_of(p, struck)`: `confirmed_kills` | as each pilot sees it (section 5) |
| app `hud.rs` (tracking line, target readout, radar) | as pilot 0, the app's view, sees it |

Not changed: a static's side (by team identity, `0x1002A7DC`; whether the
rewrite reaches it is not measured, and no MercNet static fights), and
`Standing::of` at spawn (no MercNet map spawns an AI actor).


### 3. The AI's player and player force (D2, D3)

**`PlayerActor` (`0x2200`) names the greater threat**, else the nearest
live pilot or bot, to the asking actor in a net game
(`World::multiplayer`), under both presets (the owner's rule of
2026-11-01, `World::player_of`, `crate::player_threat`). In the original
each machine's AI named its own local player, so no single answer is
faithful; the census recommended the nearest, and the owner asked for
the greater threat first.

- **The candidates** are the pilots (actors marked the player) and the
  bots (section 10, their world slots written into
  `PlayerThreats::bots` before the AI runs each step), never another AI
  Mech and never the asker itself; a candidate stands while its flags
  carry neither destruction bit.
- **The record.** Every blow the damage dispatcher applies to an AI
  actor with an attacker (`MissionRuntime::deliver`, the blows that set
  `last_damaged_by`) is kept for it when the attacker's shot source is a
  pilot's (`pilot_of_source`, section 5) or a bot's own handle: the tick,
  the candidate's slot, the damage. Another AI Mech's blow and the
  actor's own are not kept.
- **The greater threat**: at the start of each step's AI pass
  (`World::refresh_player_threats`), the blows older than **1,820 ticks
  (10 s)** let go, and the live candidate whose kept blows add up to the
  most damage is chosen, the lower slot on a tie.
- **The hold**: a choice is kept **546 ticks (3 s)** from when it was
  made before another may replace it; a held candidate who dies lets go
  at once.
- **The fallback**, with no candidate's blow in the window: the nearest
  live pilot or bot by slant distance, the lower slot on a tie
  (`World::nearest_live_player`), unheld, as before the rule.

Everything is kept in vectors in slot and arrival order and counted in
ticks, so a run of the same inputs chooses the same. Single player keeps
no record and names the first player (`World::player_slot`). The tests:
`player_threat::tests::the_greater_threat_is_held_and_the_window_lets_it_go`,
`world::tests::a_net_games_player_may_be_a_bot_and_never_another_ai_mech`,
and in `mission_runtime::tests`
`every_pilot_or_bot_who_hurt_an_ai_actor_is_its_player`,
`a_choice_is_held_three_seconds_against_every_fresh_attacker`,
`an_old_attacker_lets_go_after_ten_seconds_for_the_nearest`,
`single_players_ai_names_the_first_player_whoever_hurt_it` and
`a_net_games_ai_players_are_the_same_run_twice`.

**The player force (`0x4200`)** is every pilot's group: the assembly marks
each pilot's group's actors `group_leader_is_player` (phase 2's commit 6),
and `classic_is_player_force_candidate` is not edited. Its multiplayer
widening to allegiance zero reads the **authored** side: on a MercNet map
every group is authored hostile, so it adds nothing a pilot's group does
not already hold, and on a co-operative game over a campaign scene the
authored player side is the pilots'. The AI's own hostility (its `Caller`
and the hostile selector) also stays on the authored sides: a MercNet map
spawns no AI actor, and how a bot sees the groups is the AI pilot's (D11).

`net_game::assemble_map` sets `World::multiplayer` with the relations; a
net game over a campaign scene sets both too (section 6).

### 4. The reticle latch (D4)

Each pilot's latch (`reticle_node`) is **cleared by every other shooter's
miss**: an AI actor's miss clears every pilot's (as any caster's miss
clears the local player's, `0x1006DD2A`), and a pilot's shot casts his aim
ray once more as the other machines' projectile creators would for a
remote player's fire, its miss clearing every other pilot's latch and not
his own (his per-tick cast keeps his). The aim ray names a pilot's actor
as it names an AI actor's, so one pilot's latch can hold another. A
static's destruction lets go of every pilot's latch. With one pilot there
is no other to clear, and the extra cast is not made.

### 5. Kill credit (D9)

`confirmed_kills` is **each pilot's**: a death whose attacker is pilot
`p`'s shot source and whose victim is hostile to `p` (as `p` sees it, D1)
is `p`'s kill. Every pilot's lock, latch and stand-in attack let go of the
dead. The career's `handoff_kills` stay pilot 0's. Under the
`LandingCredit::Player` lever (off by default) a pilot's landing is
credited to the landing pilot himself, the faithful reading of "the local
player"; an AI actor's landing stays pilot 0's.

### 6. A net game over a campaign scene

`net_game::assemble_pilots` (and `assemble`, its one-pilot case), which
seats pilots at a campaign scene's first Mech spawns, sets
`World::multiplayer` and fills `World::relations` with
`GroupRelations::of_authored_sides(World::authored_sides())`: each group
sees another **from its own authored `STAR` side**. A group is friendly to
itself and to every group authored on its side, a neutral group is neutral
to it, the other side is hostile, and a group whose side the `STAR` reader
could not name is seen as having none (as single player sees its actors).

- **A pilot on the player's side sees what single player shows**: every
  actor's relation is its authored allegiance. The phase-1 test that a
  one-pilot net game on bet1scn1 is its single-player flight still holds.
- **A pilot seated in an opposing group sees the sides the other way
  round**. bet1scn1's four seats are groups 0, 4, 5 and 5 (pilot 1 is
  group 4, opposing), lut1scn1's eight are groups 0 to 6, five pilots
  opposing; so the server's two-pilot match on bet1scn1 is a fight.
- **Not MercNet's rewrite.** `0x100739F9` makes every group but one's own
  hostile; on a campaign scene that would turn the player's allied groups
  (escorts, defenders) into targets, which the co-operative career cannot
  want, and the original never ran MercNet on a campaign scene. On a
  MercNet map every group is authored hostile, so the authored rule would
  make every group friendly to every other there; such a map keeps
  `every_group_hostile` (section 2). The choice is the owner's
  (`questions.md`, pilots4); this is the recommendation.

The tests: `world::tests::a_campaign_scenes_relations_are_each_groups_authored_side`
(every observer group against every actor) and the archive test
`net_game::tests::a_net_game_over_a_campaign_scene_sees_each_pilots_side`
(every pilot against every actor on bet1scn1 and lut1scn1).

### 7. A pilot's death, and the match's end (D5)

**Single player is unchanged**: pilot 0's player-only pass
(`0x1003B7DD`) latches the mission on his death or, after the five-second
hold, his ejection, and the sequencer ends it two seconds later.

**In a net game** (`World::multiplayer`) **every pilot has the pass, and it
latches him, not the match** (`mission_end::PilotEnd`, the pass's own
state split out of `MissionEnd` as `PlayerEnd`): his death puts him down
at once with the death's view mode, his ejection after its hold; the
exiting banner goes up and, after the networked timer (`0x100264D3`,
`0x43E` ticks, six seconds), the viewpoint banner, and he **watches**.
Each pilot's fate (dead or ejected), his auto-eject, his "Ejecting" line,
his attack marks and whether his Mech is a scatterable wreck are his own
(`pilot_fate_of(p)`, `ejected_of(p)`, `end_view_mode_of(p)`,
`pilot_end(p)`). The banners and lines go to his own bar and lines
(section 9).

**The match ends by its objectives or its host**: the objective latch as
before (the player's group's star, D12), or `MissionRuntime::end_match()`
(`EndReason::Host`). One pilot's death never ends it.

**Regeneration** (the host's option, `MW2NET.CFG`'s flag bit 0 into the
record's `+8`): `mercs_sim::match_options::MatchOptions { regeneration }`,
the match's in `MissionRuntime::match_options` (single player's default:
off), carried by `MatchSettings::options` (encoded after the launch as
the shell's flag byte, so a launch's bytes alone decode with single
player's). A watching pilot under it is offered element 20's phase 2 line
(`REGENERATE_LINE`), and his `SPACEBAR` (`request_regeneration(p)`,
`SimInput::Regenerate`) seats him again at his next pass: **the pilot as
he was seated**, kept at his first pass in a net game, so his Mech is whole
at his start and starts up as a spawned Mech does, with his kills, his
view, his chain fire and his weapons' fire groups kept (a rebuilt Mech
keeps its weapon record's `+0xC`, `0x1003086E`, and skips the weapon-group
reset, `0x1003BD55`). His actor takes the spawn's flag reset (the
destruction bits go, the powered-down mark comes, `0x10051FD6`), his
death is forgotten (`killed_by`) and his wreck's burn stays where he fell.
Without the option a watching pilot stays down; the original's watcher
cycles the others' callsigns, which is the client's camera.

Not done: **a respawn resets the group's objectives** (`0x1005200A`), one
of the objectives' network twins (census 3.2); "at a start" is the
pilot's own start (where he was seated), the original's respawn position
is not read.

The tests: `mission_end::tests::a_pilots_own_ending_watches_after_the_networked_timer`,
`the_host_ends_the_match`, `mission_runtime::tests::every_pilots_death_downs_him_and_the_match_runs_on`
(every pilot in turn, and single player's control) and
`every_pilot_regenerates_at_his_start_under_the_matchs_option`; the archive
test `net_game::tests::on_sandbox_a_dead_pilot_watches_or_regenerates_and_the_match_runs_on`
(each of eight pilots on FRE2, with and without the option).

### 8. The radar shows the other pilots (D6, its first part)

The app's radar (`mercs_app::hud::contacts`, pilot 0's view) walks **every
actor but the local one**, as the team radar does (`0x1004FF5A`): the AI
actors, then every other pilot, each drawn when its flags carry `0x1400`
and none of `0x800`, `0x4000` or `0x16` and its Mech stands, by the
relation pilot 0 sees (D1). So on a MercNet map every other pilot shows
as an enemy (a squadmate as a friend on a team map), with no sensor test,
and a pilot gone silent (`0x4000`) or dead drops off. Single player has no
other pilot, so its radar is unchanged; the AI actors come first and the
pilots after, where the original walks the actor table in slot order,
which differs only past the radar's contact cap on a campaign scene. The
radar option (`+9`) is not yet read (census 3.2).

D6's other half, each pilot's sounds, lines and bar, is section 9.

The test: `net_game::tests::on_sandbox_pilot_zeros_radar_shows_the_other_pilots`.

### 9. Each pilot is told his own (D6, its second part)

The original's presentation is one machine's: its computer speaks to its
own player, its cues are its own Mech's, and every sound in the world is
placed against its own camera. On one server **each pilot has his own
lists**: the sounds asked for him, the lines spoken to him, the
computer's messages, his message bar and his speech option
(`mercs_sim::mission_runtime::Presented`, `Pilot::presented`), and his
part of the step's report (`PilotReport`, `Pilot::report`: his shots, his
heat shutdown, his collision damage, his hard landing). **Pilot 0's are the
runtime's own fields** (`sounds`, `spoken`, `messages`, `message_bar`,
`speech`, and `StepReport`'s `fired`, `shut_down`, `collision_damage`,
`player_landing`), which single player and the client, whose local pilot
is pilot 0, read as before; `sounds_of(p)`, `spoken_of(p)`,
`messages_of(p)` and `message_bar_of(p)` answer for any pilot. Nothing of
it is simulation state, and a server may leave the lists undrained (they
are cleared at each step's head, as pilot 0's are).

Who hears what:

- **His own cues** go to him alone, placed against his own listener (his
  Mech's position and torso heading) and halved by his own cockpit view:
  his computer lines (heat, shutdown, power, autopilot, weapon groups,
  inspection, jettison, ejection, criticals, the reactor), his panned
  pass cues (the lock and dwell tones, the lifecycle, the breach, the
  critical), his torso servo, jump jets and fuel warning, his collision
  thump, his marker reached, his start-up, his ammunition's explosion,
  and the enemy's missile lock on him (`0x10005C42`, by the pilot whose
  shot source is the actor's target). The controls and the jump jets are
  each machine's own Mech's (census 3.2), so another pilot does not hear
  them.
- **A sound in the world** is heard by every pilot from where he stands:
  every shot (an AI actor's, and another pilot's, placed at the muzzle;
  a pilot's own in the cockpit is the firing path's unplaced request),
  the crash, landings and shutdowns of every Mech, the effects' sounds
  (spawned and the pool's own), the scatter, and an AI actor's start-up,
  by each pilot's relation to it (D1) and his own reactor.
- **The kill announcement** (`0x1003633E`) goes to every pilot who sees the
  victim as an enemy, by his own relation; *Enemy power-up detected* to
  every pilot who sees the actor as an enemy, while his own reactor is up;
  the NARC lines to the pilot who fired the beacon, else the pilot it
  struck.
- **The mission's announcements** (an objective or a star of the player's
  group) are spoken to pilot 0 and every pilot of his group, as each
  machine announces its own player's group (D12 keeps one mission group).
  The mission's (a net game's match's) end banner goes on every pilot's
  bar, the voice flush clears every pilot's bar, and every bar steps.
- The lance's reports stay pilot 0's, its commander's (D7).
- The deaths of section 7: his banners on his own bar, his *Ejecting*
  line to him.

**Every pilot is the local player of his own cockpit**: a blow on any
pilot fills his own hits, breach latch, palette dip and HUD element
damage. The HUD element damage (`0x10017BD1`) draws `random_mod(10)` for
each of the thirty-four elements, which the original took for its local
player alone from its own machine's stream; a net game's pilot takes them
from the one stream, in slot order, so a net game's draws are not the
original's (none can be). Single player's one pilot draws as before.

**Single player is unchanged**: with one pilot every request lands where it
did, against the same listener and halving, in the same order.

The tests: `mission_runtime::tests::every_pilots_lines_and_bar_are_his_and_every_pilot_hears_the_world`
(each pilot's shutdown line and start-up bar his alone, the shutdown's
sound heard by every pilot placed from where he stands, a pilot's speech
option), `every_pilots_shots_are_his_and_every_other_pilot_hears_them`
(his shot count his, the step's pilot 0's, his own shot the cockpit's
and another's placed) and `every_pilots_death_reaches_his_bar_and_his_enemies`.

### 10. Bots in empty seats (D11)

**A bot is an AI actor standing in a pilot's seat** (the census's
recommendation): every AI law is already its own. A host fills a match's
empty seats with `mercs_session::net_game::assemble_match(bytes, settings,
map, seats, bots)`, `bots` the seat indices that are a bot's; the seats'
star files are written as before, and the assembly
(`mercs_assets::mission_runtime::assemble_seats`, each seat an
`Occupant::Pilot` or `Occupant::Bot`) seats each pilot's spawn as a pilot
and leaves each bot's an AI actor, of its seat's group and Mech, standing
at its seat's start. The bots are `MissionRuntime::bots` (`Bot { ai,
confirmed_kills }`), in seat order.

- **It scores as a pilot** (D9's rule): its own shots' deaths of what its
  group sees as hostile are its `confirmed_kills`; a pilot who destroys a
  bot has his kill.
- **The radar shows it** as every actor is shown (section 8): by the flag
  rule and the relation the viewing pilot sees, so on a MercNet map an
  enemy.
- **It fights.** A MercNet map's groups have no mission record of their own
  (every group's star is a bootstrap and a timed order), and the spawn's
  default rules (`DEFLT`) shut an idle actor down at its first update
  (state 11), which nothing then wakes. So a bot takes its seat
  (`MissionRuntime::seat_bot`) as a *destroy* record's change would leave it
  (the destroy profile in the order slot, `idle` for its group's leader,
  engaging at will whatever its group), and **this project's bot work**
  (`step_bot_work`, before the groups' orders each step) sends every bot not
  engaged at the nearest live Mech its group sees as hostile, a pilot or
  another bot, in `target`, its standing order bits cleared as *Engage at
  Will* clears them, so leaving state 11 wakes it. The original has no bots;
  this is a departure, reached only with a bot seated.
- **Every AI observer of a net game stands on its own side** (D1, its AI
  half): the AI's view (`ActorView`) now sees each candidate by its own
  group's relation and itself as friendly (`World::caller_allegiance`), so
  the hostile walk (`0x4201`) finds every other group's actors on a MercNet
  map, where every group is authored hostile and the absolute sides found
  nobody. Under a campaign scene's relations the answers are the authored
  sides' as before; single player (no relations) reads the authored
  allegiance as it did. The player-force walk (`0x4200`) reads the same
  relation, and no shipped rule declares it.

The tests: `world::tests::every_observer_of_a_net_game_finds_every_other_groups_actors_hostile`
(every observer of a MercNet world and of a campaign scene's, and single
player's control), `mission_runtime::tests::every_bot_scores_as_a_pilot`
(each of two bots' kills its own, a friend no kill, a pilot's kill of a
bot), and the archive test
`net_game::tests::two_bots_and_two_pilots_fly_the_same_match_twice`
(Sandbox, seats 1 and 3 bots: each at its seat's start, on pilot 0's radar,
firing; sixty seconds twice to the same hash at every checkpoint).

Not done: a bot regenerates under the match's option (D5 is a pilot's), it
reads no skill from the host (its spawn record's AI halfwords are zero, the
defaults), and a team map's bot in a pilot's group is still his lancemate
for the lance's laws (D7).

### 11. The match's options (the census's 3.2, its first branch)

**`MatchOptions` carries the whole record the shell writes to
`MW2NET.CFG`** (netmech.md, *Where the options go*): the six bits of the
flag byte and the three words, each defaulting to what single player's
loader leaves (`0x10024D68`): splash, collision damage, the radar and heat
tracking on, regeneration and unlimited ammunition off, no team game, the
planet's time of day, gravity and temperature. So a runtime on the default
record runs every law as single player does, and only a net game's session
hands it anything else (`MissionRuntime::set_match_options`, called once
after assembly by `net_game::assemble_pilots` and `assemble_on`'s callers).
The match's settings carry the record as five bytes before their tag
(`MatchOptions::to_bytes`: the flag byte, the team byte, the time `0xFF`,
gravity `0` and temperature `0x80` for the planet's).

| Option | Read here by |
| --- | --- |
| regeneration `+8` | section 7 |
| unlimited ammunition `+0` | every pilot's round-taking: `MechState::unlimited_ammunition`, set on every pilot before each step, makes a slot's supply the energy weapon's (`0x1006C5D4`: the routine skips the local Mech, and an empty bin no longer stops it). An AI actor, a bot's included, spends as ever |
| heat tracking `+4` | every pilot's heat update: `MechState::heat_held` holds his heat at zero after the update (`0x10035A9B`); AI actors heat as ever |
| splash `+2` | the effect pool's sweep (`EffectPool::set_splash_bypass`, set each step): clear, only the effects 22 and 35 splash (`0x10012953`), the parts they fling with them |
| collision damage `+3` | a contact's impact on a Mech, an actor collision's and a landing's (`0x100354AF`, "no damage from collisions or falls"): clear, none is delivered; the push and the sounds stay |
| radar `+9` | the app's HUD (`mercs_app::hud::radar_runs`): in a net game with it clear the radar's mode is 0, no contacts and no nav points (`0x10016F32` to `0x10017B6A`) |
| team game `+0xA` | the score's leader (section 15) |
| gravity `+0xF` | `set_match_options` puts the option's gravity (`MatchOptions::gravity_of`, the planet record's arithmetic over the byte shifted left twelve bits, `0x10070F2F`) on the runtime, every Mech and the effect pool's movers, in place of the planet's |
| time of day `+0xB` | carried, `MatchOptions::start_hour` (05:00, 07:00, 17:00, 19:00, `0x1001F546`); nothing in this project runs the day clock the planet's `INIT` stage starts, so nothing reads it yet |
| temperature `+0x13` | carried; in the original it replaces the planet's `[0x10090160]`, which no law here reads: the one spawn reader, the player's heat band, reads the module's own 25 because every scene's `PLNT` follows its `GPS` records (ADR 0061), and the cold and hot bands' factors are not read |

The per-machine authority (netmech.md: "only the local Mech") is read as
every pilot's: the server runs every pilot's Mech, so each option that the
original applies to the local player applies to every pilot and to no AI
actor; the options the original applies to everyone (splash, collision
damage, gravity) apply to everyone. The weight limit is the shell's alone
and never reaches a simulation.

The tests: `match_options::tests` (every option round-trips through its
bytes, single player's record, the gravity's arithmetic and the start
hours), `mission_runtime::tests::every_pilots_rounds_and_heat_follow_the_matchs_options`,
`every_pilots_landing_follows_the_matchs_collision_option`,
`every_pilots_splash_follows_the_matchs_option` and
`every_pilots_gravity_is_the_matchs_option` (each walks every pilot under
single player's record and the option's), and the archive test
`net_game::tests::on_sandbox_pilot_zeros_radar_shows_the_other_pilots`
(the radar option off: no radar; single player's always runs).

### 12. A pilot gone silent (the silent-player bit's writer)

**`MissionRuntime::set_pilot_silent(p, silent)`** is the writer the bits
had none of: it sets `0x800 | 0x4000` on pilot `p`'s world actor, as the
original's receive loop does after 910 clock units without a packet from a
remote player (`0x10020D25`), and clears them, as a packet's arrival does
(`0x100209D6`). It writes only in a net game (`World::multiplayer`) and only
for a placed pilot; `pilot_silent(p)` reads it. The readers stay as they
were: the radar's flag rule (`0x4816`) drops him, the viewpoint keys pass
him, the actor reset clears `0x4000` (`ACTOR_RESET_PRESERVE`), and now the
collision skip the census named is wired: `step_collisions` lays the third
skip, `+0x14 & 0x4000`, on a silent pilot's entry (`collidable` false), so
he neither meets nor is met, and in single player, where nothing writes the
bit, every entry is as before.

Nothing called the writer at first: since 2026-11-02 the server sets it
when a pilot's connection has been quiet for 910 ticks and clears it at his
next input (ADR 0114, *Joining and leaving, second half*); the 910 units
are now measured as ticks of the original's 182 Hz network clock
([netmech.md](../behavior/netmech.md)). The test
`mission_runtime::tests::every_pilot_gone_silent_carries_the_bits_and_is_passed_through`
walks every pilot (silenced, passed through by another pilot standing
inside him, heard again and met), and single player writes nothing.

### 13. The objectives' network twins

netmech.md lists four network branches in the objectives and the mission's
end:

- **The proximity predicate's twin needs no group leader** (`0x10040CA3`,
  `0x10041960`, `0x10041A0F`). In a net game the mission update asks each
  star's questions from each of its group's pilots still standing
  (`objectives::twin_outcome`): satisfied when one satisfies it, violated
  when every one violates it, pending otherwise. A group with no pilot (a
  campaign scene's AI group) asks its anchor as before, and single player
  is unchanged. That the twin measures from the pilots rather than some
  other point is this project's reading (the twin is not traced; owner
  question pilots4 7).
- **A dead group leader does not fail the group** (`0x100420CA`). This
  project has no single-player rule that fails a group on its leader's
  death (the mission update's leader arm is not built), so a net game's
  "does not" holds already; a rule built later goes behind
  `World::multiplayer`.
- **A respawn resets its group's objectives** (`0x1005200A`): a
  regenerated pilot's group's star starts again at the mission's current
  second, every objective as at the start (`MissionState::reset_group`, the
  control kind's group reset, now one method both use).
- **A success sends `SU` once** (`0x10041305`): a wire matter, not this
  phase's; the success itself is the mission's latch (section 7).

The tests: `mission_runtime::tests::every_pilots_respawn_resets_his_groups_objectives`
and `every_pilot_reaches_his_groups_objective_with_no_leader` (each walks
every pilot; the second's control is single player's missing anchor).

### 14. No leader re-election and no "lancemate lost"

The destruction handler's two network branches (`0x100363EB`,
`0x100364BD`): in a net game a lancemate's own death line (report 6,
`0x100364F8`) is never posted (`light_death`, behind
`World::multiplayer`). The leader's succession (`0x1000930C`,
`0x10009417`) is not built for single player either, so a net game's "no
re-election" holds already; a succession built later goes behind the same
test. The test `mission_runtime::tests::every_pilot_hears_no_lancemate_lost_in_a_net_game`
walks every pilot (a wingman of his group dies, no pilot hears it; single
player's wingman says it).

### 15. The score

**`mercs_sim::score`** keeps netmech.md's *The score* for a net game, on
`MissionRuntime::score`, written only in a net game (`light_death`, after
D9's kill credit):

- **Players**: every pilot in slot order, then every bot (section 10): player
  `p` is pilot `p`, player `pilots + b` bot `b`. The matrix counts the first
  eight, as the original's does.
- **The kill matrix**, killer by victim (`0x101FD732`): a player's death to
  a player adds its cell (`0x10035FAB`); a suicide counts on the diagonal; a
  death with no attacker, or to anything not a player, counts nothing. One
  server sees every death, so the column the original's victim sent as `KI`
  is simply the matrix's.
- **The scores** (`MissionRuntime::scores`, `0x10021F74`): one for each
  kill of a player in another group, less one for each in one's own group,
  team kills and suicides alike.
- **The HUD's kills line** (`MissionRuntime::kills_line_of(player)`,
  `[0x100AD338]`, `0x10035EF6`): the killer's own count, +1 for a victim
  hostile to him, -1 for one of his own group, whatever the victim is (an
  AI actor included). `None` outside a net game.
- **The leader** (`MissionRuntime::leader`, `0x100410DC`): in free for all
  the player with the best score, `Leader::Tie` when two share it (the
  original's `-2`); none in a team game (the match's `team_game`, `+0xA`)
  and none in single player.

Single player's own tally, `confirmed_kills`, and the career's handoff
counts are untouched. Not done: the HUD draws no kills line yet (no client
flies a net game; the line is `kills_line_of(0)` for the app's pilot), the
in-flight score list (DISPLAY_OBJECTIVES' second press) and the stats block
`MW2CAR.CFG` carries for the shell's results screen. The test
`mission_runtime::tests::every_pilots_kills_are_his_score_and_his_line`
walks every pilot as the killer (a pilot's kill, an AI actor's, a suicide,
the leader and its tie, a team game's none; single player keeps no score),
and `score::tests` the arithmetic.

## Consequences

- **Single player cannot see any of it.** A single-player flight seats one
  pilot and no relations: every reader above answers as before, and the
  eleven standard flights and the soak keep their fingerprints.
- A net game on a MercNet map is assembled from the match's settings and
  its seats alone; the star files never touch the disk.
- **Two pilots fight**: on the flat fixture and on The Iron Skull (FRE8),
  each from his own stream of actions, each takes damage from the other's
  fire and the dead pilot is the survivor's kill; two and eight pilots
  flying recorded flights' inputs on Sandbox hash the same twice (the
  plan's phase 2 notes name the tests).
- What is still pilot 0's alone is listed in the census (D5 to D8, D11 to
  D15) and in the plan's phase 2 notes.

# ADR 0117: What the server knows of him: his damage told to his prediction, his blows felt, and what only the server makes him hear

- Status: **Accepted**, 2026-11-02, as group 2 of
  project notes
  (*A suggested order*; item 2, "His own damage never reaches his
  prediction", item 3, "Being hit does not feel like being hit", and
  section 4's first bullet, an AI's lock warning and start-up and the
  server's lines), built by the overnight fleet's `net-b` lane under
  [ADR 0107](0107-multiplayer-is-planned.md). No `RULE` version: nothing
  here reaches a single-player flight or the simulation's step.
  **Amended** 2026-11-03 by the fleet's `net-score` lane: an announcement
  is heard once, the server's (section 3, *Not taken*); no wire change.
- Related: [ADR 0112](0112-the-network-layer.md) (the wire and the
  prediction; protocols 11 and 13), [ADR 0113](0113-many-pilots.md) (each
  pilot's presented cues, phase 2's D6),
  [ADR 0114](0114-the-windowed-client-joins-a-match.md) (the windowed
  client; *others' shots silent*), [ADR 0116](0116-who-won.md)
  (protocol 10), [ADR 0119](0119-the-incoming-missile-warning-targets-the-player.md)
  (the Enhanced HUD's warnings).

## Context

The client predicts the pilot's own Mech in a sandbox: the match as the
client assembled it, every other actor taken out, stepped with the
simulation's own step and reconciled with the server's exact movement
state each snapshot (ADR 0112). Three things the server knows of him never
reached it:

- **His damage.** The snapshot carried his armour and structure for the
  HUD, rounded, over the copy that is drawn; the sandbox was never told.
  Its sections, weapons and critical assignments stayed whole all match:
  once an arm was gone the sandbox still fired the arm's weapons, drawn
  and heard at once, which the server never fired, and the heat they made
  set every later snapshot's heat apart from the server's.
- **His blows.** The cockpit's jolt on a hit, the displays' hit reaction
  (scanlines, the PPC's static) and the palette dip on a breached head or
  centre torso are each filled per pilot by the server's step
  (`Pilot::hits`, `jolts`, `palette_dips`) and were never sent; the copy,
  presented and not stepped, kept them empty.
- **What only the server says to him.** Each pilot's presented cues
  (`Pilot::presented`, phase 2's D6) were not sent; he heard only what his
  own sandbox makes. An AI's missile lock made on him (`ENEMYFIR`), an
  opposing actor's start-up, a breach, a critical, the critical-hit and
  kill lines, an enemy's power-up and the NARC lines need another actor or
  the server's damage, which the sandbox does not hold. And the Enhanced
  HUD's LOCKED ON reads `MissionRuntime::ai_locked_on_player`, the AI
  actors whose lock is made on him, which the copy never had.

### Measured first (the instrument, `9769a0f3`)

The server's census says, a second at a time, what each pilot's step asked
for him (blows, jolts, dips, sounds, lines, spoken lines) and what his
Mech has lost; the client's says what the copy presented and what the
prediction made itself. A self-test on `lut4scn1` (two pilots, one bot;
`mercs-server --strike 512@20:4,512@20:5`, both his arms struck off 20 s
in) read:

- the server: his arms gone at tick 3641, weapons 0 and 1 with them, 24 of
  78 critical assignments; the prediction all game: nothing lost, its
  rounds 240 to 210 where the server's stayed 240;
- after the blow, the prediction fired weapons 0 and 1 fifteen times each;
  the server fired neither;
- while he was in, the server dealt him 18,289 blows, 229.7 damage (a
  fire riding on him strikes about sixteen times a step at a few
  thousandths each), and 73 projectile jolts; the copy presented none;
- the sounds the server asked for him that the prediction did not, while
  he was in, were all impacts and other actors' weapons, which the
  fire and impact events already carry. The breaches, the crash and the
  landing the first reading counted were asked after his client had left
  (`server: Client left (slot 0)`), his Mech kept in the match.

## Decision

### 1. His damage, exact, in his own status (protocol 11)

`OwnStatus::damage` (`mercs_net::damage::OwnDamage`): each section's
front and rear armour and structure as its `f32`'s bits; destroyed,
hobbled and never-struck-empty masks; the destroyed weapons; for each
section a bit for each critical assignment it still holds (a critical only
ever takes one away); the jump jets working; the rounds in each bin.
Written against the snapshot baseline's a part at a time, as the movement
state is (`DeltaSender::keep_damage`): an unchanged part is one bit.

The prediction (`mercs_netclient::predict`): `damage_of`/`apply_damage`
read and write exactly those fields; `Predictor::reconcile(tick, motion,
damage, now)` compares the server's damage with its own at that tick
beside the movement state and, on any difference, puts the server's over
his Mech before the replay (`PredictStats::damage_corrections`). A lost
weapon then is not fired again from the first snapshot after the blow.

**Armour and structure alone** differing (a fire riding on him changes
them every step; only the next blow's arithmetic reads them) put the
server's sections over his Mech as it stands, with no replay
(`PredictStats::armour_told`); any other difference, in the damage or the
movement, corrects with a replay. The first after self-test had 587
corrections where the instrument's run had 23, 572 of them these, each
replaying the lead to the same movement (0.00 cm drawn).

### 2. His blows, a shot's jolt and his dips, told (protocol 11)

`Event::Told(ToldEvent { id, tick, slot, cue })`, to him alone (the
audience's `One(slot)`), resent until acknowledged like a fire or an
impact. `mercs_netclient::told::cues_of` makes a pilot's cues after each
server step; `told::present` puts each on the client's copy as single
player's step leaves it for pilot 0:

- `Cue::Hit { damage, heat, section }`: the step's blows **summed** as the
  client reads them (the displays' shake and a PPC's static sum a frame's
  damage, and nothing reads a blow's section): at most two a step, the
  charged and the rest, each at the section of its largest blow; a blow of
  heat alone is left out (his heat is his movement state's). A fire riding
  on him is then one cue a step, not sixteen.
- `Cue::Jolt { vector }`: a projectile's jolt (`JoltCause::Projectile`).
  A landing's and a contact's are the prediction's own, presented at once.
- `Cue::Dip { ticks }`: a palette dip's rise.

`net_play::present` empties the copy's hits and jolts at its head (it is
presented, not stepped), adds the sandbox's landing and contact jolts,
then the told cues.

### 3. What only the server makes him hear, told (protocol 13)

- `Cue::Sound { resource, options, at }` for a sound `told::told_sound`
  names: those of `TOLD_SOUNDS` whoever asked (an AI's lock on him, an
  opposing start-up, a breach, a critical, an ammunition explosion, an
  inspection's tone); another body's start-up, landing or shutdown
  (`ANOTHERS_SOUNDS`) placed farther than `HIS_REACH` (100 units: the
  step's collisions may push him after its body sounds) from him; and the
  crash of his own fall (another Mech's the copy's puppet topples and
  sounds itself). Presented through the copy's own placement
  (`request_sound`), from where his drawn Mech stands.
- `Cue::Line { line, tail, index }` for a computer line of `TOLD_LINES`
  (a critical hit, the five kill lines, an enemy's power-up, the two NARC
  lines, an inspection out of range): posted on the copy, so spoken or on
  the bar by **his** speech option.
- `Cue::Spoken { head, tail }` for a line spoken to him that no computer
  line of his made (an objective's announcement).
- The prediction's own of these are left out (`told::left_to_server`,
  `told::own_spoken`): a breach his landing made is heard once, the
  server's. Since 2026-11-03 `own_spoken` keeps only the spoken half of
  the prediction's own computer lines that are not told (his reactor,
  his warnings); every other line spoken to him, an announcement or a
  lancemate's voice, is the server's alone (below). The copy's `runtime.messages` is emptied at the head of
  `present`, as a step empties it.

### 4. The AI locks on him (protocol 13)

`OwnStatus::locked_on_by`: the ids of the AI actors whose missile lock is
made and whose persistent target is he (`MissionRuntime::ai_locked_on`),
one list at the end of the private block (at most `MAX_LOCKED_ON`, 64).
`net_puppet::locked_on` sets those puppets' `missile_locked` and
persistent target to his Mech and clears every other AI puppet's lock, so
the copy's `ai_locked_on_player`, which the Enhanced HUD's LOCKED ON and
its bearing read, names them. Nothing else on the copy reads an AI's lock
or persistent target. A human pilot's lock on him is not an AI's and does
not warn, as in single player.

### 5. Not taken

- **Every sound asked for him**: the impacts and other actors' weapons
  already arrive as fire and impact events, placed where the shot struck;
  telling them again would double them.
- **Another Mech's crash**: the copy topples a fallen puppet and sounds
  its crash where it lands.
- **Telling the announcements apart from the prediction's.** A spoken
  line no computer line made (an objective's announcement) is told, and
  the prediction's own are kept: one both make after he joins is heard
  twice. The start's (`178`) is made by both at tick 0, before any client
  is seated, so it is heard once, his own. Choosing the server's alone
  needs the announcer's lines told apart from a lancemate's voice in the
  sandbox's list; not done. **Done 2026-11-03** (`net-score`): the
  double was real. The archive test `mercs-server/tests/announce.rs`
  (`a_star_timing_out_is_announced_once`: bet1scn1, the player's star
  given a 12 s deadline on the server and on his prediction, both stepped
  idle) heard "Mission time exceeded" (head 57) told by the server at tick
  2172 and kept from the prediction at tick 2172. The prediction's
  sandbox runs the mission's objectives on the server's clock, so a
  time-out is announced by both (measured), and by the same reading a nav
  point his own Mech reaches (bet1scn1's kind-`0x100` records speak 121
  and 122; inferred, not flown). The
  server already tells every spoken line no computer line made, a
  lancemate's voice among them, so the client now keeps of its own only
  the lines its untold computer lines spoke: the test hears 57 once, the
  server's, and the start's reactor line (607) still at once from the
  prediction. An announcement made before he is seated (the server's,
  told to nobody) is no longer heard late from the prediction's first
  step, whose objectives start at the server's tick. The bar never
  carried an announcement twice: with speech off an announcement is
  silent (the announcer posts no words in its place), so only the voice
  was doubled.
- **A blow's section on the wire for its own sake**: nothing reads it but
  the sums; a step's blows are summed into at most two cues.

## Consequences

- Server, bots and client are flown from one build: protocol 13 refuses
  12 and 11.
- A fire riding on him tells one Hit cue a step (182 a second, about 110
  bits each, resent until acknowledged): a few kbit more a snapshot at a
  150 ms round trip while he burns. The loopback suites, the 150 ms lossy
  ones among them, pass with it. Measured, not estimated, is still to do.
- `mercs-sim` is untouched: the server reads what each pilot's step
  already fills; single player's replays and soak are unchanged.
- The prediction now corrects once after a blow that takes a part (the
  damage arrives a round trip late); before, it never matched the
  server's damage at all.

## Seen working (2026-11-02)

**In one process** (`crates/mercs-server/tests/damage.rs`, archive,
release):

- `his_damage_told_to_his_prediction_holds_it_as_the_server_does`
  (bet1scn1, his right arm struck off 8 s in): untold, the prediction
  fired the lost weapon 15 times and its damage was never the server's;
  told, 0 times, one correction two ticks after the blow, 665 of 666
  states agreed.
- `his_blows_jolts_and_dips_told_are_the_servers` (lut4scn1, two pilots,
  pilot 1 firing at him from 120 m, the AI round him): 127,450 blows told
  as 3,587 cues, at most one a step; 93 of 93 jolts, 2 of 2 dips; the
  copy's blows weigh the server's every step.
- `his_told_sounds_lines_and_locks_are_the_servers` (the same fight, his
  left torso's armour left a point, an AI weakened 60 m before him while
  he fires): told sounds ENEMYFIR 5, ammunition explosion 6, critical 6,
  breach 3, opposing start-up 5; lines critical hit 6, "Enemy Mech
  destroyed" 2 (his kill); on 6,000 steps the told sounds and lines were
  the server's asked for him, in order, and the copy's presented ones the
  told; an AI held a lock on him on 3,028 steps and his status named
  exactly those every step.

**The windowed client** (`tools/perf/net-client-selftest.sh`, lut4scn1,
the client and one bot, 90 s, the server `--strike
512@30:4,512@30:5,512@32:2:-1,512@32:6:-1 --weaken 523@12`; summed while
he was in, `<lane-scratch>
et-bfter_sum.py`), against the
instrument's run before:

| | before (`9769a0f3`) | after D (`c467b036`) | after E (`83898db1`) |
| --- | --- | --- | --- |
| his lost arms' weapons fired by the prediction after the blow | 15 + 15 | 0 | 0 |
| his shots, predicted against served | 30 against 0 after the blow | equal, {0: 30, 2: 10} | equal, {0: 30, 2: 11} |
| blows presented (the server's damage while he was in) | 0 (229.7) | 3,577 cues, 738.6 (712.4) | 3,324 cues, 713.3 (718.1) |
| projectile jolts presented (the server's) | 0 (73) | 84 (82) | 103 (104) |
| palette dips presented (the server's) | 0 (0) | 4 (4) | 4 (4) |
| told sounds, server = client | none told | ammunition 2, critical 17, breach 2 | ammunition 1, critical 15, breach 3 |
| told lines, server = client | none told | critical hit 17, his kill 1 | critical hit 15 |
| corrections | 23 | 587 (572 armour alone) | 17 (594 armour told without a replay) |

The presented blows' damage runs a second past the server's count: the
server's last line before `Client left` stops a second short of what the
client presented (27.8 damage in that second). The cockpit after the blow
(the run after D, frame 4260): both LRM 15s DST in the weapons list, both
arms red on the diagram, and the log's "CRITICAL - LRM 15 LOST", "LA
DESTROYED", "RA DESTROYED".

**The lock warning** (the same self-test on buz1scn1, the client alone,
60 s; the mission does not assemble for two pilots): a Wolf aerotech
made its lock on him 27 s in and held it to the end, a second one with it
from 53 s; the server told ENEMYFIR three times and his status named the
locks (the server's census `locked on by 1`, then `2`; the client's copy
the same). The frame at 32 s (4440) draws the Enhanced HUD's LOCKED ON
and MISSILE boxes and the bearing dashes toward the aircraft; at 24 s
(3360) there is none. All 1,770 states compared: 1,465 agreed, 305 armour
told without a replay, 0 corrections.

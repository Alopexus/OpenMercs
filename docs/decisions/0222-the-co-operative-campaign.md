# ADR 0222: The co-operative campaign: the commander hosts his career, and players fly his lance

- Status: **Accepted**, 2026-11-29, the owner's answers in the session that
  opened the `coop` lane (twelve questions and the crate, every
  recommendation taken; recorded in `<lane-notes>\coop.md`, 05:20).
  **Not built.** The plan: project notes. Protocol 25 when
  the lobby's wire lands. No `RULE` version: co-op's rules are a layer above
  the recovered behaviour, the same under every preset, and nothing here
  reaches a single-player flight or settlement.
- Related: [ADR 0020](0020-the-campaign-crate-and-its-save.md) (the career,
  the shell, the save's chunks), [ADR 0028](0028-salvage-session-and-recovery.md)
  (salvage), [ADR 0107](0107-multiplayer-is-planned.md),
  [ADR 0111](0111-the-simulations-session.md) (a net game's input is its
  `Launch`), [ADR 0112](0112-the-network-layer.md),
  [ADR 0113](0113-many-pilots.md) §6 (a net game over a campaign scene, the
  authored sides), [ADR 0127](0127-a-leavers-mech-stands-and-his-entry-is-kept.md)
  (the leaver's Mech stands), [ADR 0159](0159-the-dedicated-server-in-a-window.md)
  (hosting in the client's process); design plan, *Later: a
  co-operative career*; design plan, items 5 and 16.

## The owner's idea

One player hosts as the **mercenary commander**. Players who connect are
each **assigned a Mech belonging to the commander's company** and **may
modify it to suit their play style**. The commander **chooses contracts**
and **launches the team** with their Mechs. On a mission the commander
**leads as usual** and **each lance-mate position is flown by a connected
player** in their own customised Mech. **A player whose Mech is destroyed**
watches it go, **spectates the rest of the mission** and sees its outcome;
**at its end they are restored**, and **their Mech is recovered in the state
it was destroyed in, or lost if its engine was destroyed**.

## What the code held (2026-11-29, `fleet/main` `390cfee8`)

- **The lance is the shape.** `Launch` (`mercs-campaign/src/career.rs`)
  carries the player's `LanceSlot` and up to three lance mates, each with its
  Mech's configuration, its person's identity and attributes and its livery;
  `Shell::build_launch` fills the lance with the first three non-player crew
  who have a Mech. `mercs-session`'s `apply_launch` spawns each lance mate as
  an AI actor in the player's group at the formation's next slot.
- **A net game's one input is a `Launch`** (ADR 0111), and a net game can run
  over a campaign scene with its mission, objectives and AI
  (`net_game::assemble_pilots`, ADR 0113 §6), each group seeing the others
  from its authored side (the owner's answer P1: the career keeps its
  allies). The pilots are seated at the scene's next Mech spawns, which may be
  enemies; the launch's lance is AI for pilot 0 alone.
- **A pilot's death never ends a net match**; the pilot goes Down, then
  Watching (`PilotEnd`); watchers past the pilot slots see the first pilot's
  picture. The leaver's Mech stands through his grace (ADR 0127), destroyed
  when it runs out.
- **There is no engine rule.** The recovered predicate
  (`settlement::mech_destroyed`, `0x1004A391`) calls a Mech destroyed when its
  head or its centre torso has internal, armour and rear armour all zero, and
  the recovered cleanup (`0x1001CCBD`) then removes every non-player crew
  member whose Mech is destroyed **together with the Mech**. Own-side wrecks
  join the salvage pile on a success (`candidate_allowed`). The commander's
  ejection loses his Mech (`remove_ejected_mech`), and his death in Commander
  mode ends the career.
- **The Mechlab is pure functions on campaign data** (`lab::edit`'s
  `WorkingCopy`, `lab::customisation_cost`, `lab::accept`, `lab::commit`),
  so a host can judge a refit another machine proposes.
- **The wire's lobby types are unused**, the server has no lobby cycle (it
  assembles one match, plays it, and closes), and it reports no Mech's state
  at the end. The client cannot host and play in one process.

## Decision

### 1. Who plays: the commander and up to three players

A co-op session is **the commander and up to three players**, one for each
lance-mate place of the `Launch`. A lance-mate place no player flies is the
career's own AI lance mate, as in single player.

### 2. Where it runs: the commander's client hosts in-process

The commander's client runs the **co-op host** on threads of its own: the
**lobby** (a `mercs-net` endpoint that stays up between missions) and, for each
mission, **a match host** (`mercs-server`'s `host::start`) on a second port.
**Every player is a net client, the commander included**: his own client
connects to both over the loopback and flies the mission through the net
game's path, predicted as any pilot's. The career and its save stay on the
commander's machine; nothing of it is sent but what the lobby shows.

- Ports: on a LAN the lobby listens on UDP 47100 and the match on 47101 (the
  project's range); the tests bind `127.0.0.1:0` for each. Online play then
  needs both ports reachable; folding the match onto the lobby's endpoint is
  a later step, if the owner wants it.
- **A dedicated server holding a career is not built** (the owner's answer:
  later, if ever).
- **Where the code lives**: a new workspace crate, **`mercs-coop`** (the
  owner's word, 2026-11-29), with path dependencies only (`mercs-campaign`,
  `mercs-shell`, `mercs-session`, `mercs-server`, `mercs-net`): the co-op host,
  the lobby's state machine on the commander's side, the co-op launch, and the
  mission's return made from the finished session. The client gains a path
  dependency on it. `mercs-server` and the Linux server link nothing new.

### 3. Players are crew records in the commander's career

**A joiner is a crew member of the commander's career**, under their display
name, **bound to their identity key** (ADR 0112's name and keypair), with **no
hiring fee and no salary**. Their missions and kills are recorded there. They
take a crew place (the crew holds eight); the commander frees one if it is
full. **A new identity becomes a crew record when the commander admits it** on
his lobby page; a known identity rejoins its record at once. Bringing a pilot
over from the joiner's own career is later.

- The binding lives in a **new save chunk, `COOP` version 1**: each joiner's
  key, crew identity, name, refit allowance and what they have spent of it,
  missions and kills. The `Person` record is not changed. **A career with no
  joiners writes no `COOP` chunk**, so a single-player save is byte for byte
  what it was. An older build keeps the chunk (unknown chunks are retained,
  ADR 0020) and shows the joiners as crew with no salary.

### 4. Between missions: the co-op lobby

The commander plays his shell as in single player (contracts, finances,
hiring, the store), with **a co-op page** of his own: who is connected, admit,
assign, allowances, the requests waiting. **A player sees one lobby page**:
the lance's roster (who flies which Mech), **their own Mech with its
Mechlab**, the contract the commander has chosen and its briefing once he has
chosen it, chat, and a **Ready** mark. They do not see the commander's other
screens. **Players join only here**, between missions.

### 5. Mechs: the commander assigns, the player refits within an allowance

- **The commander assigns** each player a Mech from the bay (the existing
  link, `Mech::assigned_crew`). **A player may ask for another**: the request
  waits on the commander's page until he accepts or ignores it. Between
  missions **a leaver's Mech stays assigned to them** (by their key) until the
  commander reassigns it.
- **A player refits their own Mech** in the Mechlab on their own machine (the
  catalogues are their archive's), against the company's inventory and prices
  as the lobby shows them, and sends the result. **The host judges it with the
  Mechlab's own functions**: the proposed configuration must be one the
  Mechlab accepts from the Mech's current one, its cost
  (`lab::customisation_cost`) must fit **the player's allowance** and the
  company's balance, and then it commits (`lab::commit`, the company paying).
  The answer says which rule refused it, if one did.
- **The allowance** is per player per contract, set by the commander from zero
  to unlimited, and starts afresh when a contract is accepted. A chassis swap
  is a reassignment, not a refit.

### 6. Pay, kills and salvage: all to the company

The contract's pay, bonuses and salvage go to the company exactly as in
single player; the settlement is single player's. Each player's kills and
score are shown on a **shared debrief** in the lobby and added to their crew
record.

### 7. The launch: the lance from the roster

The commander chooses the contract and launches when he wishes (the Ready
marks inform him; they do not hold him). The **co-op launch** is single
player's `Launch` with its lance filled first by the **connected players who
have a Mech**, in roster order, then by the career's AI lance mates as
`build_launch` would, up to three; with **a seat list** naming the lance
places people fly and the key of each. The ruleset is **the career's own**
(Classic, Enhanced or Custom); a net game's cosmetic draws are the
presentation's, as for every net game (ADR 0111 §3).

**Seating** (`mercs-session`, a co-op assembly beside `apply_launch`): a lance
place a person flies is seated as **a pilot** (a Mech driven by its client's
input) in the player's group at that place's formation slot, flying the
launch's configuration with its livery; the AI places spawn as single player
spawns them. The match host seats each hello **by its key in its own place**
and refuses any other. A launch with no person in its lance assembles exactly
as single player's: `apply_launch` is not edited.

### 8. On the mission

- **The commander leads as usual**; his lance orders reach the AI places as
  now. **To a person they are shown, not enforced**: a line on that player's
  message bar in the lance's voice, and for *attack my target* a marker on the
  target.
- **A destroyed Mech, anyone's, the commander's included**: its pilot watches
  it go (the per-pilot ending, Down then Watching), then **spectates**: they
  **cycle the living players' views** (the commander's included), each as that
  player's cockpit with that player's HUD or as a chase camera, with chat
  open, and **no free camera**. An ejection counts as a destruction for this.
  There is no regeneration.
- **The mission ends** on its own end (its objectives, as in single player),
  or as a **failure when every player is down**. One player down never ends
  it.
- **A player who drops mid-mission**: their Mech stands silent through the
  rejoin grace (ADR 0127) and they may rejoin into it; **when the grace runs
  out it keeps standing** to the mission's end and comes home in its state.
  **A co-op Mech is never destroyed for its pilot leaving.**
- **The commander dropping** ends the session for everyone. The career on
  disk is the one saved before the launch (no save is made inside a mission,
  ADR 0020), so it resumes from there. An abort goes back there too, with the
  lobby open, where the contract's failure would end the career; any other's
  counts as a failure ([ADR 0327](0327-an-abort-is-not-the-end-of-a-career.md)).

### 9. The end: who comes home, and in what state

The match host gives the finished session back to the co-op host, which makes
**the mission's return** from it as single player's flight does (the result
block, every launched Mech's returned configuration through
`combat::returned_config`, the pilots' reports and kills, the salvage
records). Then **a co-op step around single player's settlement**, which is
not edited:

- **Every player is restored**: the commander's handoff is never *dead*, and a
  player's crew record is never lost with their Mech.
- **A player's Mech** (the commander's included) **is lost when its centre
  torso is zeroed**, the engine's place; its wreck may still join the salvage
  pile on a success, as now. **A Mech whose head alone is zeroed comes home as
  it was** (head at zero, destroyed parts gone), for the commander to repair.
  Any other damage comes home as single player's does.
- **The career's AI lance mates** in a co-op mission keep single player's rule:
  a destroyed Mech is lost with its pilot.

The co-op step does this by detaching each player from a destroyed Mech before
the settlement runs (the recovered cleanup then has no crew to take with it),
and afterwards removing the Mechs whose centre torso is zeroed and
re-attaching the rest; and by settling the commander's handoff as alive.

**A player's Mech is judged as it fell, not as the mission left it**
(found by the loopback test, 2026-11-29): a wreck goes on burning and
taking hits, and a Mech destroyed through its head had lost its centre
torso by the mission's end. So the co-op match host latches each pilot's
Mech the tick it is destroyed or its pilot ejects (`CoopFinished::fallen`),
and the return is made from that state: the owner's "recovered in
whatever state it was in when it was destroyed". The AI lance mates keep
single player's reading, at the mission's end.

### 10. The wire: protocol 25

The lobby's messages are **a module of their own** in `mercs-net` (`coop`),
with their own codec and round-trip tests: the hello and welcome (the
identity's proof, as the match's), the state the lobby shows, the requests
(ask for a Mech, a refit, ready, chat), the refit's answer, the launch (the
match's address and fingerprint) and the debrief. The match's settings
(`MatchSettings`, the welcome's launch bytes) carry the lance places people
fly, so every client assembles the co-op mission the host simulates and
predicts in it. The match gains a spectator's choice of whom to watch and
the order line to a person. Each lands
with **`PROTOCOL_VERSION` 25** (one bump for the lane, made with its first
wire change); server, bots and clients are flown from one build.

### 11. The client's pages (the owner's answers, 2026-11-29, afternoon)

Four questions in the session that opened C12, every recommendation
taken:

- **The commander: a CO-OP tab**, the ninth in the career's top bar,
  after REPAIR. HOST CO-OP on it opens the lobby (`127.0.0.1` on this PC,
  UDP 47100 on a LAN) and STOP closes it. The page holds the players
  waiting to join (ADMIT, TURN AWAY), the lance (each player's Mech with
  ASSIGN MECH from the bay, the allowance with its steps, the Ready mark),
  the requests (GRANT, IGNORE) and chat. **LAUNCH stays where it is**
  (Contracts, the briefing), filling the lance from the roster while the
  lobby is hosted. The commander's own debrief gains a co-op panel: each
  player's kills and their Mech's fate.
- **The player: JOIN CO-OP on the title's MULTIPLAYER page**, by address
  (direct connect; co-op lobbies in the LAN list later). Then **one page of
  four panes**: the lance on the left; their Mech in the middle, with
  MECHLAB and ASK FOR ANOTHER; the contract and its briefing on the right;
  chat and READY along the bottom. After a mission **the shared debrief
  takes the briefing's pane** until the commander chooses the next
  contract.
- **The player's Mechlab is the shell's own**, opened on a local copy of
  their Mech with the company's inventory and prices as the lobby shows
  them, the allowance left in its header. ACCEPT sends the edits; the
  screen says it is waiting for the commander, then accepted with the cost
  or which rule refused it. A chassis change stays a request.
- **Spectating: the watched player's cockpit with that player's HUD** by
  default; **`[` and `]`** (the weapon-group keys, idle once the Mech is
  down) cycle to the previous and next living player; **V**, the flight's
  own cockpit or outside toggle, switches to a chase camera behind them. A
  strip at the top names who is watched and the keys. Chat stays open.
- **The lance order's marker** (the owner's ask while C12h was built,
  2026-11-29): the commander's *Attack* target is marked on the person's
  HUD where it stands; **off the screen, a yellow pointer on the screen's
  edge turned toward it**; and **the mark disappears when the target is
  destroyed**.
- **Spectating's cockpit is the watched pilot's** (the owner's pass 5,
  built in `a256c489`): the client presents the watched pilot's chassis
  as the player's (its archive cockpit, made at a co-op build for every
  pilot's chassis, and its remade interior, uploaded in place of the one
  held), and the spectator's own when nobody is watched.

### 12. The four scenes that author their own player (coop Q1; the owner's answers, 2026-11-29, night)

`mcc4scn1`, `out3scn1`, `sig2scn1` and `sig4scn1` include no `userstar`,
so no career Mech flies there in single player (the original's rule).
His answer in the afternoon: one scene at a time, not one rule. The
account (`<lane-scratch>\coop\q1\account.md`, read from the archive)
found the player's group to be **the player alone** in three of them, and
in `sig2scn1` the player and the Hover Truck; so "the scene's own allies
in the player's group" seats nobody. His answers, scene by scene:

| Scene | The commander flies (as authored) | Players 2 to 4 fly |
| --- | --- | --- |
| `sig2scn1` "Freedom Fight" (SIG2CAM1 and SIG5CAM1) | the ZEU-6S Pegasus hovertank | **more Pegasuses**, at the line formation's free slots 2 to 4; the Hover Truck stays AI (the protect target) |
| `mcc4scn1` "Final Strike" | the loaned STK-3F Stalker | **their own career Mechs** (not more loaned Stalkers, though the briefing says the unit is elsewhere) |
| `out3scn1` "Judas Kiss" | the stolen Ghost Bear Kodiak | **their own career Mechs** (as in out1 and out2 before it) |
| `sig4scn1` "Exodus" | the VTR-9B Victor | **three older Inner Sphere mediums**, in the archive's standard configurations: a **Vindicator** (45 t), a **Trebuchet** (50 t) and a **Hunchback** (50 t) (which player gets which: not asked yet); the allied Flashman keeps its script and Mitch ("a whole lance of Victors would probably be overkill") |

His further answers (2026-11-30, session 3): **the guests are added to
the scripted attack orders that name the player resource** (`mcc4star`,
`out3user`, `sig2star`, `sig4star`; an objective is bound once at
assembly, so a pilot added later is in none); **protect lists stay as
authored** (a guest lost never fails sig2's "defend the truck"); reach
and area objectives keep asking **every standing pilot**, as a net game
does.

**As built (2026-11-30, session 4, `e29a0369`).** `mercs-session::coop`:
`SeatCraft { Career, Configuration { chassis, designation } }`, each
pilot's craft in `CoopSeating::crafts`; `own_roster_craft` (sig2 the
scene's own player configuration on its chassis, `peg00std` on
`pegasus`; sig4 `vin00std`, `tre00std`, `hch00std` by seat order, read
from the archive's `MEK` group; mcc4, out3 and any other the career's
Mech); `seat_own_roster`, called by `start_coop` when the scene includes
no `userstar`: each person a new pilot in the commander's group at
`player_formation.seat(n)` (sig2 slots 2 to 4 after the truck, the others
1 to 3), on the world as a player with the radar's contact bit, the tables
parallel to `actors` grown as single player's `spawn_lance` grows them,
built under the player's difficulty; then `extend_attack_orders`: every
record of the assignment's *Target* kinds (1, 2, 8) whose bound list holds
the commander's handle gains the guests' handles after its own (sig2 five
records, sig4 three, mcc4 two, out3 two); protect and reach records as
authored. The launch's damage is settled only when a seated career Mech
has a lost section (the settle reaches sig2's truck, which single player
never settles here). Single player's `apply_launch`, `spawn_lance` and
`start_on` are not edited; with nobody seated the mission is the one-pilot
net game. **The return** (`mercs-coop::mission_return`): each person's
kills and report always; their Mech's damage and wreck only for a career
craft (mcc4, out3); the commander's and the AI lance's only on a scene the
career flies. **The debrief**: `MechHome::Contract` (the wire's fourth
code of the two bits, protocol 25 unchanged) reads "Flew the contract's
own Mech" for the commander on the four scenes and for sig2's and sig4's
guests. Who flies which of sig4's three is by seat order (not asked).

## Consequences

- **Single player does not move.** The co-op paths are new functions and new
  `HostConfig` settings that single player never calls or sets: the co-op
  assembly beside `apply_launch`, the co-op step around the settlement, the
  `COOP` chunk written only with joiners. Each step on the simulation's path is
  checked with the 11 standard replays and the soak (`lane-sp-check.sh`), and
  the save fixture's fingerprint stays.
- `mercs-campaign` gains a `coop` module (pure functions and the chunk);
  `mercs-shell` the co-op settlement and launch; `mercs-session` the co-op
  assembly; `mercs-server` the co-op host settings (seats by key, a leaver's
  Mech that stands to the end, the end when every pilot is down, no
  regeneration, the session given back); `mercs-net` the lobby's module; a new
  crate `mercs-coop`; the client the commander's co-op page, the player's
  lobby page and spectating.
- The co-op return duplicates part of the client's `returned_from`, which
  reads the client's own state; single player's stays where it is.
- Questions left for later or for the owner as they arise:
  `<lane-notes>\questions.md`, lane coop.

## Amendment, 2026-12-08: the lobby in the master's list, and a password

- `HOST CO-OP` takes a **lobby password** (typed on the tab before it is
  pressed; `LobbyConfig::password`, which the lobby and the mission's match
  both ask) and a **LIST ON THE INTERNET** toggle, off by default. With it
  on, the lobby lists itself with the master server as a `coop` entry (ADR
  0157's amendment) while it forms, with its lock, and is off the list while
  a mission is flown and back on once it is settled. The lobby's game port
  is the listing's (STUN and the rendezvous go out of it,
  `MERCS_COOP_STUN=off` for none), so a player behind a router joins as a
  listed game's player does (ADR 0160).
- The lobby's address is still the loopback by default
  (`MERCS_COOP_BIND`); a lobby listed from a loopback address is only
  reachable from this PC. (Since ADR 0291, part 2: every address by
  default, or one picked on the CO-OP page.) Each mission's match listens on the next port,
  which nothing maps for an internet player yet.
- The player's side: a listed lobby is joined from the MULTIPLAYER page's
  INTERNET list (ADR 0158's amendment); JOIN CO-OP by an address typed sends
  the page's password too (it sent none before). (Since ADR 0299 a lobby
  also answers the LAN search and is joined from the LAN list.)

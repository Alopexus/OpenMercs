# The computer's voice

Recovered 2026-09-07, at the project owner's ask, after the flight of the
audio work reported explosion sounds and "all of the computer voice lines"
missing. The explosions were a gap in this project
(the earlier project notes); the voice was never built at
all, and this is the recovery.

## What it is

**Every line the cockpit computer speaks is a record of twelve bytes** — a
`SNDS` resource and the words it says — in one of five tables in the module's
data, and every trigger in the game posts one by **index**.

```text
struct Message {              /* 12 bytes */
    i32 sound;                /* +0x00, a SNDS resource; 0 is silent */
    char *text;               /* +0x04, the words the message bar shows */
    i32  unused;              /* +0x08, zero in every record */
};
```

**The voice is Bitching Betty.** The resources are the `BET*` family in
`SNDS` — `BET7` is *Heat level critical*, `BETENGAG` is *engaged*, `BETSTART`
is *Reactor, Sensors, and Weapons on-line* — with three `GENE*` among them for
the identification lines.

### Why a sweep for the sounds found nothing

This was the first session's blocker and it is worth writing down. A scan of
every call to the two sound enqueues (`0x10007134(resource, ...)` and
`0x100071C8(x, y, z, resource, flag)`) finds **79 sites**, and none of them
pushes a resource in the `BET*` range as a literal. Nor does the module
contain a single `SNDS` symbol as a string: every fetch is by number. The
numbers are in the tables above, and the tables are reached from a *message*
index rather than from a sound index — so nothing in the code ever names a
voice resource.

The earlier note that "the `GENE*` callouts are in `SNDS` but no literal names
one" was right about the evidence and wrong about the family: the callouts are
`BET*`, the `GENE*` are three of them, and the reason no literal names them is
the indirection, not a missing trigger.

## The three posters

| Entry | Call | What it posts |
| --- | --- | --- |
| The computer | `0x10010AB9(line, suffix)` | `COMPUTER[line]`, and `SUFFIX[suffix]` after it unless `suffix` is `-1` |
| A critical hit | `0x10010B01(component)` | `COMPUTER[11]` (`Critical hit : `) with `COMPONENT[component]` as the suffix |
| A lancemate | `0x10010985(report, addressee)` | **never** `LANCE[report]` — the arm that would post it is unreachable; see [lancemate voices](lancemate-voices.md). Refuses `report` outside `0..10` |

All three end in `0x1000FEC0(head, tail, -1)` and its committer
`0x10010329`, which **calls the sound enqueue `0x10006687` twice** — once for
the head record and once for the tail. That is why `Critical hit : ` + `gyro`
is two clips and one line of text.

**The computer speaks to the local player alone.** Every posting site that
could fire for another Mech guards on `obj[+0x04] == [0x100AEA48]` first —
`0x10035A6A`, `0x10035C0A`, `0x10036...` and the rest.

## The tables

**The computer's own lines** (`0x1008CBA0`, 39 records)

| # | Sound | Words |
| ---: | ---: | --- |
| 0 | 59 | `Heat level critical` |
| 1 | 70 | `Thermal threshold has been exceeded. Shutdown sequence initiated` |
| 2 | 73 | `Shutdown sequence overridden` |
| 3 | 8 | `Shutdown sequence initiated` |
| 4 | 9 | `Self-destruct sequence initiated` |
| 5 | 10 | `Target is currently engaged` |
| 6 | 11 | `Chain fire` |
| 7 | 12 | `Group fire` |
| 8 | 43 | `Internal ammo explosion detected` |
| 9 | 53 | `NARC missle probe` |
| 10 | 54 | `Anti-missle suite` |
| 11 | 49 | `Critical hit : ` |
| 12 | 4 | `Ejecting` |
| 13 | 7 | `Shutting down` |
| 14 | 102 | `Enemy target of opportunity identified` |
| 15 | 103 | `Friendly target identified` |
| 16 | 108 | `Neutral target identified` |
| 17 | 61 | `External camera engaged` |
| 18 | 62 | `Satellite link established` |
| 19 | 63 | `Inspection successful` |
| 20 | 64 | `Target is beyond inspection radius` |
| 21 | 65 | `Enemy mech destroyed` |
| 22 | 66 | `Enemy vehicle destroyed` |
| 23 | 67 | `Enemy aircraft destroyed` |
| 24 | 68 | `Enemy target destroyed` |
| 25 | 68 | `Enemy target destroyed` |
| 26 | 69 | `Enemy power-up detected` |
| 27 | 71 | `Image enhancement` |
| 28 | 72 | `Light amplification` |
| 29 | 60 | `Autopilot` |
| 30 | 55 | `ECM suite` |
| 31 | 56 | `MASC` |
| 32 | 58 | `Atmosphere hostile : ejection aborted` |
| 33 | 57 | `Alotted mission time has been exceeded` |
| 34 | 599 | `Jettisoning Ammo` |
| 35 | 600 | `Nuclear Missile Launched` |
| 36 | 601 | `Narc Lock Aquired` |
| 37 | 602 | `Enemy has acquired Narc beacon lock` |
| 38 | 607 | `Reactor, Sensors, and Weapons on-line` |

**The suffix** (`0x1008CB78`, 3 records)

| # | Sound | Words |
| ---: | ---: | --- |
| 0 | 79 | `disengaged` |
| 1 | 75 | `engaged` |
| 2 | 79 | `disengaged` |

**The critical-hit vocabulary** (`0x1008CD78`, 39 records)

| # | Sound | Words |
| ---: | ---: | --- |
| 0 | 13 | `weapon destroyed` |
| 1 | 43 | `internal ammo explosion detected` |
| 2 | 53 | `NARC missle probe` |
| 3 | 54 | `anti-missle suite` |
| 4 | 14 | `jump-jet exhaust port` |
| 5 | 15 | `heat-sink` |
| 6 | 16 | `life-support` |
| 7 | 17 | `engine` |
| 8 | 20 | `gyro` |
| 9 | 21 | `sensors` |
| 10 | 22 | `leg` |
| 11 | 23 | `hip` |
| 12 | 24 | `arm` |
| 13 | 25 | `torso` |
| 14 | 26 | `left leg` |
| 15 | 27 | `right leg` |
| 16 | 28 | `left arm` |
| 17 | 31 | `right arm` |
| 18 | 32 | `left torso` |
| 19 | 33 | `right torso` |
| 20 | 34 | `center torso` |
| 21 | 35 | `head` |
| 22 | 36 | `LRM` |
| 23 | 38 | `SRM` |
| 24 | 39 | `streak SRM` |
| 25 | 40 | `machine gun` |
| 26 | 41 | `gauss rifle` |
| 27 | 42 | `LBX auto cannon` |
| 28 | 44 | `Ultra auto cannon` |
| 29 | 45 | `particle cannon` |
| 30 | 46 | `ER large laser` |
| 31 | 47 | `ER medium laser` |
| 32 | 48 | `ER small laser` |
| 33 | 50 | `large pulse laser` |
| 34 | 51 | `medium pulse laser` |
| 35 | 52 | `small pulse laser` |
| 36 | 60 | `autopilot` |
| 37 | 55 | `ECM suite` |
| 38 | 56 | `MASC` |

**A lancemate's reports** (`0x1008CA98`, 11 records)

| # | Sound | Words |
| ---: | ---: | --- |
| 0 | 0 | `cannot do this` |
| 1 | 2 | `attacking your target` |
| 2 | 168 | `joining formation` |
| 3 | 289 | `patrolling your target` |
| 4 | 97 | `running awayyyyyy` |
| 5 | 29 | `reports target destroyed` |
| 6 | 30 | `destroyed` |
| 7 | 49 | `critical hit` |
| 8 | 4 | `ejecting` |
| 9 | 6 | `reports system shutdown` |
| 10 | 37 | `reports task complete. Rejoining formation` |

**Who it is addressed to** (`0x1008CA70`, 3 records)

| # | Sound | Words |
| ---: | ---: | --- |
| 0 | 1 | `All points` |
| 1 | 287 | `Point 2` |
| 2 | 288 | `Point 3` |

## Where each one is posted

The complete trigger map, from a scan of every call to the three posters —
**86 sites**. The critical-hit rows are omitted from this table because they
are one switch over the equipment families at `0x10036BA3`–`0x10037974`,
each arm posting its own `COMPONENT` index; the rest are listed whole.

| Address | Message |
| --- | --- |
| `0x10009caf` | lance[ 5]   snd  29  'reports target destroyed' |
| `0x1000a4cb` | lance[10]   snd  37  'reports task complete. Rejoining formation' |
| `0x1000a548` | lance[10]   snd  37  'reports task complete. Rejoining formation' |
| `0x1000a594` | lance[10]   snd  37  'reports task complete. Rejoining formation' |
| `0x1000b946` | lance     computed ['eax', 'edx'] |
| `0x1000cc89` | computer[10] snd  54  'Anti-missle suite' |
| `0x1000d068` | computer[10] snd  54  'Anti-missle suite' disengaged |
| `0x10010aaf` | lance[ 2]   snd 168  'joining formation' |
| `0x1001124f` | computer[36] snd 601  'Narc Lock Aquired' |
| `0x10011268` | computer[37] snd 602  'Enemy has acquired Narc beacon lock' |
| `0x10017954` | computer[ 2] snd  73  'Shutdown sequence overridden' |
| `0x1001f798` | computer[28] snd  72  'Light amplification' engaged |
| `0x1002380b` | computer[17] snd  61  'External camera engaged' |
| `0x10035a7e` | computer[ 0] snd  59  'Heat level critical' |
| `0x10035c1e` | computer[13] snd   7  'Shutting down' |
| `0x10035d6c` | computer[ 3] snd   8  'Shutdown sequence initiated' |
| `0x10035de1` | computer[ 0] snd  59  'Heat level critical' |
| `0x100360f2` | computer[32] snd  58  'Atmosphere hostile : ejection aborted' |
| `0x10036124` | computer[12] snd   4  'Ejecting' |
| `0x1003637b` | computer[21] snd  65  'Enemy mech destroyed' |
| `0x10036389` | computer[23] snd  67  'Enemy aircraft destroyed' |
| `0x10036397` | computer[25] snd  68  'Enemy target destroyed' |
| `0x100363a5` | computer[22] snd  66  'Enemy vehicle destroyed' |
| `0x100363b3` | computer[23] snd  67  'Enemy aircraft destroyed' |
| `0x100363c1` | computer[23] snd  67  'Enemy aircraft destroyed' |
| `0x100364fa` | lance[ 6]   snd  30  'destroyed' |
| `0x1003803d` | computer[32] snd  58  'Atmosphere hostile : ejection aborted' |
| `0x1003805b` | computer[ 4] snd   9  'Self-destruct sequence initiated' |
| `0x1003a5c5` | computer[ 4] snd   9  'Self-destruct sequence initiated' |
| `0x1003a92a` | computer[29] snd  60  'Autopilot' engaged |
| `0x1003a955` | computer[29] snd  60  'Autopilot' disengaged |
| `0x1003b54b` | computer[38] snd 607  'Reactor, Sensors, and Weapons on-line' |
| `0x1003b611` | computer[26] snd  69  'Enemy power-up detected' |
| `0x1003b9d2` | computer[31] snd  56  'MASC' with suffix 0, on which the poster returns at once (`0x10010ABD`): never heard or shown |
| `0x1003b9ff` | computer[31] snd  56  'MASC' engaged |
| `0x1003bae8` | computer[13] snd   7  'Shutting down' |
| `0x1004f75f` | computer[18] snd  62  'Satellite link established' |
| `0x1004f7b8` | computer[17] snd  61  'External camera engaged' |
| `0x10065a59` | computer[20] snd  64  'Target is beyond inspection radius' |
| `0x10065d49` | computer[15] snd 103  'Friendly target identified' |
| `0x10065d57` | computer[16] snd 108  'Neutral target identified' |
| `0x10065d65` | computer[14] snd 102  'Enemy target of opportunity identified' |
| `0x10065e47` | computer[15] snd 103  'Friendly target identified' |
| `0x10065e55` | computer[16] snd 108  'Neutral target identified' |
| `0x10065e63` | computer[14] snd 102  'Enemy target of opportunity identified' |
| `0x1006a1df` | computer[27] snd  71  'Image enhancement' engaged |
| `0x1006bca7` | computer[ 7] snd  12  'Group fire' engaged |
| `0x1006bcbf` | computer[ 6] snd  11  'Chain fire' engaged |
| `0x1006c2b4` | computer[35] snd 600  'Nuclear Missile Launched' |
| `0x1006d21e` | computer[34] snd 599  'Jettisoning Ammo' |

## A spoken line is one voice, not two sounds

Read from `0x1000FEC0`, `0x10010329` and `0x100105C5` on 2026-09-07, after the
owner reported a lancemate's line going missing a few times and then several
copies of it starting milliseconds apart on the next order.

### The committer holds one voice and chains the tail onto it

`0x1000FEC0(head, tail, -1)` validates the pair — including a shuffle at
`0x1000FEF0` that promotes a lone tail to head, so a line with only a suffix
still speaks — and hands it to `0x10010329`, which:

```text
[0x100A65B4] = 0                                  /* the speaking voice */
if both clips resolve (0x10014554):
    handle = 0x10006687(head, ..., 0x64, 0x40, 0x2B11, &[0x100A65B4], 0x150)
    [0x100A65B4] = the voice that handle opened
    [0x102EC718](voice, 1, head)
    [0x102EC718](voice, 2, handle)
    [0x102EC718](voice, 3, tail)                  /* the tail, on that voice */
else if only the head resolves:
    the same enqueue, with the line's own +0x0C as the second argument
return [0x100A65B4] != 0
```

So a line is **one utterance on one voice**: the head plays, and the tail is
registered against the head's own handle through the middleware interface at
`[0x102EC718]`, beginning when the head ends.

### The pump stops what is speaking before it starts the next

`0x100105C5` runs the queue each frame:

```text
if [0x100A65B0] is null or [0x100A65B8] is set:   nothing
if head[+0x04] > 0 and head[+0x18] < 0x50:
    if [0x100A65B4]:  [0x102EC738]([0x100A65B4])  /* stop the speaking voice */
    [0x100A65B0] = 0x100106BC(head)               /* commit it, advance */
```

**That is why lines do not layer**: the next one to speak silences the current
one first.

### A line speaks **or** it prints — never both

Read from `0x10010340`–`0x10010355` and `0x10010529` on 2026-09-07, after the
owner reported the message bar carrying far more than the original's did and
asked whether a verbosity flag existed. One does, and it is not a verbosity
flag: it chooses between the two.

The committer's head is a two-way gate, and the two arms are exclusive:

```text
0x10010340:  if [0x100A623C] == 0                 /* the voice-slot array base:
                 or ([0x1008B8A8] & 2) == 0:         audio never came up      */
0x1001037A:      post the words, 0x32, 0x712 ticks
                 return                            /* and nothing sounds      */
0x100103A5:  enqueue the head, chain the tail
0x1001054E:  if neither clip resolved:  post the words
```

So the bar carries a chatter line **only when it could not be spoken** — the
option is off, audio is down, or the line has no clip. A line the player can
hear is not also printed.

**`[0x1008B8A8] & 2` is a user option**, not an internal flag. It has its own
setter and getter — `0x1000F65A` sets or clears the bit from its argument,
`0x1000F574` reads it back — sitting immediately beside the voice mixer object
`[0x1008B8A0]` that the line's enqueue uses, and `.data` opens the word at
`0x0B` with the bit set. It is the game's own speech toggle.

**The banners are a different path and are untouched.** *Exiting Mission
Area…*, the ending and the rest call the bar directly at priority `0x64`,
outside the committer, which is why the original's bar shows those and little
else. That is the shape the owner remembered.

`MissionRuntime::speech` carries the option and `commit_line` is the gate;
`MERCS_SPEECH=0` clears it, which puts the chatter back on the bar and silences
it, exactly as the original's toggle does.

**One diagnostic falls out of this.** Because the two arms are exclusive, a
chatter line appearing as *text* now means it did not speak — which is a
sharper signal than the old behaviour, where both happened and a silent line
looked identical to a spoken one.

### The line is enqueued exclusive, and centred

`0x10010451` and `0x10010504` hand `0x10006687` a different options word from
every other sound in the game. Laying the two calls side by side — the ordinary
builder `0x10007134` against the voice's — the arguments differ in four places:

| Argument | Ordinary sound | Spoken line |
|---|---|---|
| 5, the mixer object | `[0x1008B89C]` | `[0x1008B8A0]` |
| 6, volume | the caller's | `0x64`, full |
| 7, pan | the caller's | `0x40`, centre |
| 9, handle out | `-1` | `&[0x100A65B4]` |
| 10, **options** | `0x32` or `0x432` | **`0x150`** |

`0x150` is `EXCLUSIVE | 0x50`, and the exclusive bit is what makes the channel a
channel:

- the allocator **skips a resident holding it entirely** — neither taken nor
  stolen from — so a weapon or an explosion cannot cut a line off part way;
- a request carrying it is refused while another resident holds it, which is the
  serialisation itself. The pump frees the speaking voice before committing the
  next line, so a line that is meant to cut in still can;
- and because the priority comparison reads the resident's *signed byte* against
  the incoming *whole word*, `0x150` is 336 against any resident's 0, 10, 80 or
  100. **A line always finds a slot**, however busy the pool is.

The low byte is the caller's priority and the request path replaces it with the
policy's, so it is carried for fidelity and has no effect.

### What this project builds, and what it does not

`mercs_sim::audio::SpokenLine` is the pair, `MissionRuntime::spoken` carries the
lines a step committed, and the client's `SoundHost::speak` is the channel: it
frees the slot the previous line held, opens the head with
[`SPOKEN_LINE_OPTIONS`] at [`PAN_CENTRE`], and holds the tail for `service` to
start when that slot falls idle. The poll stands in for
`[0x102EC718]`'s callback, which this host has no equivalent of; the ordering it
produces is the same.

Before this, each clip was asked for as an independent sound the moment it was
posted. Two consequences and the owner flew both: *All points* spoke its two
pilots **simultaneously** rather than one after the other, and orders in quick
succession **layered**.

**The queue is not built, and that is a stated divergence.** `[0x100A65B0]` is a
singly-linked list through each entry's `+0x4F`, and the pump's decision to speak
now or wait reads a duration at `+0x04` and a priority at `+0x18` against `0x50`
— an entry layout only partly recovered. So a line supersedes the one speaking
here, where the original would sometimes have queued it behind. Recovering the
entry is what a session wanting the rest of this should start from.

## What this project builds, 2026-09-07

`mercs_sim::messages` carries all five tables verbatim, with the indices named
(`messages::computer::HEAT_LEVEL_CRITICAL` and the rest) so a call site reads
as words rather than as a number. `MissionRuntime::post_message(line, suffix)`
is `0x10010AB9`: it queues the message on `MissionRuntime::messages` for a
caller to draw and asks for both records' sounds **non-placed**, because the
computer is in the cockpit and not in the world. The client already drains the
sound queue, so a posted message is audible with no change on its side.

**Nine triggers are wired**, each where this project already had the event and
the module's own site is known:

- **`Jettisoning Ammo`** (`0x1006D21E`), in the jettison handler this project
  builds as `MissionRuntime::step_jettison`.
- **`Target is beyond inspection radius`** (entry 20, sound 64), from the
  target readout's out-of-range arm (`0x10065A55`), when an inspection is
  refused for range. **Entry 19, `Inspection successful`, has no caller**:
  the readout's in-range arm plays the HUD tone `0xF0` and swaps the
  readout's text for the target's contents. See
  [hud.md](hud.md), *The readouts*.
- **The whole shutdown sequence** — `Heat level critical`, `Shutdown sequence
  initiated`, `Shutdown sequence overridden`, `Shutting down` and `Reactor,
  Sensors, and Weapons on-line` — in the order read below, each latched as the
  original latches it, with the client's `O` key wired to
  `MissionRuntime::request_shutdown_override`.
- **The critical-hit vocabulary**, `Critical hit : ` with the component the
  equipment class names, from the switch read below.

**Inspection feedback was a client presentation choice from 2026-09-15 to
2026-09-18**, posting entry 19 on success after the owner reported the
computer saying *Target destroyed* on inspection. Re-reading the readout
(`0x10065990`) showed the module never posts entry 19: out of range speaks
entry 20, and in range sounds `MECHUDON` and shows the contents for 362
ticks. `BET73` is a 3 KB clip — the "beep" the owner then reported — against
`BET74`'s 20 KB. The client now follows the module.

### The shutdown sequence, read 2026-09-07

The order is the whole of it, and the first build had the middle two the wrong
way round — the warning was given at the moment the Mech had already shut
down, with no window to answer and nothing said when it went.

| # | Line | Where | When |
| --- | --- | --- | --- |
| 1 | `Heat level critical` | `0x10035DE1` | heat above `65.0` and rising |
| 2 | `Shutdown sequence initiated` | `0x10035D6C` | the overheat latch is taken — heat above `0x10087F00` = `80.0` with `+0xE40 & 4` clear |
| 3 | `Shutdown sequence overridden` | `0x10017954` | `OVERRIDE_SHUTDOWN` answered inside the window |
| 4 | `Shutting down` | `0x10035C1E` | the window elapsed unanswered |
| 5 | `Reactor, Sensors, and Weapons on-line` | `0x1003B54B` | the lifecycle's `OFF` arm, in the same block as the start-up cue |

**Line 2 is the warning, not the shutdown.** The same update stamps `+0xDBC`
and sets `+0xE40 |= 4` (`0x10035D10`–`0x10035D20`), which opens a window of
`0x43E` ticks — six seconds, `heat::SHUTDOWN_GATE_TICKS` — before
`0x10035BE6` lets the lifecycle reach mode `3`. Its cue is `0xFE` = `254`,
`MECOVHW1`.

**The override is `OVERRIDE_SHUTDOWN`, action 87, and the shipped
`GAMEKEY.MAP` binds it to `o`.** The handler `0x100272D9` sets
`[0x100A708C]`, and the player pass reads it at `0x10017903` under three
further conditions: the display state is not `3`, `+0xE40 & 4` is **set** (so
the key does nothing outside the window) and `+0xE40 & 8` is clear. It plays
`0xDE` = `222`, `MECBSOXX`, posts the line and sets `+0xE40 |= 8` — the bit
`0x10035BC4` tests to skip the shutdown entirely, which is
`heat::HeatState::shutdown_inhibited`.

**Line 5 is posted where the start-up *begins*, not where it ends**, read
2026-09-07 after the owner flew a restart and heard the line arrive well after
the reactor. The lifecycle dispatch's `OFF` arm (`0x1003B448`) sets `+0xDD4 =
1`, arms the timer, plays the start-up cue at `0x1003B539` and then, eighteen
bytes later at `0x1003B541`, tests `[ebp-8]` — the local-player flag the update
takes at its head, `0x1003A4B4`: `obj[+4] == [0x100AEA48]` — and posts index
`0x26` on the spot. The `STARTING` arm at `0x1003B558`, which is what reaches
`RUNNING` six to eight seconds later, sets `+0xDD4 = 2` and `[0x100AD36C] = 1`
(for any Mech, not only the player: the damage master flag, see
[damage-resolution.md](damage-resolution.md)) and **says nothing**. So the line and the reactor spinning up are one moment.

Two further conditions on it, both from the same block:

- **the local player alone**, as above; and
- **the `MECTURX2` path alone.** The arm chooses its cue on
  `0x1002A7C1(obj[+4]) == 1` with the local player's `+0x14 & 0x2000`, and that
  branch jumps to `0x1003B553` at `0x1003B519`, over the post. Only the
  fall-through at `0x1003B51B`–`0x1003B53E`, resource `0x10C` = `268`
  (`MECTURX2`), reaches the message. The player takes that path.

**And it opens every mission**, built 2026-09-18 at the owner's word. The
spawn path writes `+0xDD4 = 0` for every actor, the local player included
(`0x10038271`), so the player's first control update takes the `OFF` arm and
the line is said with the reactor spinning up at the mission's first tick.
This project used to spawn the player running and post the line from
`MissionRuntime::step_computer_messages` to cover the gap; the player now
spawns powered down in `mercs_assets::mission_runtime::assemble` and the
hand-posted line is gone.

### Enemy power-up detected, read 2026-09-18

Entry 26 has one caller, the lifecycle dispatch's **`RUNNING` arm**
(`0x1003B5A3`), and this project posts it nowhere:

```text
0x1003B5A3   RUNNING:  if actor.obj[+0x14] & 0x10:
0x1003B5BC                 obj[+0x14] &= ~0x10;  obj[+0x14] |= 0x2000
0x1003B5E6                 if 0x1002A7C1(obj[+4]) == 1                /* opposing */
0x1003B5F3                    and player.obj[+0x14] & 0x2000:         /* player up */
0x1003B611                     post 0x1A                    /* Enemy power-up detected */
0x1003B61E   SHUTDOWN: obj[+0x14] |= 0x10;  ...
```

`+0x14` is the actor's contact flag word (`mercs_sim::sensors::ContactFlags`).
`0x2000` is the **power bit**: set on reaching `RUNNING` (`0x1003B57F`) and by
this arm, cleared by the `OFF` arm (`0x1003B481`) and the destroyed arm
(`0x1003B680`), written nowhere else in the module, and authored on none of
the 469 shipped actor spawn records — so it opens clear and means *this
actor's reactor is up*. `0x10` is the power-down bit, set every update the
actor is in `SHUTDOWN`. The AI's state exit (`0x1000A5EE`) also clears it,
and writes `OFF` as it does.

So the line is said when an **opposing actor comes back to running with the
power-down bit still set, while the player is running**. That is a restart
the AI state machine did not begin: a heat shutdown, whose recovery writes
`+0xDD4 = 0` at `0x10035E42` without touching the bit. A group released from
a hold is not it — the release is a state exit, which clears the bit before
the start-up — and makes the start-up cue instead (below). *Inference*: that
this is the sound of an overheated enemy coming back is the reading's
consequence, not something the module names.

**Built 2026-09-18, with what it rests on.**

- **The spawn's flag reset** (`0x10051FD6`–`0x10052006`): every spawned
  actor, the player included, has `+0x14 = (flags & ~0x4007) | 0x10`, so it
  starts marked powered down. Applied in `mercs_assets::mission_runtime::assemble`.
- **An AI Mech's heat shutdown goes through its lifecycle**, as the player's
  already did: `SHUTDOWN` on the way down (`0x10035BF1`), `OFF` on recovery
  (`0x10035E42`), and the ordinary six-to-eight-second start-up after it.
  Taken on the heat's edges, so a Mech a dormant state shut down is not woken
  by a heat that never rose. An emplacement keeps its own switch.
- **The dispatch's arms on the flags**, `mission_runtime::step_lifecycle_flags`:
  the table above, with the running arm's line posted for an opposing actor
  while the player's power bit is set.

Measured over five minutes of six missions with the player standing, the
line was never said: the AI Mechs change state at their first update, which
takes the spawn's mark and restarts them before any is running, and none
overheated. So it is heard after an enemy's heat shutdown, which is rare.
The mark's other readers now see it too: until an actor's mark is taken the
player's sensors do not show it and no AI assignment takes it, which at a
mission's start lasts a single update for most actors — and for the
player, whose mark only the running arm takes, the whole start-up, and again
through a heat shutdown (*inference*, from the reader
`ASSIGNMENT_REJECTING_FLAGS` already recorded, that no AI will newly target a
shut-down player).

**The start-up cue reads the same bit**, and this project had it backwards
until the same day: an opposing actor's `OFF` arm plays `NONPSTRT` when the
player's power bit is set and **nothing** when it is clear
(`0x1003B4DE`–`0x1003B519`); every other actor plays `MECTURX2`. It was
read as a start flag that the player's own arm cleared, and tested as the
player being `OFF`. At a mission's start the two readings agree — everyone
starts together and the enemies are silent — but an enemy group released
while the player is running now plays `NONPSTRT`, where it played nothing.
Built as `mercs_sim::mission_runtime::step_lifecycle_flags`.

## What a lancemate actually says

**Moved, and corrected twice.** The reading that began here is now
[lancemate voices](lancemate-voices.md), which recovers the whole system,
pins the placement field it turns on and measures it over the corpus. Two
things this section said are wrong and are corrected there:

- it said `0x10010985` posts `LANCE[report]` to `ADDRESSEE[addressee]` for
  **two** of its eleven reports. It does it for **none**. Reports `0`, `7` and
  `8` reach that arm and a complete enumeration of the module's seven posting
  sites — by disassembly, and again by a byte-level scan for the call encoding
  — shows that no site passes any of the three. `LANCE` and `ADDRESSEE` are
  authored and wholly dead.
- the pilot voice table at `0x1008C9C0` holds **33** sets, not 32. The
  pointers run to `0x1008CA40` inclusive, the assignment's own bound check is
  `voice < 33`, and the archive holds 33 `PILOT*` resources. Set 32 is the
  player's own, which is why the two point records `.data` opens at `32`
  rather than `-1` are the player's slot and the one past it.

Seven of the eleven reports speak one of the addressee's own eight lines in
that pilot's voice; report 10's arm is compiled empty. Two of the seven are
built: a lancemate's kill and a lancemate's death. The rest wait on the
player's lance-command keys.

## The kill lines, and who they are really about

`0x10036370` dispatches through an eight-entry table at `0x1003653D` on the
victim's **raw actor class** less one, refusing anything above `7`. Set beside
the archive's own class assignment
([non-mech-movement-classes.md](non-mech-movement-classes.md)) the table reads
straight:

| Class | What the archive authors it as | Line | Words |
| ---: | --- | ---: | --- |
| 1 | every Mech, battle armour included | 21 | `Enemy mech destroyed` |
| 2 | aircraft, dropships, minelayers | 23 | `Enemy aircraft destroyed` |
| 3 | buildings, turrets, SAM sites | 25 | `Enemy target destroyed` |
| 4 | tanks | 22 | `Enemy vehicle destroyed` |
| 5 | aircraft **and submarines** | 23 | `Enemy aircraft destroyed` |
| 6 | nothing authored | — | — |
| 7 | nothing authored | — | — |
| 8 | `AIRCRFTC`, `DROPZ` | 23 | `Enemy aircraft destroyed` |

**The two silent classes are exactly the two with no authored chassis**, which
is the cross-check worth having: the silence is unreachable rather than a gap
someone forgot to fill. The one oddity is class 5, whose submarines are
announced as aircraft — the module's own conflation.

It posts **line 25**, not 24. Records 24 and 25 are byte-for-byte identical,
the same sound `68` and the same words, and nothing distinguishes them but
which site posts which; 24 has no posting site at all.

**And the announcement is not about your kills.** The scoring and the nine
tallies before it are — `0x1003614E` refuses them unless the killer is the
local player — but that refusal jumps to `0x1003625B`, the other tally block,
which falls through into the announcement. The only two conditions on the line
are the **victim's** group relation being `1` and the victim's class. So a
lancemate's kill is announced exactly as the player's is, and the player's own
death says nothing because the player's group is relation `0`.

Built 2026-09-07: `mercs_sim::messages::kill_line` is the table and
`MissionRuntime::announce_kill` is the post, from the death's own one-shot
mark.

**One line of the table is authored and never posted**: index 1, `Thermal
threshold has been exceeded. Shutdown sequence initiated`, sound `70`
(`BET8`). No site in the module posts it. It reads as an earlier draft of
line 2.

**The words and the clip are not the same text.** The owner, flying this,
reports the audio as *"reactor critical, shutdown imminent"*, *"emergency
heat shutdown overridden"* and *"reactor online, sensors online, weapons
online, all systems nominal"* against the table's `Shutdown sequence
initiated`, `Shutdown sequence overridden` and `Reactor, Sensors, and
Weapons on-line`. The string is what the message bar shows; the `BET*` clip
is what Betty says, and the two were written separately. Worth knowing before
someone "corrects" a string against what they hear.

### The heat lines, read 2026-09-07

Both are in the heat update `0x10035A9B`, both for the local player, and both
latched so they are said once rather than every update.

**`Heat level critical`** (`0x10035DE1`). The heat above `0x10087F08` = `65.0`
— `heat::CAUTION_THRESHOLD` — **and rising**, the net rate above `0x10087EF8`
= `0.0`. The original latches it in `[0x100AD33C]` and stamps the clock into
`[0x100AD330]`. The re-arm at `0x10035E93` wants **both** `0x2D4` ticks since
the stamp **and** the heat back below `0x10087F10` = `40.0`
(`heat::WARNING_THRESHOLD`); neither alone.

**`Shutdown sequence initiated`** (`0x10035D6C`). The update `+0xE40 & 4` is
set, guarded by `+0xE40 & 0x1000` — and that bit is cleared at the update's
own tail (`0x10035EE4: and ax, 0xefff`), so it is a **within-update** guard
against the arm being reached twice, not a latch across updates. The edge of
`HeatState::shut_down` is the same statement.

**`Shutting down`** (`0x10035C1E`) is the lifecycle reaching mode `3` after
`0x43E` ticks, and **`Shutdown sequence overridden`** (`0x10017954`) sits in
the player pass beside the override's own write at `0x10017966`. Neither is
built: this project models no `+0xDD4` mode and binds no override key.

### The critical-hit vocabulary, read 2026-09-07

`0x10036B7F`–`0x10036C66` is a two-stage switch — a byte table at
`0x10037B1F` indexing a jump table at `0x10037ADB` — on **`equipment_code /
100`**, which is the same quantity `0x10036AF9` computes and the same `< 66`
gate at `0x10036B03`. Flattened:

| Class | Component | Words |
| --- | ---: | --- |
| 0–3 | 22 | `LRM` |
| 4–6 | 23 | `SRM` |
| 7–9 | 24 | `streak SRM` |
| 10 | 25 | `machine gun` |
| 11 | 26 | `gauss rifle` |
| 12–15 | 27 | `LBX auto cannon` |
| 16–19 | 28 | `Ultra auto cannon` |
| 20 | 0 | `weapon destroyed` |
| 21 | 29 | `particle cannon` |
| 22 | 30 | `ER large laser` |
| 23 | 31 | `ER medium laser` |
| 24 | 32 | `ER small laser` |
| 25 | 33 | `large pulse laser` |
| 26 | 34 | `medium pulse laser` |
| 27 | 35 | `small pulse laser` |
| 28 | — | *the default arm: silent* |
| 29 | 3 | `anti-missle suite` |

The arm is reached only for the local player (`0x10036B67`) and only when the
handler's fifth argument is zero (`0x10036B55`, `[ebp+0x18]`) — so the sweep a section's
destruction runs over its own components says nothing, which is what stops a
leg coming off from reciting its whole loadout. **After the class's line
and `MECCHIN1` (lifecycle 2 only), the arm always posts `COMPONENT[0]`,
*Critical hit : weapon destroyed*** (`0x10036C8F`; 8-bit `0x10027F62`),
whatever the lifecycle: two lines for every weapon critical the player
takes. Missing from this project until 2026-10-02.

**The equipment families are the other half** and are not read: the arms at
`0x1003739A`–`0x10037974` post components 4–12 (`jump-jet exhaust port`,
`heat-sink`, `life-support`, `engine`, `gyro`, `sensors`, `leg`, `hip`, `arm`)
from the installed-equipment branch, whose own family effects this project
also does not build.

**Not built yet**, and each is a known event in this project waiting for its
post:

- ~~`Chain fire` / `Group fire`~~ — **built 2026-09-11**: `TOGGLE_GROUP_FIRE`
  flips `[0x100A1128]` at `0x1006BC88` and posts entry 6 or 7 with the
  *engaged* suffix. Which line goes with which state is the module's own and
  reads the opposite way round from the usual names; see
  [weapons and projectiles](weapons-and-projectiles.md), *The weapon block's
  other five*;
- ~~`MASC`~~ — **built 2026-12-23** (`RULE` 147, [MASC](masc-timing.md)):
  *engaged* when the key engages it, and nothing when it goes off;
- `Autopilot`, `Image enhancement`,
  `Light amplification`, `Satellite link established`, `External camera
  engaged` — all keyed to state this project has or does not model yet;
- the lancemate reports, which want the AI's order path;
**The message bar is built**, 2026-09-07, and the words are drawn.
`0x1001037A` and `0x1001054E` post the joined words at priority `0x32` for
`0x712` ticks — ten seconds — from the same committer that plays the clips.
The search that had failed was for a blit naming `MBAR`, `MSGBAR` or
`MSLIDE`; nothing in the module names a shape by string, and the bar's plate
is base identifier `0x34` — 52, which *is* `MSGBAR` — plus the resolution
index, the same indirection every HUD shape uses. See
[message-bar.md](message-bar.md).

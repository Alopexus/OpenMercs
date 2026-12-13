# bet2's friendly tank: a tuning sheet

For the owner's own tuning session (stage 13, Q1: "I'll run a tuning
session on this specific detail myself ... just ensure that I have all of
the details that I need"). Everything here is built and on `main`.

## What you are tuning

bet2scn1's friendly MBT (group 4) has secondary objective record 2
("Assist Draconis Forces"): it succeeds when all three LBTs (group 2) die
with the tank alive. Its order (record 2, to marker 9, by your start) comes
at about 31 s, when its timed record 1 runs out. Three rules shape the
fight, each with its own lever:

| Lever | Values | What it does | Built default (since RULE 79) |
| --- | --- | --- | --- |
| `MERCS_TANK_DRIVE` | `held`, `ordered`, `fighting`, `armed`, `armed:0.25`, `armed:0.5`, `armed:0.75`, `split` | `held`: both originals (it never leaves). `ordered`: leaves at 31 s, holds fire. `fighting`: leaves and fires its turret on the rounds its fight left (often none). `armed` (or `on`): its bins refilled to its built rounds as it leaves. `armed:<f>`: refilled to that share of its built rounds (quarters), never below what it has. `split`: as `fighting`, and its fight turns on a second LBT at half its rounds | Classic `armed:0.5`, Enhanced `split` |
| `MERCS_TANK_ARMOUR` | `authored`, `doubled`, `on`, `rear:<x>`, `<n>` | `authored`: its chassis' own (rear 0 on five of eight sections). `rear:<x>`: every section's rear set to its front, then front and rear times x, to the nearest quarter (0.25-24). `on`: `rear:4`, both presets' at RULE 75-78. `<n>`: front and rear times n (2-127) | Classic `rear:1.75`, Enhanced `rear:5.25` |
| `MERCS_LBT_FLEE` | `authored`, `never` | `authored`: a disarmed LBT withdraws (both originals). `never`: bet2's three LBTs stay in the fight | `never` |

Its weapons: an AC10 (20 rounds, 450 m) and a small laser (90 m). Its fight
before the order spends the AC10's rounds; on its way the LBTs trail it at
120-200 m, out of the laser's reach, so its turret on the move depends on
the refill.

Code: `crates/mercs-sim/src/bet2_tank.rs` (the drive, the armour, `rearm`,
the ration), `crates/mercs-sim/src/bet2_lbts.rs` (the LBTs' flee), the
levers in `crates/mercs-client/src/campaign.rs` (`TANK_DRIVE_LEVER`,
`TANK_ARMOUR_LEVER`, `LBT_FLEE_LEVER`), the stored values in
`crates/mercs-campaign/src/ruleset.rs` (`TankDrive`, `TankArmour`,
`LbtFlee`: the columns to change once you settle). Records: ADR 0093
(sections 8, 9, 9b), earlier test records (with R15r's and R15s's
addenda), `r15t.json`, `r15u.json`.

## Flying it

`Fly-Wave5Stage13.ps1 -Scene bet2scn1` (`-Case E` or `-Case C`) with
`-TankDrive <value> -TankArmour <value>` (and `-LbtFlee authored` for the
originals' LBTs). The client's log says "bet2 tank: drive ..., armour ..."
and "bet2 lbts: flee ...". Every flight ends with "mission: ENDED" and the
records' results.

## Measuring it without flying

The instrument runs the client's own mission build with no window, a
scripted pilot, and prints the tank's armour, every death and the
objective, per run:

```
MERCS_PRJ=<MW2.PRJ> MERCS_R15_PLAYER=seek MERCS_R15_PRESET=enhanced \
MERCS_R15_DRIVE=split MERCS_R15_ARMOUR=rear:5.25 \
MERCS_R15_LBT=never MERCS_R15_TICKS=54300 \
cargo test -p mercs-client --release --locked r15_bet2_s_tank_against_a_player -- --ignored --nocapture
```

(`crates/mercs-client/src/sheet_collision/r15_tank_tests.rs`; run alone;
about 10 s a run.)

- `MERCS_R15_PLAYER`: `seek` (heads for the tank at your pace, fights the
  LBTs), `ignore` (walks your nav route, fires at nothing), `idle` (stands
  at the start), `win` (fights group 1 first, then the LBTs, then group 3),
  `asflown` (your recording, `MERCS_R15_FLIGHT=<file>`, with the trial
  rules laid over it).
- `MERCS_R15_PRESET`: `enhanced` or `classic`.
- `MERCS_R15_DRIVE` (`held`, `ordered`, `fighting`, `armed`,
  `armed:<f>`, `split`), `MERCS_R15_ARMOUR` (`rear:<x>`),
  `MERCS_R15_LBT`: the trial's rules. `MERCS_R15_SPLIT=<rounds>` turns its
  fight at that many rounds left under any drive; `MERCS_R15_REFILL=<f>`
  is an older trial refill.
- `MERCS_R15_TICKS` the run **in ticks**, 181 a second (54300 is 300 s;
  the default 43440 is 240 s); `MERCS_R15_TRACE=1` prints every actor and
  record as it changes. Every tank shot prints a `#shot` line: its target
  and the rounds left.
- Others for finer control: `MERCS_R15_THROTTLE` (the pilot's pace, default
  1), `MERCS_R15_ENGAGE` (metres at which it turns on an LBT, default
  450), `MERCS_R15_VOLLEY` (seconds between alpha strikes, default 4),
  `MERCS_R15_AMMO=<k>` (its bins times k from the start).

The sweet spot you set (stage 12): alive when you arrive at your pace (at
about 90 s) with a margin, lives once helped, dies when ignored. Check each
candidate with `seek` and `ignore` (or `idle`), in both presets.

## What has been measured (R15u, LBTs never fleeing)

Armed with its whole load, it lives at every factor x1-x2 in both presets,
helped or ignored (under Enhanced its turret kills all three LBTs by 56 s:
what you saw). Rationed, deaths in seconds (helped / ignored):

| Factor, ration | Enhanced | Classic |
| --- | --- | --- |
| x1.25, half | lives / 154.7 | 83.1 / 83.1 |
| x1.5, quarter | lives / 158.8 | lives / 420.0 |
| x1.75, half | lives / 155.5 | lives / 160.7 |
| x1.75, quarter | lives / 158.5 | lives / 150.3 |
| x2, half | lives / 161.5 | lives / 398.2 |

Results are not monotonic in the factor (the fight runs close), so check
each value in both presets. The full table is
`<imports-share>\remake\world\r15u\evidence-2\sweep-*.txt`.

## Settled (RULE 79, 2026-10-25)

Your session: dead when ignored at about 150 to 160 s, alive when you
arrive, never winning alone; the first LBT's death at 16 s is fine ("fairly
standard for a tank with an AC10"), and your idea to split the AC10 half
into one LBT, half into a second, so all three are left for you.

- **Enhanced: `split` at `rear:5.25`.** Ignored it dies at 154.5 s with all
  three LBTs alive; helped it lives (2188 of 2804 when you arrive at 88.6
  s) and the objective succeeds at 169.5 s. At three quarters of your pace
  (104.5 s) it still lives.
- **Classic: `armed:0.5` at `rear:1.75`** (no split). Ignored it dies at
  160.7 s, the first LBT dead at 16.2 s; helped it lives (693 of 934) and
  the objective succeeds at 141.2 s.

The split costs armour: the first LBT takes 16 of the 20 rounds, so ten
and ten kill neither, all three chase it, and x1.75 dies at 53 s. With any
rounds back on its way the first LBT still dies at about 35 s, hence no
refill. Split, no rounds back (seconds; kills = LBTs it destroys alone):

| Factor | Enhanced ignored | Enhanced helped | Classic ignored | Classic helped |
| --- | --- | --- | --- | --- |
| x4.5 | dies 87.2 | dies 89.2 | dies 401.6, kills 2 | lives |
| x4.75 | dies 153.3 | dies 89.2 | dies 409.5, kills 2 | lives |
| x5 | dies 147.6, kills 0 | lives | dies 149.2, kills 1 | lives |
| **x5.25** | **dies 154.5, kills 0** | **lives** | lives, kills 3 | lives |
| x5.5 | lives 600 s | lives | dies 424.6, kills 2 | lives |

Classic's laser kills LBTs alone at about 102 to 112 s at every split
factor, which is why Classic stays unsplit. Every run, with its script and
the per-shot logs: `<imports-share>\remake\world\bet2-tuning\`.
ADR 0093 section 10 has the places the version touches.

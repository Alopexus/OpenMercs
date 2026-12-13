# ADR 0037: Neutral actors leave the player's side alone (withdrawn)

- Status: **Withdrawn**, 2026-09-23, the night it was built (`fb28a45`,
  reverted). The owner was certain the original never has its instructor
  attack the trainee, and a further read found why: **the mission records'
  assignment mode** sets order flags that switch the reactive search off, and
  every record of the training groups carries it. This project had not
  carried the mode. With it (`f30b82c`) no neutral hunts the player in any of
  the seven scenes that field one, with no rule needed, so this departure had
  nothing left to do. See [AI transition rules](../behavior/ai-transition-rules.md),
  *The record change*. Saves written while it was built (`RULE` version 4)
  still load; the byte is read and discarded.
- Kept as the record of the investigation below, which the recovery answers:
  its *Context* is right about the selector and wrong about where the
  passivity had to be.
- Relates to [ADR 0035](0035-ai-holds-fire-when-the-world-is-in-the-way.md)
  and [ADR 0036](0036-ai-mechs-keep-clear-of-burning-wrecks.md), the other
  AI departures of the same day.

## Context

On a new linear career's first flight, `Novice1` on `tra1scn1`, the owner saw
the drill instructor (Dead-eye) and the three other Mechs attack the player
at once.
The briefing is a patrol: *"You and your drill instructor, Sergeant Unther,
will patrol the area around the DropShip"*, four nav points and a return, pay
none. The scene fields no opposing group at all, so the player is the only
thing a hostile search there can find. The same happens in every
training mission: measured over a minute with the player standing still, the
instructor engages the player on `tra1scn1` through `tra4scn1`, and on
`tra1scn1` all four do.

Every one of those actors is **neutral** (`STAR` allegiance 2). The archive has
ten neutral group records, in seven scenes: the instructor in each of the four
training missions, `tra1scn1`'s three other Mechs, and groups in `gra1scn1`,
`out3scn1` and `sig3scn1`.

The hostile selector `0x4201` is recovered and this project reproduces it.
The candidate walk `0x1000AA2F` skips a candidate when `0x1002A83A` finds it on
the caller's own side or when its relation `0x1002A7C1` is 2 (neutral).
`0x1002A83A` compares the two group records' allegiance fields, which the
`STAR` loader `0x10070145` copies verbatim, and nothing in single player
rewrites (the other writer, `0x100739F9`, runs only in multiplayer). The
reactive condition (opcode 7, `0x10009B73`), its search `0x100098FF`, the
resolver `0x1000A168`/`0x10067668` and the live-actor validator `0x10067128`
(called with option word 0) add no caller-side allegiance test. The ranges are
authored (500 m here). So, **as read, a neutral caller's hostile set holds the
player's side**, and what keeps the original's instructor from shooting his
trainee, if it is anywhere in code, has not been found.
[BWD STAR](../formats/bwd-star.md) recorded the same asymmetry and the same gap.

## Decision

**Under Enhanced, a neutral actor does not pick a player-aligned actor as a
target on its own.**

- Only the hostile selector's candidate test changes, and only for a neutral
  caller: a player-aligned candidate is left out. The opposing side is still
  in its set, so the instructor fights pirates as before: on `tra4scn1` he
  engages the opposing Mechs and they him.
- Retaliation is a separate test (a candidate already attacking the caller,
  on a different side) and is unchanged, so a neutral fired on still answers.
- A player-aligned or opposing caller is unchanged, so an enemy still hunts
  the player.

## Consequences

- `Rules::neutral_stance` (`NeutralStance::HuntsEveryone` for Classic,
  `SparesPlayerSide` for Enhanced), an options-page checkbox, and
  `MERCS_AI_NEUTRALS=classic` for a flight.
- The career save's `RULE` chunk is version 4, appending the setting after
  ADR 0036's. Versions 1 to 3 are exact prefixes, and a setting an older save
  lacks takes its preset's column, so no save changes preset on loading.
- `StandIns::neutrals_spare_player_side` and `Caller::spares_player_side`
  carry it; the stand-in is **off in every test harness**, so the soak does
  not move.
- Tests: `a_neutral_spares_the_player_side_only_under_the_rule` in
  `mercs-sim`; in `mercs-client`'s archive suite,
  `the_first_training_mission_leaves_the_player_to_the_patrol` (the owner's
  launch: nobody hunts the player under the rule, all four do under the
  control) and `a_neutral_instructor_still_fights_the_opposing_side` on
  `tra4scn1`.
- If the original's passivity is ever found in code, this rule should be
  compared against it and retired or reshaped to match.

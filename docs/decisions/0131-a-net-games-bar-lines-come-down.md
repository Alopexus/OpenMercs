# ADR 0131: A net game's bar lines come down

- Status: **Built**, 2026-11-03, unflown. **Not a departure**: the
  original takes every line off its bar when it runs out, and the network
  client's copy had stopped doing so. Both presets (the owner, through the
  orchestrator, 2026-11-03: "Classic too").
- The owner's flight finding, 2026-11-03 (round two's build `0083b769`,
  `Fly-Fleet.ps1 -Net -Map FRE2 -BotTest leave`): "The 'Bot1 Exited the
  Game' message never goes away though, we'll want to have that message
  expire after a bit. Same goes for any other message mid-game. They should
  only be on screen for a moment."

## Context

The message bar (`mercs_sim::message_bar`,
[`docs/behavior/message-bar.md`](../behavior/message-bar.md)) holds two
lines, each with the tick it comes down on: the post sets it to the clock
plus the caller's duration (`0x10042D4E`), and the draw clears a slot whose
time has come (`0x10042F08`, `jge`; `0x10042FAF`). **Every caller the
original has gives a duration**, and every mid-game one is `0x712`, 1,810
ticks: the computer's lines, a diagnostic, and the network's two, *'%s'
exited the game.* (`0x100208AB`, `0x10020B67`) and a remote Mech destroyed
or resurrected (`0x10021376`), both at priority `0x50`. Nothing in the
original keeps a line until it is replaced except the viewpoint hold's
`0x58610`, at a mission's end.

**Single player** steps the bar in `MissionRuntime::step` for every
pilot's bar (`message_bar_mut(p).step(tick)`), so a printed line is up for
1,810 ticks, 9.94 s at the step's 5,494 microseconds
(`a_printed_line_comes_down_after_ten_seconds_of_steps`, mercs-sim).

**The network client's copy is presented, not stepped**
(`NetPlay::present` in `crates/mercs-client/src/net_play.rs`): it sets the
copy's clock from the prediction and posts on its bar (who exited, at
`0x50` for 1,810 ticks as the original did; the pilot's ending and the
match's end at the banner's `0x64`; a computer line the server tells), and
nothing ever called the bar's step. So every line it posted stayed until
another line took its slot: the owner's *'Bot1' exited the game.* for the
rest of the match. Under the Enhanced HUD, which shows only the net game's
own lines (`NetPlay::own_line`), the same: the line was on the runtime's
bar, never stepped.

## Decision

1. **The copy's bar is stepped at every presentation**, after the frame's
   posts, at the copy's clock (`runtime.message_bar.step(runtime.tick)`):
   what single player's step does for it. Every mid-game line now holds the
   bar for the duration its post gives, the original's 1,810 ticks (9.94 s),
   in both presets and under both HUDs. The durations are unchanged.
2. **The match's end and its result** hold the bar for the original's
   ending banner's thirty seconds (`0x1536`,
   `mission_end::EXITING_BANNER_TICKS`; `MATCH_END_LINE_TICKS`), past the
   window's ten-second hold after the end (`ENDING_HOLD`), so the result is
   on the bar until the window closes. At the voice's 1,810 ticks they would
   come down 56 ms before it. The pilot's own ending lines (*Your Mech is
   down.*, *Press Space to fly again.*) keep the voice's ten seconds, as
   they always had in their post.
3. **The client prints its bar as it changes** (`net: bar: tick N: top
   "...", bottom "..."`), a line a change, so a run's log shows each line go
   up and come down.

## Consequences

- *'Bot1' exited the game.* is up for ten seconds and goes, as a computer
  line is in single player. Ten seconds is the original's; whether that is
  "a moment" is the owner's to say. A shorter time would be an Enhanced
  departure in the durations, not in this fix.
- *Press Space to fly again.* now comes down after ten seconds while the
  offer stands; the offer itself is unchanged (Space still regenerates).
- Single player is untouched: no line of its path changed.

## Seen working

A net game from the lane's debug build as `Fly-Fleet.ps1 -Net -Map FRE2
-BotTest leave` starts one (server on `127.0.0.1`, FRE2, Enhanced rules,
Bot1 flying 60 s, Bot2, the client under the Enhanced HUD), the client's
`net: bar:` lines:

```text
net: bar: tick 4303: top "Controller connected: vJoy Device", bottom -
net: bar: tick 5579: top -, bottom -
net: 'Bot1' exited the game.
net: bar: tick 12612: top "'Bot1' exited the game.", bottom -
net: bar: tick 14422: top -, bottom -
```

*'Bot1' exited the game.* up at tick 12,612 and down at 14,422: 1,810
ticks. (The controller notice went up on the copy at tick 3,289, before
its first presentation, and came down 1,810 ticks after that.) Under the
recovered HUD, with the server ending the match at 120 s (`--end-after`):

```text
net: bar: tick 12488: top "'Bot1' exited the game.", bottom -
net: bar: tick 14298: top -, bottom -
net: the match ended (Host)
net: bar: tick 22211: top "The match is over: the host ended it.", bottom "A tie at 0: You, Bot1, Bot2."
```

and nothing after: the end's two lines stayed until the window closed on
its own ten seconds later.

**The control**, the same build with the copy's step skipped (a private
exe, not committed), Enhanced HUD, the same run: the owner's finding.

```text
net: bar: tick 5413: top "Controller connected: vJoy Device", bottom -
net: bar: tick 12525: top "Controller connected: vJoy Device", bottom "'Bot1' exited the game."
net: the match ended (Host)
net: bar: tick 22209: top "The match is over: the host ended it.", bottom "A tie at 0: You, Bot1, Bot2."
```

Neither line came down: the exited line held 9,684 ticks (53 s) until the
match's end cleared the bar, the controller notice 16,796 (92 s). The tests: `a_mid_game_line_comes_down_and_the_result_stays`
(mercs-client) and `a_printed_line_comes_down_after_ten_seconds_of_steps`
(mercs-sim, single player's control: 1,810 ticks).

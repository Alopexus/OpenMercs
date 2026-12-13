# ADR 0134: A net game's lines in a band of their own under the Enhanced HUD

- Status: **Built**, 2026-11-03, unflown; **for the owner's look before it
  is final**. Presentation only, the Enhanced HUD only; no RULE. The
  recovered (Classic) HUD is untouched.
- The owner, 2026-11-03 (the fleet report's question 3, "Move them
  somewhere of their own under Enhanced?"): "Yes, I'll need to take a look
  at them, but we will want them to occupy a space of their own."

## Context

A net game puts these lines on the HUD (ADR 0116, 0127, 0131):

| Line | Where it came from | Under the Enhanced HUD before |
| --- | --- | --- |
| `Kills: N` | `HudState::kills` (a net game's alone) | the recovered element 29, the recovered font, at the frame's top left |
| *'Bot1' exited the game.* | `NetPlay::post_notes`, the bar's slot 0 or 1, 1,810 ticks | the recovered message bar |
| *Your Mech is down.*, *Press Space to fly again.*, *Seated again: fly.* | the pilot's ending, the bar | the bar |
| *The match is over: ...* and the result | the match's end, the bar's two slots, 30 s | the bar |

Under the Enhanced HUD the runtime's bar is emptied except for the lines
the network client posted (`Client::hud_original`, `NetPlay::own_line`),
and those were drawn by the recovered HUD's pass (`hud_original::draw_on`
draws the bar outside every gate, and element 29 in the running set): the
bar's plate across the frame's top, its top line over the compass tape,
its bottom line along the frame's foot (the night's strip
`<lane-scratch>\net-a\strip-st4-enh.png`). The client's other notices
(a refusal, a lost connection, a watcher's seat, the server unreachable)
are a window of their own (`net_notice`) before or after the match, never
on the HUD. A silent pilot changes the radar, not a line. A computer line
the server tells (`told::present`) is not one of the network client's own
and stays off the Enhanced HUD, as single player's computer lines do.

**In a headset** none of these lines appeared under the Enhanced HUD: the
VR status HUD is the Enhanced HUD's canvas alone (`vr_hud::draw`,
`enhanced_hud::draw_vr_placed`), which never drew the bar.

## Decision

1. **A band under the compass** (`enhanced_hud::net_lines`), drawn in the
   Enhanced HUD's face, about the frame's middle, in a 1080-line frame's
   units: the kills (`KILLS 1`, the word dim and the count lit, on a ground
   156 to 178), then the bar's top line (183 to 213) and its bottom line
   (215 to 245) on rows of their own, each on a ground as wide as its words
   (the mode indicator's ground colour, no frame). The band sits under the
   cockpit mode's indicator (its foot at 149) and over LOCKED ON's box
   where MISSILE stacks it (its top at 254). A line is at most 800 wide,
   its words shrunk to 15 and then cut with an ellipsis: inside the
   compass's ground (944) and, at 16:10, clear of the lance list's right
   and the target card's left.
2. **Only in a net game**: the band is drawn where the HUD carries a kills
   line (`HudState::kills`, set by the network client alone), so single
   player's Enhanced HUD is drawn as before.
3. **The kills in the running set alone**, as element 29 is; the bar's
   lines always, and **before the Mech-destroyed gate** (the HUD torn and
   gone draws nothing else): *Your Mech is down.* is read with the Mech
   gone, as the recovered bar is.
4. **The recovered pass leaves them** under the Enhanced HUD
   (`net_lines::recovered`, applied where `compose_tail` draws the
   recovered HUD): its bar and element 29 draw nothing there. The full
   map (radar mode 4), which draws no Enhanced HUD, keeps the recovered
   bar as before.
5. **In a headset the band rides the compass's plane** (a second
   `Element::Compass` group on the VR canvas, N20): under the owner's
   placement (`final-2026-10-14`) the compass is fixed in the cockpit 20
   degrees over the reticle's rest, and the band stands under it there as
   on the flat screen, not on the head-locked centre plane (which the dash
   glance fades). Where the cockpit's mode puts the compass off the HUD,
   the band goes with the centre.
6. **The lever `MERCS_NET_LINES`**: `compass` (the default) or `bar` (as
   before: the recovered bar and element 29, for comparing in flight;
   through `Fly-Fleet.ps1 -Levers @{ MERCS_NET_LINES='bar' }`). A band
   over the console's foot was built and left: at 16:10 the lock's ring
   round the reticle reaches down to 748 and the radar's marks up to 790,
   and the collision test failed there in both cockpit modes.

## Consequences

- The lines no longer cover the compass, and they stand where the eye
  rests ahead, under the bearing. They are smaller than the recovered
  bar's at a low resolution (22 lines of 1,080, 12 pixels at 960 by 600),
  as the rest of the Enhanced HUD is.
- The recovered HUD's result line running under the radar's range figure
  (the night's report) is the recovered HUD's and unchanged.
- The kill lines the server tells (`told::present`) still do not show
  under the Enhanced HUD (spoken only); left as it was.
- The target's box and its name are marks on the world, not elements, and
  can cross the band as they cross the compass.
- In a headset at 1,024 pixels an eye the band's words are as small as the
  compass's numbers; whether the band wants drawing larger there is the
  owner's to say after a look.

## Seen working

**The tests** (`enhanced_hud`): `a_net_games_lines_collide_with_no_element`
draws every element at each of the ten frame sizes the Graphics page
offers (960 by 600 to 3840 by 2160), in both cockpit modes with the mode's
indicator up, both Mech cards, the lance list and its objectives, the
weapons table, MISSILE and LOCKED ON stacked and SHUTDOWN, at both phases
of the blink, and finds no instance of the band (the kills, the match's
end over a sixteen-pilot result) meeting an instance of theirs, nor the
widest a line can be; the control, the recovered bar's top row, meets the
compass at every size. It failed twice on the way, as it should: rows 15
lower met LOCKED ON's box by a pixel at 960 by 600, and the band over the
console met the lock's ring and the radar's marks. With them
`the_net_lines_are_a_net_games_alone` (nothing without a kills line;
nothing where the bar keeps them; with the Mech down the lines and not the
kills), `the_recovered_hud_leaves_the_net_lines_to_the_enhanced` and
`in_a_headset_the_net_lines_ride_the_compass`.

**Net games from the lane's debug build** (`<lane-scratch>\net-lines\stills.sh`:
a loopback server on bet1scn1, four pilots, the client flying a recorded
flight toward actor 513, which the server leaves one hit from death, Bot3
leaving after 40 s, the match ended by the host at 180 s; the Active
cockpit, Enhanced HUD), at 1920 by 1080 and 960 by 600, the band and
`MERCS_NET_LINES=bar` from the same build. The client's bar, 1920 by 1080:

```text
net: bar: tick 16698: top "'Bot3' exited the game.", bottom -
net: bar: tick 18627: top -, bottom -
net: bar: tick 32629: top "The match is over: the host ended it.", bottom "A tie at 0: You, Bot1, Bot2, Bot3 (left early)."
```

and the server's `kill: Client (slot 0) destroyed actor 513 (+1 on his
kills line) at tick 23396`. The frames show *'Bot3' exited the game.*
under `KILLS 0`, then `KILLS 1`, then the end's two lines under it, the
compass clear throughout; under the bar's place the end line runs over the
compass tape (at 960 by 600 its end is under the tape) and `Kills: 1`
stands on the cockpit's dash. Sheets: `compare-1920x1080.png`,
`compare-960x600.png`. In the headset's mirror (`MERCS_VR=stand-in`, the
flight's case H levers) the band stands under the compass's heading box,
the kills and the end's lines seen (`vr-mirror-left-eye-result.png`,
`vr-mirror-result-zoom3.png`). The CPU review
(`the_net_lines_review`): `review1\net-lines-<size>-<mode>.png`, Quiet's
cards up.

(Here the kill went on his kills line and the result still read a tie at
0: the server counted actor 513 on the kills line but not in the score.
That is the scoring's, ADR 0116, not this record's.)

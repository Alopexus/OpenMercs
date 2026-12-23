# ADR 0330: A mission takes the lancemates its briefing allows, and MAS7's stand clear of the player (RULE 156)

Status: built, unflown (2026-12-24). **Both presets.** Two parts:

- **Who flies** has no `RULE` version: the lance is settled before the launch and written in it, so a recording, a
  mission in a save and a co-op match already hold who flew.
- **Where `MAS7CAM1`'s lance stands** is `RULE` version 156, one byte appended after 155's, `Rules::scene_formations`,
  0 `Authored`, 1 `Standard`, both columns 1: a recording made before it replays the start it had.

## The reports

Three players: "If you bring lancemates on MAS7CAM1 you spawn on top of one of your lancemates and can't move."
"SIG3CAM1 lets you use your entire lance and the mech you select, which apparently shouldn't be what happens for this
mission based on what the original game did." "Lancemates shouldn't load in on Solaris missions."

## What the original does

Every scene's briefing resource authors a limit on starmates (`SDSC` `+0x14`,
[hired aerotech pilots](../behavior/hired-aerotechs.md)):

| Limit | Scenes | Which |
| ---: | ---: | --- |
| 0 | 14 | mcc4, out1, out2, out3, sig2, sig3, sig4, sol1 to sol6, spa3 |
| 1 | 15 | big1, buz1, dom1, dou1, dow2, iva5, med1, mou1, myb1, rec1, rec2, rev1, rog1, sur1, wou1 |
| 3 | 38 | |
| none authored | 41 | out4 and the generated contracts' scenes |

As its duty screen opens, a lance over the limit loses its aerotech, and if that is not enough every wingman's Mech is
unassigned, unsaid; after that the way on is refused with *You can assign only %d starmates for this mission* while the
lance is over it. The linear career is held to it too. This project read the limit for the hired aerotech alone and
launched three lancemates everywhere.

**The player's own Mech flies `SIG3CAM1`** in the original: `sig3scn1` includes `userstar`, the player's place the
shell fills. Only `mcc4scn1`, `out3scn1`, `sig2scn1` and `sig4scn1` do not, and the shell names the same four where it
keeps an ejected player's Mech (`0x1001DD8D`). Nothing changes there.

## The decision

- The launch takes the first lancemates in crew order that the mission allows, on every scene that allows none or one.
  Where it allows three, or authors nothing, the lance is three, as before.
- **Nobody is unassigned and nothing is refused.** A full lance launches with those who are allowed. The others stay
  aboard with their Mechs, and are paid as any crew member who does not fly is.
- **It is said before the launch**: the contract's terms (*Lancemates none*, *one*), on the board, at the departure and
  in the briefing; and *This mission allows one lancemate: X stays behind.* on the briefing's lance and on PERSONNEL,
  on the desktop and on touch.
- **In co-op the other players always fly.** The limit is over the company's own AI pilots alone, after the players
  have their places.
- Instant Action and MercNet keep their own rules.

`mercs_campaign::lance_limit` holds all of it: `lancemates` says what a limit gives.

## MAS7CAM1's start

`MAS7CAM1` flies `wou1scn1`. Its star record names every group's formation, `Star`, and the scene does not include
`formatns`, the resource that defines it, in the DOS release and in both of Titanium's archives. It is the only scene
of the 108 that does not. Both builds' lookup fails without a word and leaves a member on the group's marker, so in the
original a wingman starts inside the player too.

| `wou1scn1`, metres from the player at the start | first mate | second | third |
| --- | ---: | ---: | ---: |
| before | 0 | 0 | 0 |
| after | 120 | 120 | 240 |

Before, the first update also threw the player 17 m off his marker. Under `Standard` a scene that does not load
`formatns` has it as well (`mercs_assets::groups::load_standard_formations`). The enemies of that scene are groups of
one and stay where they were.

**Every other start is clear.** Each of the 108 scenes was launched in both presets with the largest lance it takes and
with three, everybody in an Atlas (collision radius 8.1 m): no member of the player's group stands within another's
radius or any other ground actor's (`crates/mercs-session/tests/lance_starts.rs`). The four
scenes that bring their own player seat a co-op crew by a table of their own
([ADR 0222](0222-the-co-operative-campaign.md) §12); out3's put two Atlases 15 m apart, 1.2 m into one another, and
its three places are now 17 m or more apart.

## To put it back

`MERCS_SCENE_FORMATIONS=authored` for `wou1scn1`'s start. For the limit, `lance_limit::lancemates` answering
`LANCE` for every scene.

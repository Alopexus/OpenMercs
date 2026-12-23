# ADR 0324: A mission goes on when the DropShip it waits for is lost (RULE 152)

Status: built, unflown (2026-12-23). `RULE` version 152, **Enhanced's column**; Classic waits, as both original
builds do. One byte appended after 149's (150 and 151 are other rules'), `Rules::craft_arrivals`, 0 `Awaited`,
1 `Granted`.

## The report

A player: "Clan Dropships are easily visible at the start of SIG1CAM1 and players may choose to hunt and destroy
them, which then makes the mission unwinnable." He suspected the circle a waiting DropShip flies (ADR 0087).

## What the table says

`sig1scn1`, group 0 the player's:

| Record | What it is | Waits for |
| --- | --- | --- |
| 0:2 | destroy the airfield (seven statics), mandatory, shown | the start |
| 5:1, 6:1 | each DropShip's group: reach its drop zone (`sig1gou4`, `sig1gou5`) | 0:2 |
| 3:1, 4:1 | each Clan star's order to attack; until then it hangs powered down 314 m over the zone | 5:1, 6:1 |
| 0:3, 0:4 | destroy the first star, the second, hidden | the start |
| 0:11 | the mission succeeds | 0:3 or 0:4 |

A reach is asked of its group's leader. A DropShip that is destroyed, or that has lost its engines and hangs
where it was, never reaches anything: its star is never sent, and nothing else ends the mission.

**Measured** (nothing drawn, the airfield destroyed at 30 s):

| | 5:1 | 6:1 | the stars |
| --- | --- | --- | --- |
| the DropShips left alone | 112 s | 115 s | sent at 112 s and 115 s |
| both destroyed at 10 s | active for good | active for good | never sent; 420 s flown |
| left alone, the circling off | 113 s | 115 s | sent at 113 s and 115 s |
| both destroyed at 10 s, the circling off | active for good | active for good | never sent |

**So the circling is not the cause.** The same table ends the same way with the DropShips standing still, and it is
the original's own: the Titanium and the DOS archive hold the same records, and both builds ask a reach of the
group's leader. What this project adds is that a pilot can see them: they wait 6.8 km from his start, and the
original drew 800 m on most maps.

## The decision

Under `Granted`, a reach which **another group's order** waits for, of a group that was nothing but DropShips and has
none left that can fly, succeeds when the flight would have been over: as long after the order, or after the loss if
that came later, as the craft would have taken at full throttle from where it was lost. The star is then sent.
The DropShip stays destroyed and the kill counts.

Considered and left: satisfying "destroy the star" with its DropShip, since 0:11 asks for one star and nothing else
and shooting one DropShip would win the contract with the airfield standing; and keeping the DropShips out of reach
or unhurt until they are needed, which takes a choice from the player.

## The other scenes

Of the 108 mission scenes four wait for a flying craft to arrive (`the_scenes_that_wait_for_a_dropship`):

- **`sig1scn1`**: two orders, as above. The only one the rule touches.
- **`sig3scn1`, `sig4scn1`**: the player defends the DropShip. Its arrival is his success and its loss his failure
  ("Defend Pirate Drop-Ship"), both written in the table by controls. Granting it would turn a lost charge into a win.
- **`wol1scn1`**: a control marks a hidden optional record when it lands. The end does not wait for it.

The other groups of flying craft (helicopters, fighters, `gra2`'s, `iva3`'s, `iva5`'s and `rev1`'s DropShips) hold
nobody's record but their own: losing them holds nothing up.

## To put the earlier behaviour back

`MERCS_CRAFT_ARRIVALS=awaited`, or `Rules::ENHANCED`'s `craft_arrivals`.

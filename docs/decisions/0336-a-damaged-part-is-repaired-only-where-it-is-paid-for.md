# ADR 0336: A damaged part is repaired only where the repair is paid for

- Status: **built** (2026-12-23; item 3 replaced 2026-12-24). Both rulesets for the parts; the store's sale and repair
  differ by ruleset (item 5). No ruleset number. Item 3 adds a version to the save's Mech record, the launch codec and
  the co-op Mech record (inside protocol 34), written only for a Mech with a damaged part.
- Related: [ADR 0295](0295-a-careers-ferro-and-endo-slots-make-way.md);
  [the lab's and the store's transactions](../behavior/campaign-lab-transactions.md), [salvage](../behavior/campaign-salvage.md).

## Context

A part recovered from a wreck can be damaged. The store repairs it for 15 % of its value. A fitted part has no
condition: neither the original's Mech record nor this project's has a place for one, and a part taken off a Mech is a
new, intact record. So a damaged part that ever gets onto a Mech has been repaired for nothing.

What the original does, read again:

- **The Windows shell** (`MW2SHELL.DLL`) fits a part only if the stores hold an intact copy of it (`0x10014897`, the
  condition at `+0x16`). It then uses up the first intact weapon (`0x100150D1`), but the first heat sink, jump jet,
  CASE, MASC, ferro-fibrous or endo steel kit *whatever its condition* (`0x10015246`, `0x10018D78`). With a damaged sink
  and an intact one, fitting one and taking it off left two intact.
- **Its salvage** marks a wreck's parts damaged (`+0x4E8`). Taking a part reads the mark (`0x100645A0`). Storing the
  wreck as a Mech reads nothing, so every damaged part on it came off intact.
- **The DOS shell** has the same stock search with no test of a condition (file object 1, `0x5EDE0`, `0x35819`,
  `0x38737`).

This project refused a damaged part in the lab already. It had the other two: a kit took the first copy in the stores,
and a stored wreck kept its damaged parts as if whole.

## Decision

1. **A damaged part cannot be fitted.** The lab says "This part is damaged. Repair it in the Store first."
2. **Fitting uses up the copy that was picked**, or, where a co-op refit or an old save names no copy, an intact one.
3. **A wreck stored as a Mech keeps its damaged parts, fitted and damaged** (`Mech::damaged_parts`, by critical code;
   2026-12-24, in place of sending them to the stores).
   - Weapons, heat sinks, jump jets and CASE: what the original's salvage marks (`+0x4E8`). Ammunition is never damaged,
     and a kit or MASC is never marked by a wreck.
   - **The repair bay mends one where it is** for 15 % of its value, the store's price for the same repair, by its
     section or with everything else. The lab charges nothing for it.
   - **Taken off, it is a damaged item** at the market's value, whatever takes it off: the lab a slot at a time, a
     heat-sink kit, TAKE from a Mech left on the salvage pile. Fitted again it is not, by item 1.
   - **In flight it does nothing.** The Mech is built without its damaged sinks, jets and CASE, as without lost ones
     (`Mech::flown_config`), and a damaged weapon starts in the state a critical hit leaves one in, so the display lists
     it as destroyed. They come home with their sections (`combat::returned_mech`). The simulation knows nothing of it.
   - The Mech is worth 15 % of the part, not the whole of it, so selling it whole is no way round.
   - The launch page says how many weapons will not fire, and launches.
   - A Mech that comes home damaged is as it was before: its parts are whole or lost, as the original's are.
4. **An intact part keeps its worth.** A part taken off a Mech is worth no less than the markets ask for it, which is
   one price an item in all of the archive's definitions. The original gives 10,000 for a ferro-fibrous kit sold at
   500,000, MASC at 400,000, an endo steel kit at 200,000 and CASE at 50,000 (`0x1002694A`). Its figure stays where it
   is the higher: a single heat sink, sold at 2,000, comes off worth 50,000, and a double, sold at 6,000, worth 10,000.
   The lab charges 50,000 for every slot changed, so no part can be fitted in one visit and taken off in the next at a
   profit.
5. **SELL and REPAIR act on the row that is picked**, under Enhanced and a custom ruleset. The original, and Classic,
   sell a damaged copy first when an intact one is picked (`0x10004455`), at 15 % instead of 60 %, and repair the last
   damaged copy whichever is picked.
6. **A visit to the lab that changes no slot changes no value** (2026-12-24, both rulesets). The charge counts slots that
   differ from before the visit, and the 50,000 of a single sink was given for any sink taken off. So a sink bought for
   2,000, fitted and taken off again, or put in the place of one taken off, came back worth 50,000 with nothing charged:
   28,000 a sink at the store's 60 %, as often as sinks could be bought. The original has the same hole. Now, within one
   visit, a part taken off is the one put on if there is one of its kind, with that one's value, and a part put on
   replaces the one taken off (`WorkingCopy::take_off`, `use_up`). It holds for every kind of part. What a visit that
   does change slots gives is as it was.

## Consequences

- About a third of a stored wreck's weapons and equipment do not work until they are repaired, by the original's own
  rolls.
- An older save reads as nothing damaged. An older build refuses a save with a damaged part fitted by its record's
  version, as it does every newer record; one without is byte for byte what it was.
- A lab visit that puts an intact part in a damaged one's place, under the same code, changes no slot and is charged
  nothing. The intact one was paid for, and the damaged one is in the stores.
- A Mech stored before this keeps what it has.
- Item 4 opens no profit. Of the 627 Mechs the archive's definitions offer or give, none bought, stripped and sold back
  comes nearer than a loss of 1.2 million. A wreck had for nothing is worth little more in parts than whole: only a MASC
  of few slots sells for more than the lab charges to take it off, 184,000 over the 3.7 to 4 million of a Fire Moth sold
  whole and 16,000 on an Executioner.

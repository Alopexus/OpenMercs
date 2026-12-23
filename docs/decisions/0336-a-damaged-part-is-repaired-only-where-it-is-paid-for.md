# ADR 0336: A damaged part is repaired only where the repair is paid for

- Status: **built** (2026-12-23). Both rulesets for the parts; the store's sale and repair
  differ by ruleset (item 5). No change to protocol, ruleset number, save or design-file format.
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

1. **A damaged part cannot be fitted.** The lab says "This part is damaged. Repair it in the Store first." A fitted
   part that carried its damage would need a field in the save.
2. **Fitting uses up the copy that was picked**, or, where a co-op refit or an old save names no copy, an intact one.
3. **A wreck stored as a Mech brings its damaged parts as damaged parts**: they go to the company's stores as TAKE takes
   them, and their slots on the Mech are free. The salvage screen counts them on the wreck and says so when it is
   stored. They count towards the storage's 200 slots, and a wreck whose damaged parts have no room is not stored; they
   do not count towards the 18 of a category a visit may take.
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

- A Mech stored from a wreck has more empty slots than it did: about a third of its weapons and equipment, by the
  original's own rolls. Each can be repaired for 15 % of its value and fitted.
- A Mech stored before this keeps what it has.
- Item 4 opens no profit. Of the 627 Mechs the archive's definitions offer or give, none bought, stripped and sold back
  comes nearer than a loss of 1.2 million. A wreck had for nothing is worth little more in parts than whole: only a MASC
  of few slots sells for more than the lab charges to take it off, 184,000 over the 3.7 to 4 million of a Fire Moth sold
  whole and 16,000 on an Executioner.
- A part TAKEn from a wreck that is then stored no longer shows as lost on the Mech, waiting for the bay: its slots are
  free.

# Persistent career records

Implements the presentation records accepted in campaign plan section 11.
These are new records, not recovered gameplay rules: they change no pay,
expenses, skills, repair prices, RNG, mission state or progression.

- A settled flight increments the company mission count and each launched
  pilot's mission count once. Aborting a flown mission still counts. Leaving
  briefing does not. Commander death preserves the pre-flight save and does
  not settle or append records. Linear death and ejection record on settlement.
- Player kills/ejection come from the existing return handoff; the native
  client supplies each launched pilot's observed opposing-Mech kills and
  ejection state. Missing observations are marked incomplete, not guessed.
  Records are keyed by career identity and survive crew loss or release.
- Contracts completed count successful returns to the board, successful linear
  resets, and successful story finales, not intermediate missions (including
  selector 3's load-successor branch). They commit with progression or the final
  Commander story choice. Linear story success records at settlement because
  it has no subsequent choice/save. Failure/cancellation does not count. A failed
  progression save retains the previous count; repeated movie completion cannot
  increment it again.
- Accepted Mech repair receipts add their actual net charge to the company and
  the pilot assigned to that Mech at repair time. Unassigned Mechs contribute
  only to the company. Previews, refusals, discarded queues, stock repairs and
  refits add nothing. Free repairs contribute zero.
- Founding metadata captures the first definition and its year. Place/date
  come only from explicit authored World/Location/Planet and Begin Date/Date
  labels. Missing labels remain unknown; no wall clock or advancing calendar
  is introduced.
- Dispatches retain the displayed authored text and read marks, appended before
  saving a new definition. Loading does not reissue saved dispatches. An older
  save without history seeds only its current dispatch and labels records as
  incomplete; earlier events and founding metadata cannot be reconstructed.

Save container version 3 adds mandatory `HIST`, body version 1, alongside the
unchanged compatibility chunks. Versions 1 and 2 migrate with empty, incomplete
records. Older executables refuse version 3 instead of updating a career while
silently retaining stale history. Unknown unrelated chunks remain preserved.
Records are retained on normal manual/autosaves, just like other shell edits;
reading a dispatch or repairing does not introduce a new autosave policy.

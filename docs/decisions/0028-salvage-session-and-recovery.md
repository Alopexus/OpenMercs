# ADR 0028: salvage sessions and bounded recovery

Status: M6 implementation, 2026-09-14. Recovery evidence is summarised in
campaign-salvage.md; local disassembly stays under out/ and ref_env/.

Carry typed recovery inputs and 96 fixed roll values through mission return and
optional SALV v1 save chunks. Derive the candidate pile on opening against the
original archive. A separate CRT-style generator seeded by mission tick supplies
the rolls once, without consuming the simulation RNG. Reopen/reset/load reuses
those values. This replaces the original wall-clock seed mechanism, preserving
the same draw range and recovered per-roll thresholds while making the result
reproducible. It is not an extra gameplay setting.

Take, leave, return and store affect working copies. Back discards picks but keeps
the pending records; accept commits, clears pending records and autosaves. It
never runs settlement a second time. Pending recovery is accessible after load
from Bridge. Contract continuation opens pending salvage first.
Launching also refuses unresolved recovery, so visiting Contracts after loading
cannot overwrite a previous mission's pile. Starting a new company clears old
working sessions and unknown save chunks; loading and saving the same company
preserves those chunks.

Keep the actual gates and duplicate preferences: the 18th taken category item is
admitted; the 19th refused. The X capacity helper interprets catalogue indices
through its own classifier, Y ammo counts one. Take-back has no capacity gate.
Leave prefers a later damaged duplicate; take-back a later intact duplicate.
These quirks remain common to both rulesets, with no invented Store gate.

Two undefined original cases are bounded rather than emulated: beyond the 96-word
roll block a chance-only whole-Mech recovery fails (automatic intact-section
eligibility and stripping remain); CASE conversion uses the compiled CASE branch
(index 5, value 50,000) rather than uninitialised allocation contents. The original
converter rounds /100*100 then compares with 9550, making that case unreachable.
No lever exposes an out-of-bounds read or arbitrary uninitialised inventory.

Transient salvage yield states govern extracted-item damage and destroyed codes
are removed from the stored configuration. This does not add individual combat
critical-loss persistence to mission return; that remains an explicit follow-up.

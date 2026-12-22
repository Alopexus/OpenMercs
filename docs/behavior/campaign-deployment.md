# Company deployment and onboard service access

Recovery and implementation started 2026-09-14 for
the shell integration plan.
This is a structural specification, not a copy of the original program.

## Source and method

Read-only Ghidra analysis of the locally installed `MW2SHELL.DLL`, verified
SHA-256 `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`.
Addresses below are preferred virtual addresses for that exact binary.
Decompiler output, scripts used to inspect it, and original movie contact
sheets remain local under ignored `out/deployment-recovery/`. The analysis
project was opened with `-readOnly -noanalysis`; no original assets are added
to distributable packages.

The original career byte `+0x23B9` is set by the dropship screen constructor
`0x10023B59`, and cleared by Starport `0x10072619` and new-career setup
`0x1006CBB4`. It is a room/service discriminator, not an advanced-technology
permission. `0x100C7738` is an incomplete distributed-refit flag: its writes at
`0x10012FBA` and `0x1001626A` must not be mistaken for deployment policy.

## Recovered operation matrix

Commander is original shell mode 1; linear Mercenary is mode 0. Existing mode,
stock, damage, capacity and affordability conditions still apply. “Port” does
not grant an operation that those conditions already forbid.

| Operation | Commander at port / deployed | Linear deployed | Original evidence and current entry point |
| --- | --- | --- | --- |
| Equipment/ammunition/refit-kit buy, sell, stored-item repair | Available / unavailable | No market | Keyboard route `0x10027CE0` rejects C01E aboard; menu `0x100423AA` rejects 9CA3; Store handler `0x10004455`. `transact_stock`, `buy_lab_refit` share EquipmentMarket policy. |
| Mech buy/sell | Available / unavailable | No market | C01D / 9CA4 excluded by the same callers; transactions `0x10038EB7`. `buy_mech`, `sell_mech` and offered selection share MechMarket policy. |
| Hire/release either personnel family | Available / unavailable | No hiring hall | C022 / 9C9F unavailable aboard; `0x1002BD88` builds the hiring hall and `0x1002CE0E` handles both directions. Owned roster browsing is an OpenMercs presentation extension. |
| Assign/unassign owned crew | Available / available | Available | Dropship callback `0x10023415` routes to C025; `0x100251F4` builds duty assignment; `0x10025798` invokes `0x10024EFB` and `0x10024DA9`. `assign`, `unassign`. |
| Toggle owned support | Available / available | Existing mode rules | Duty table `0x100A3120`, row at `0x100A31C8`, invokes `0x1002439F`; requires roster limit >2 and flips support `+0x2C`. `toggle_support` retains that gate. |
| Mech repair, damaged/missing component replacement, lost bins | Available / available | Existing free repair semantics retained | Commander dropship callback case 3 routes C028; `0x1005F0C6` exits to C036 aboard or C032 at port. Repair settlement `0x1005EFD4`, sourcing `0x1005CF8C`: no new onboard pricing or stock rule. `commit_repairs`. |
| Fit/remove owned stock, armour redistribution/allowance, movement/engine changes | Available / unavailable | Available | This is a **screen-access restriction**, not a kit-by-kit distinction. `0x100229FA` disables dropship hotspot 5 in Commander mode, while linear mode creates that MechLab control; callback `0x10023415` case 5 routes C02F. Menu and keyboard gates agree. `mutate_lab`, `accept_mechlab` enforce Customise policy; inspection remains available. Under Enhanced, weapon groups and fire modes, OpenMercs's own, stay open aboard (`groups_only`; `mechlab-weapon-groups.md`). |
| Heat-sink, engine, endo, ferro and other advanced refits using owned kits | Available / unavailable | Available under existing edit rules | Same complete customisation-access boundary. Inner operations `0x100147EF`, `0x100160DA`, `0x1001AA50` do not independently grant onboard access. No guessed exception for already-owned kits. |
| Read owned inventory | Available / available | Existing mode rules | C01F inventory constructor `0x10030204` and callback `0x100317E0` select onboard artwork and return C036. OpenMercs presents a read-only Inventory with counts, search and condition. |

The current shared authority is `mercs_campaign::deployment::refusal`; shell
view-models and mutations call it. Transaction arithmetic remains in the
existing campaign functions. Scene loading failure cannot change permission.
MercNet dispatch browsing remains a read-only OpenMercs convenience; the original
port communications route is not used to imply remotely available markets.

## Acceptance, takeoff and return

Original offer acceptance at `0x1000B5E5` clears the board flag and stores a
successor selection; it does **not** load the successor market then. Starport
callback `0x10072D05` starts the door patch and routes its completion to C033.
The main handler `0x100408C7` dispatches C033 to movie player `0x10070135` with
the resource name at `0x100A8B40`: **MTO**. Both completion destinations are
C016. The local extracted movie was inspected: dropship ignition, ascent and
departure, not a monitor loop. Native playback uses the original local SMK.

Definition loading happens in C016 under the mode/in-progress/origin gates,
through `0x1006AD2F` / `0x1006B879`. OpenMercs deliberately makes **DEPART** the
visible final commitment: offer selection and departure review retain the port
market. DEPART resolves the chosen definition once, creates a candidate save,
writes it, and only then installs the committed state and plays takeoff. It
does not charge additional fees or grant starting lists again. Saving failure
retains the preparation state. Completion, skip, unavailable media and reload
after interrupted playback lead to deployed Bridge without another departure.

Original post-result selectors remain authoritative: `0x1001D1D3`, with the
mode-specific result screens `0x1001E6BA` / `0x1001E89A`; see
[contract progression](campaign-contract-progression.md). `Next::Load` retains
the deployment root/serial, including failure successors. `Next::Board` docks
only after pending salvage has been committed. Ending remains an ending;
linear reset preserves its recovered cleanup and successor behavior. Neither
briefing stand-down nor a cleared single-flight flag docks the company.

The 2026-09-21 campaign-movie follow-up supersedes the earlier exclusion of
cancellation and return cinematics. The abort route at `0x10023F12` is available
from the deployed Bridge after confirmation, when no mission, result, salvage
or edit is pending and the authored return permits it. It loads and saves the
return definition, docks and plays `MLAND`; see [campaign movies](campaign-cinematics.md).

## Save version and migration

Container version **2** adds mandatory `DPLY` body version 1: monotonic career
deployment serial, optional root definition, optional settled result, and the
launched Mech identities, which the pilot records use. (The linear reset once
read them too. Since 2026-09-23 it keeps the lab-committed Mechs, the
original's `+0x994`, which MECH v4 saves; see
[contract progression](campaign-contract-progression.md).) The root survives successor
definitions; absence means Starport. A settled result means income/damage have
already been applied and only progression remains. Camera/fade/media time is
never saved. Older readers refuse container 2 rather than dropping the policy.

Version-1 saves migrate conservatively:

| Legacy state | Migration |
| --- | --- |
| No contract | Starport |
| Open board, no pending flight or salvage | Starport |
| Closed contract before mission | Deployed, rooted at the saved definition |
| Closed intermediate result without salvage | Deployed; do not infer settlement/progression from `last_mission_success` |
| Pending salvage | Deployed with a settled-result marker; finish salvage then continue |
| Linear closed contract | Deployed; linear customisation remains available |

A legacy closed save cannot distinguish a preflight checkpoint from an
acknowledged or unacknowledged intermediate result. It resumes the saved mission
without inventing a second settlement or unlocking services. Original historical
deployment identity and launched identities cannot be recovered from that
container. New saves remove that ambiguity. Migration writes version 2 on the
next save and preserves unknown chunks and Mech repair references.

## Validation checkpoint

`shell::deployment_tests` covers failed save, stale departure, offer-market
timing, interrupted playback reload, duplicate DEPART, stale market/hire/refit
events, mode-specific customisation, assignment, success/failure continuation,
terminal docking and failed successor loading. Existing campaign save tests
still validate the exact legacy byte fixture and all existing repair records.
Native route captures, multi-stand rendering and the owner flight are separate
integration milestones; this document does not claim they are complete.

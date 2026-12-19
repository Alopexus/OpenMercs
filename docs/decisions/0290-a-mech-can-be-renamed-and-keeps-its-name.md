# ADR 0290: A Mech can be renamed, and keeps its name

Status: built, unflown (2026-12-19); a named Mech salvaged back keeps its name (2026-12-20), unflown. **OpenMercs's own addition**, in both rulesets: the original names a Mech
by its configuration only. No `RULE` version: a name is the career's, not the simulation's, and in flight
nothing changes.

## The report

A salvaged Mech keeps its previous owner's designation: the Awesome taken on the third mission is still a
"DC Awesome", a salvaged Flashman a "Merc Flashman". The owner, 19 December 2026: "Salvaged mechs can retain
these names, but lets make them renameable by the player and those new names should stick with the mech."

## Where a Mech's name came from

A hangar Mech has two names in its record: its designation (the configuration's file, `aws00std`,
`awe02MER`) and its configuration's display name (`MekConfig::display_name`, `DC Awesome`). The shell titled a
Mech by the display name wherever it named one (`MechLine::display_name`, the lance's lines, the personnel
screen, the repair and salvage notices, the debrief's losses, the co-op lobby's pages). A salvage gives a
wreck's display name to the Mech it becomes (`salvage::recovery`), which is where "DC Awesome" comes from.
Neither is changed by this decision; designation tables' own entries are left as they are.

## The rule

1. **Any owned Mech of a career can be given a name**, from the Mech bay: RENAME under the selected owned
   Mech's heading on the desktop (the name field, then RENAME or Enter), RENAME in the touch Hangar's bar
   (its editor in the detail panel's place: the field, CANCEL, RENAME). The field is the one a career's own
   name is typed in, the on-screen keys included, and opens on a capital as the other name fields do.
2. **Up to 24 characters, of the shell's glyphs**: printable ASCII, the space among them. Spaces at either end
   are trimmed. A name over the limit or with any other character is refused with a notice and changes
   nothing. An empty name forgets the given one, and the Mech goes by its designation again.
3. **The name is shown wherever the shell names that Mech**, and the model's own name beside or beneath it
   where the layout has room: the desktop Mech bay's rows and heading, the bridge's lance, the briefing's
   deploying lance, and the touch Hangar's STATS (a MODEL line first; its rows have no room).
   Elsewhere the given name alone: the touch Hangar's rows, the personnel screen, the lab, the repair screen
   and its notices, the touch departure, the salvage's hangar list and pile, the debrief's losses, the co-op
   lobby's pages.
4. **The name stays with the Mech.** It is kept by the Mech's identity, as a livery is (ADR 0043), so it
   survives a repair, a refit (a new configuration), a seat in the lance, a mission and its return, a save and
   a reload. A company Mech left on the salvage pile and taken back keeps it under the new identity the
   original gives it. A sold Mech's name goes with it; a Mech on the market goes by its model.
   **A named Mech destroyed in a mission and salvaged back keeps its name** (the owner, 20 December 2026:
   "Yes, a renamed Mech should keep its name when salvaged back"); see "Salvaged back" below.
5. **In flight nothing changes**: the launch carries the Mech's record as before, and the simulation, the HUD
   and a recording never see the name.

## Salvaged back

A wreck is tied to the company Mech it was **where the flight builds the salvage records**, the last place
that holds both: the client's `mission_recovery` and co-op's `mission_return::recovery`. There each record
takes the identity of the Mech its launch seat carried (`Recovery::company`), by the seat alone, as the
return already reports each Mech's damage: the player's own Mech; a lance mate's AI by its formation slot in
the player's group, only where the career's lance flies the scene (`career_lance_reaches`); in co-op a
person's career Mech by their seat, and an AI lance mate by its slot where no person sits in it. Nothing is
matched by chassis or by name, so two Mechs of one model each keep their own, and an enemy's wreck, a
scene's own ally's (the four scenes that author their own player) and the Kodiak gift are tied to none.

At the settlement (`Shell::settle_mission_return`, before the ejection or the cleanup lets a Mech go)
`salvage::name_company_wrecks` gives each tied record the name the player gave that Mech, if any
(`Recovery::name`), and lets the identity go. The pile calls the wreck by the name with the model beside it
(`Lucky Strike · DC Awesome`, `SalvageSession::wreck_title`; a company Mech left on the pile reads the same
way), the leave confirmation by the name, and the Mech stored from the wreck takes it under its new identity.
A wreck stripped for parts or left behind takes its name with it.

**The identity itself is not kept.** A Mech salvaged back is a new Mech, as in the original: a new identity
and a new `MER` designation. It loses what is kept by the old identity or on the old record: its livery
(`LVRY`, ADR 0043, back to the default scheme), its pilot (the crew member is lost with the Mech or
unassigned; the stored Mech has no crew), its weapon groups' fire modes and shared sets (`WGRP`; the
wreck is rebuilt from its chassis's stock configuration, so its loadout, refits included, is the stock one
less what the wreck lost), and its repair state is the wreck's. None of that changed here.

## The save

`Career::mech_names`, saved in its own optional chunk, `MNAM` (version 1: a count, then each owned Mech's
identity and its name). It is written only when an owned Mech has a name, so a career without one saves byte
for byte as it did before (the fixture's fingerprint is unchanged), and a save made before names loads with
none set. A record for a Mech no longer owned is let go on load, as `WGRP`'s is; an empty, padded, too long or
foreign name, a duplicate identity, a trailing byte, a second chunk and a newer version are refused. A build
that predates the chunk keeps it verbatim as an unknown chunk, so no format bump.

A pending pile can be saved between the debrief and the recovery, so a wreck's name is saved with it in its
own optional chunk, `SNAM` (version 1: a count, then each named wreck's place in the pile, the FNV-1a
fingerprint of its `SALV` body and the name, in the pile's order). It is written only when a pending wreck
has a name, so a pile without one saves byte for byte as before, and a pile saved before this change loads
with no names and recovers under the model's name. A record whose place holds another wreck, or none (one a
build that predates the chunk carried past its recovery), is let go; an empty, padded, too long or foreign
name, places out of order or repeated, a trailing byte, a second chunk and a newer version are refused. No
format, rule (145) or protocol (30) version changes; `SALV` is unchanged.

## Co-op

The lobby's roster and bay rows are words the host writes from its career, so the crew read the commander's
names with no change to the wire (protocol 30). The co-op Mech record a crew member's lab receives
(`encode_coop_mech`) does not carry the name, so a crew member's own lab is titled by the model; carrying it
there would be a new version of that record, left for now.

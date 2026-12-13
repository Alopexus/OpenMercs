# ADR 0107: Multiplayer is planned

- Status: **Accepted**, 2026-10-26, on the owner's word. Supersedes the
  multiplayer lines of [ADR 0001](0001-project-direction.md) ("Build
  single-player first and defer multiplayer indefinitely" and "Multiplayer
  protocol research, synchronization, matchmaking, and security do not
  consume early project time"). The rest of ADR 0001 stands.
- The plan: project notes.

## Context

ADR 0001 deferred multiplayer while the format readers, the simulation,
the campaign and the shell were all still unanswered. Those are built and
flown now. The owner asked for a plan for LAN and internet play as a
modern reimagining of the original's NetMech, and said of ADR 0001: "We're
past those steps now and I'm confident that we can move ahead with
planning our Multiplayer implementation, so you can consider that ADR
superseded."

## Decision

Multiplayer is planned work: LAN and internet play, with a master server,
following the plan above. Its design decisions get ADRs of their own as
they are made.

## Consequences

- Multiplayer research (the original's NetMech) and design may take
  project time.
- ADR 0001's distribution rule still holds: original game files are never
  sent between players, and each player supplies their own.
- `research-protocol.md`'s publication checkpoint still applies before
  multiplayer is published; the plan's *Risks* places it before the
  master server goes public.

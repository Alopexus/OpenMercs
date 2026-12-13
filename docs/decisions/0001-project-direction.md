# ADR 0001: Initial project direction

- Status: Accepted. Its multiplayer deferral is superseded by
  [ADR 0107](0107-multiplayer-is-planned.md) (2026-10-26).
- Date: 2026-08-14

## Context

The project owner wants to preserve *MechWarrior 2: Mercenaries Titanium* while
improving systems that have aged poorly. The project may eventually be shared,
but its public legal and licensing posture is not yet established.

## Decision

- Develop privately first. Reconsider public/open-source release only after an
  appropriate publication review.
- If released, distribute the independently written engine and a local importer.
  Users supply their own legitimate game assets.
- Target modern Windows first. Linux and macOS are not initial requirements.
- Keep a possible web build in mind through backend separation, but do not make
  browser constraints part of the first vertical slice.
- Use Rust for both the research tools and engine implementation.
- Build single-player first and defer multiplayer indefinitely.
- Make the Enhanced ruleset the primary experience. It may deliberately improve
  AI, weapon and chassis balance, economy, and mission behavior.
- Maintain a separately selectable Classic configuration as a behavioral
  reference and preservation feature.
- Use a VM or compatible system to create controlled observations of the
  original runtime. Obtain an installed-game tree through that process.

## Consequences

- Core simulation and game rules must be data-driven enough to support Classic
  and Enhanced profiles without scattered conditional logic.
- Replays and tests must identify the selected ruleset and its version.
- Rendering, input, file access, clocks, and audio need explicit backend
  interfaces if a later web experiment is to remain practical.
- The importer and engine cannot assume source assets may be redistributed.
- Multiplayer protocol research, synchronization, matchmaking, and security do
  not consume early project time.

# ADR 0002: Rust implementation language

- Status: Accepted
- Date: 2026-08-14

## Decision

Use Rust for project tooling, binary format libraries, and the new engine.

Do not select rendering, window/input/audio, ECS, or UI libraries until the
requirements for the first viewer and simulation slice are concrete. Core
formats and simulation crates must not depend on a renderer or operating-system
windowing API.

## Rationale

- The project owner is comfortable maintaining Rust and C++.
- Memory-safe, bounds-checked code is especially valuable for undocumented
  binary formats and future mod inputs.
- Cargo supports a clear multi-crate architecture and repeatable testing.
- Rust can support a later browser experiment without making it an initial
  requirement.
- A single implementation language avoids maintaining a cross-language ABI
  during early format discovery.

## Consequences

- Unsafe code requires a documented justification and a safe wrapper.
- Format parsers accept byte slices or readers and return structured errors;
  they must never trust lengths or offsets in source data.
- The runtime should isolate platform and renderer integrations behind explicit
  interfaces.
- C/C++ libraries remain usable through narrow bindings if a uniquely suitable
  dependency is identified later.

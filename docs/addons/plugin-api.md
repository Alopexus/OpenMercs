# OpenMercs plugin API 1.0

Schema 1 defines a data registration interface. The host implements this interface internally in Rust. A package has no access to the host process. There is no dynamic linker, native library loader, executable plug-in or scripting VM. Executable extensions remain reserved and are rejected offline and online.

## Registration

A provider supplies an addon.json document with a SemVer API requirement matching 1.0.0. Each entry registers one value for a stable target. The host parses the entire package before granting any capabilities. The required capabilities are exactly the union of the following grants.

| Grant | Scope | Input | Host action |
|---|---|---|---|
| visual | title.tint, mech.tint or world.tint | tint.schema.json | Tint title lettering or select a remade material tint |
| sound | sound.EVENT | PCM WAV as specified in README | Register a one-shot sample against the library's event |
| mech | mech.variant | variant.schema.json | Add a variant under the package ID. Reject duplicate aliases and report the provider under mech.variant.ALIAS. |
| scenario | instant.scenario | scenario.schema.json | Seed the first editable setup and optionally add a generated board offer |
| weapon | weapon.beam | beam.schema.json | Apply a named Custom variant to the Enhanced game catalogue |
| map | map.z*** | map.schema.json | Register a validated team or free-for-all arena |
| rules | rules.durability | rules.schema.json | Set the Enhanced durability override and preserve the resolved rule on replay |

No grant permits reading paths, writing files, accessing a network, running a command, choosing the content class, changing credentials, requesting credentials or supplying machine code. Data fields never identify callbacks. A user chooses the profile locally. A network peer cannot grant capabilities.

## Host lifecycle

1. Import copies a validated snapshot to a content-addressed object. Inspect produces metadata only.
2. Resolve verifies every pin, the dependency graph and profile limits. A failure prevents activation. Status returns the ordered package identities and a target-to-provider map.
3. At process start active() obtains one immutable snapshot. The game asks for tint(target), sound(event), variants(), variant(alias), scenario() or durability_scale(). An absent value delegates to the existing game path.
4. A profile update takes effect in a new process. Safe launch returns the empty snapshot and leaves profile state intact.

The Rust API returns Result with human-readable errors at import and resolution. The command API reports success on stdout as JSON and errors on stderr with exit 2. Clients should match exit codes, never error wording. Package authors must treat any unsupported grant, schema, field or target as a compatibility failure. A future execution API requires its own explicit trust decision and major version. Nothing in API 1 opts a user into it.

## Experimental offline preview host

The SDK includes a separate API 2 laboratory. Run `python offline_plugin.py --enable-offline-preview` to evaluate the built-in wordmark colour program and the fault tests. The desktop game, Android application and online hosts never instantiate it. The host can read a single explicitly selected bytecode file with `--program PATH`. The guest receives a one-byte clock and can only return three colour bytes. There is no operation for files, sockets, processes, host calls or native libraries. This is a bounded interpreter for an offline demonstration. There is no package activation path for executable code.

A program starts with ASCII OMP2 and version byte 1. At most 256 bytes including the header are accepted. The guest has a fixed 32-byte stack and 128 instructions per call. Every instruction consumes one unit, including a jump. A fault disables the instance immediately for the rest of the preview.

| Byte | Operation |
|---|---|
| 0 | Return exactly three stack bytes as red, green and blue |
| 1 | Push the next byte |
| 2 | Push the supplied clock byte |
| 3 | Add two bytes modulo 256 |
| 4 | Exclusive OR of two bytes |
| 5 | Multiply two bytes and divide by 255, rounded down |
| 6 | Jump to the byte offset supplied by the next byte, at least 5 |

Unrecognised instructions, invalid results, underflow, overflow, invalid memory reads and budget exhaustion all disable the program. This budget bounds computational work and guest state. It does not provide a wall-clock scheduling guarantee.

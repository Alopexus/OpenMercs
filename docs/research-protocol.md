# Research and clean-room protocol

## Purpose

This protocol keeps observations, specifications, implementation, and original
content distinct. It supports reproducibility and reduces accidental inclusion
of proprietary material. It is not a legal determination or legal advice.

## Permitted repository content

- Original source code written for this project.
- Format and behavior specifications expressed in original words.
- Measurements, field names invented by the project, confidence levels, and
  provenance references.
- Small synthetic fixtures created from scratch.
- Hashes, file sizes, relative paths, and other non-content inventory metadata.
- User-authored screenshots or captures only when their distribution has been
  deliberately reviewed; they should not be assumed safe by default.

## Content that must remain local and ignored

- Original executables, DLLs, installers, archives, assets, video, audio, help
  files, manuals, and extracted content.
- Decompiler databases, disassembly listings, memory dumps, and copied strings.
- Imported/cached runtime assets and reference captures unless specifically
  cleared for publication.
- Keys, credentials, crash dumps containing personal paths, and machine data.

## Evidence levels

Each specification claim should be tagged with one or more evidence types:

- `public`: public documentation or an openly licensed prior specification.
- `static`: observed bytes, structure, imports, exports, or strings.
- `dynamic`: debugger/API trace or runtime state observation.
- `behavior`: controlled input/output experiment in the reference game.
- `inference`: a hypothesis consistent with evidence but not yet confirmed.

Record the source edition/hash, experiment steps, expected result, actual result,
and confidence (`tentative`, `probable`, or `confirmed`). Do not present an
inference as a confirmed format field.

## Separation of work

For private solo research, perfect organizational separation may not be
practical. Still keep two artifact classes:

1. Research notes describe behavior and formats without implementation code.
2. Implementation commits cite the relevant specification section and contain
   independently written code plus tests.

If outside contributors join, prefer separate researchers and implementers for
areas that require close binary analysis. Contributors must attest that patches
do not contain proprietary source or copied decompiler output.

## Safe parser workflow

1. Copy no source asset into the repository.
2. Record a hash and operate read-only on the user's configured source path.
3. Inspect headers and frequency/distribution of candidate fields.
4. State a falsifiable format hypothesis.
5. Test it across multiple files/variants.
6. Write a synthetic fixture representing the hypothesis.
7. Implement a bounds-checked parser against the fixture.
8. Run a separately tagged local integration test against original data.
9. Document failures, unknown bytes, and confidence.

## Publication checkpoints

Review legal posture before:

- publishing the repository or accepting external contributions;
- distributing detailed binary specifications or compatibility patches;
- showing or distributing extracted original media;
- releasing an importer/runtime under a project name using protected marks;
- implementing or publishing multiplayer compatibility; or
- accepting donations, sponsorship, or any commercial arrangement.

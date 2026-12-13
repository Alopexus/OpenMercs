# libopus, vendored

The decoder for the shell music, under
[ADR 0030](../../docs/decisions/0030-the-shell-music.md).

## The release

**libopus 1.5.2**, the Xiph.Org release tarball `opus-1.5.2.tar.gz`.

```text
sha256  65c1d2f78b9f2fb20082c38cbe47c951ad5839345876e46941612ee87f9a7ce1
```

Taken on 2026-09-20 from <https://downloads.xiph.org/releases/opus/opus-1.5.2.tar.gz>
and checked against the same file served by the project's own release on
GitHub, <https://github.com/xiph/opus/releases/download/v1.5.2/opus-1.5.2.tar.gz>.
Both hosts returned a byte-identical archive. Xiph publishes no `SHA256SUMS`
alongside the tarball, so two independent origins agreeing is the check that
was available; a future update should repeat it rather than trusting one host.

## What is here, and what is not

**The files are the release's own, byte for byte.** Nothing in this tree is
modified. Only whole files and whole directories were left out:

| Left out | Why |
| --- | --- |
| `dnn/` | 18 MB of neural weights for deep PLC and DRED, reachable only with `ENABLE_DEEP_PLC` or `ENABLE_DRED`, which this build does not define. `src/`, `celt/` and `silk/` carry no unguarded reference to it. |
| `tests/`, `celt/tests/`, `silk/tests/` | upstream's own test programs, each with a `main()` |
| `doc/` | the generated documentation |
| `cmake/`, `meson/`, `m4/`, `configure`, `Makefile.*`, `meson.build` | build systems this project does not use; `crates/mercs-client/build.rs` compiles the sources directly |
| `src/opus_demo.c`, `src/opus_compare.c`, `src/repacketizer_demo.c` | demo programs, each with a `main()` |

What remains is `include/`, `celt/`, `silk/`, `src/`, the licence and author
files, and the six `*_sources.mk` / `*_headers.mk` manifests.

**The manifests are kept because the build reads them.** `build.rs` takes its
source list from `CELT_SOURCES`, `SILK_SOURCES`, `SILK_SOURCES_FLOAT`,
`OPUS_SOURCES` and `OPUS_SOURCES_FLOAT` in these files rather than from a list
copied into Rust, and asserts that every name they give is present. A future
update that adds or moves a source file is therefore picked up, and one that
removes a file the manifests still name fails the build instead of the link.

```text
307 files, 190 of them C, 3,169,250 bytes
tree sha256 1deb0c5714d101db57c28393a49af1a69b65a4c3ad601a3c928796c7d10eb6d8
```

The tree hash is over each file's path and contents in sorted path order; it
records this drop, and is not an upstream figure.

## How it is built

`crates/mercs-client/build.rs`, function `build_opus`. A scalar float build:

- `OPUS_BUILD=1`, upstream's marker for compiling the library itself.
- `PACKAGE_VERSION="1.5.2"`, which is what `opus_get_version_string` reports.
  The test `the_linked_library_is_the_vendored_release` asserts on it, so the
  built library states its own provenance rather than a Rust constant doing it.
- `USE_ALLOCA` under MSVC and `VAR_ARRAYS` elsewhere: `celt/stack_alloc.h`
  requires exactly one temporary allocation mode and MSVC has no C99
  variable-length array.
- `FIXED_POINT` is **not** defined, so this is the float arithmetic, and
  `SILK_SOURCES_FIXED` is not compiled — it is the alternative to
  `SILK_SOURCES_FLOAT`, not an addition to it.
- No `OPUS_X86_*` or `OPUS_ARM_*` define, so none of the SSE, NEON or MIPS
  sets is selected. Their sources are kept in the tree for a future build that
  wants them. Decoding one stereo stream at 128 kbps does not need them:
  all eight tracks, 24 minutes of audio, decode in about 2.5 seconds.

## Licence

BSD 3-clause, in [`COPYING`](COPYING), with the contributors in
[`AUTHORS`](AUTHORS). Both files ship in this tree and must reach any binary
distribution's notices. Unlike libsmacker's LGPL, it carries no obligation to
supply a relinking facility, which is why this library is linked into the
client where the Smacker decoder is a separate executable.

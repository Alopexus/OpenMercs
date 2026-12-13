# Pinned libsmacker source

Upstream: Greg Kennedy, libsmacker 1.1.1r35, released 2020-01-05.
Downloaded 2026-09-14 from the official release:
https://downloads.sourceforge.net/project/libsmacker/libsmacker-1.1/libsmacker-1.1.1r35.tar.gz

Release archive SHA-256:
`bb9c22c02ecda189a3389c9340a0eb6a8f287aa257099b54c3d9e1802a454630`.

The seven decoder C/header files, upstream README and COPYING were extracted
from that archive. COPYING and smacker.h specify LGPL-2.1-or-later. This is the
2020 LGPL release, not the obsolete non-commercial release. Changes are listed
in PATCHES.md. No FFmpeg source or binary is linked or bundled.

OpenMercs builds the decoder together with its LGPL-2.1-or-later process adapter
`crates/mercs-client/native/smacker_helper.c`. The separate `mercs-smacker`
executable owns the C handle. The client communicates using a documented pipe
protocol and can use a rebuilt/replaced helper without rebuilding the client.
The review package contains the complete corresponding decoder/adapter source,
licence and a standalone rebuild command. No game media belongs in that package.

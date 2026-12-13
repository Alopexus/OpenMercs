# OpenMercs patches, 2026-09-14

1. `smk_hufftree.c`: an omitted 8-bit or 16-bit tree now produces an owned
   constant-zero leaf and consumes no further tree bits. Upstream r35 rejected
   an omitted 16-bit tree in the original MLETTER.SMK before decoding its audio.
   The reference decoder handles absent trees as zero-valued tables:
   https://github.com/FFmpeg/FFmpeg/blob/master/libavcodec/smacker.c
   (`decode_header_trees`, `smacker_decode_header_tree`). This patch implements
   that behaviour in libsmacker's own node representation; no FFmpeg code was
   copied. Synthetic omitted-tree streams cover lookup, palette changes, PCM,
   cleanup and a ring frame. MLETTER's 710 RGB frames and 2,087,188 PCM bytes match
   the local FFmpeg reference exactly.
2. `smacker.c`: propagate palette, audio and video payload decode failures from
   `smk_render` instead of reporting successful frame advancement with damaged
   output. The process adapter additionally checks container/frame/palette/audio
   lengths and declared unpacked audio capacity before calling the library.

Both changes retain the upstream LGPL-2.1-or-later terms. Source comments identify
the modifications. The entire 185-file corpus still matches the reference after
these changes. Process isolation and OS resource limits contain crashes or
excessive work in the C decoder; this is not a claim that the process is a
security sandbox or that the historical decoder has been exhaustively audited.

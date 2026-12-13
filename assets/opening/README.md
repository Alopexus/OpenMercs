# Opening sounds

Kh0rnz's three distinct heavy footsteps are embedded as mono Opus clips.
The fourth source is identical to the first. To refresh a clip, substitute
its number for N and run this from the repository root with FFmpeg.

```
ffmpeg -i "<authorised master recording N.wav>" -ac 1 -ar 48000 -af volume=-2dB -c:a libopus -b:a 96k assets/opening/heavy-N.opus
```

The medium pulse uses Kh0rnz's existing `mw2-mpl.ogg`
in the remade sound library. The animation and sound cues share the
timeline in `crates/mercs-client/src/opening/passage.rs`.

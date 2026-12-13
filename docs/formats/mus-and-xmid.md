# MUS and XMID music resources

Status: **`MUS` record grammar, parse call, and complete symbol set confirmed;
`XMID` container identification confirmed, and its start function's zero
reference count is confirmed; `TRACK0`, the second integer and the shell's
sequences answered 2026-10-13 (wave 5, M5)**

## Source identity

| Role | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Loader | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Archive | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

Evidence type is `static` plus a read-only full-corpus scan of the `MUS` and
`XMID` groups.

## `MUS` is a CD track table, not audio

The tag invites the assumption that a `MUS` resource holds music. It does not. It
holds an ASCII sentence naming a compact-disc track.

The whole group is **26 resources totalling 199 bytes**. Every record is 7 or 8
bytes and has the form:

```text
"<track> <n>\r\n\r\n"
```

The loader parses it with a single `sscanf` of the form `"%d %d"`. The first
integer is a CD redbook track number and drives the audio-CD player. The second
integer is parsed and **is zero in every shipped record**. **Corrected
2026-10-13** (wave 5, M5; read in both builds): `sscanf` writes it to the XMIDI
sequence slot (16-bit `[0x1008B894]`, 8-bit `[0x1006AAEC]`), and the music
start then **overwrites that slot with `-1` on every path** (16-bit
`0x1000FA9A` and `0x1000FAA4`, 8-bit `0x1000ABBC`), so the second integer is
dead whatever its value, and the XMIDI path never runs. Keep it as a second
integer rather than naming it.

Both trailing blank lines are inside the record. The parse ignores them, but a
byte-exact reader should expect them.

### The symbol set is complete and has one hole

The 26 symbols are `TRACK0` and `TRACK2` through `TRACK26`. **`TRACK1` is
absent.**

That hole is the expected one. On a mixed-mode disc, track 1 is the data track
and playing it as audio produces noise. Its absence from an otherwise contiguous
run is the best available corroboration that the first integer really is a
redbook track index rather than an arbitrary identifier.

`TRACK0` exists, which a redbook player cannot address as a playable audio
track. **It is "no music"** (corrected 2026-10-13 from a `probable` "no music
or stop"; read in both builds): the music start checks the parsed track
against the disc's table of contents, first track to last (16-bit
`0x1000FA51` calling `0x10052F6E`, 8-bit `0x1003CF60`), track 0 fails, the
playing track is set to `-1`, and nothing plays. No shipped scene selects it;
the four training scenes carry no `MUSI` at all and are silent the same way.
This client's reader is `mercs_assets::mission_music`.

A `MUSI` chunk in the world data is the trigger of a `MUS` selection. See
[BWD audio selection records](bwd-audio-records.md).

## `XMID` is standard Miles XMIDI, and nothing calls it

The `XMID` group holds **32 resources**, 102 to 19,496 bytes, each a standard
Miles XMIDI sequence: an IFF container with `FORM`, `XDIR`, `INFO`, and `CAT `
structure. This is the format Miles's own tools produce, so the group is not an
in-house design and does not need one described here.

The 32 divide as 16 `MIDB*` resources and 15 `MT3*` resources — a General MIDI
bank and an MT-32 bank of the same material — plus one test file. Their names
mirror `SNDS` resource names, which is how the two banks pair up.

The load-bearing observation is negative:

> The only function that starts an `XMID` sequence has **zero references of any
> type** in the simulation module — no call, no data reference, no jump table
> entry.

The search that established this is the same exhaustive reference search used
for the renderer dispatch slots, and its method is validated by that search
recovering references where they exist.

Two consequences follow. Sequenced music does not run through the sample effects
path, and the sample effects path does not run through the music code, in either
direction. And the shipped simulation appears to play redbook CD audio, not
XMIDI, whatever the archive contains.

The 32 sequences are therefore best read as content that survived a change of
music delivery. **The shell never plays one either** (read 2026-10-13, wave 5
M5): `MW2SHELL.DLL` has a looping XMIDI sequence class (allocate and
initialise `0x10071AF0`, loop count `0x10071B96`, volume `0x10071C70`, start
`0x10071C14`, stop `0x10071C4F`) whose only users are the window procedure's
activate and deactivate arms (`0x100409F6`, `0x10040A26`), applied to an
object at `[0x100CF3C4]` that nothing writes; the constructor has no call, no
jump and no stored pointer. That is the 16-bit shell; the 8-bit shell is
packed, and its imports, which were read, carry no MCI or redbook function
either. So neither module plays MIDI, and the shell plays no CD audio.

## Reimplementation

Neither group gets a reader in this crate.

`MUS` is two integers of ASCII behind a `sscanf`. Its consumer is a compact-disc
transport, which is device state rather than archive content, and this project
does not put device state in `mercs-formats`. A reimplementation should parse the
two integers with bounded, non-panicking integer parsing rather than reproducing
`sscanf` semantics, and should reject a record whose first field is absent
instead of inheriting `sscanf`'s partial-match behaviour. Built 2026-10-13 as
`mercs_assets::mission_music::parse_record`, and held to the whole group by
`corpus_mission_music` (the 26 records name tracks 0 and 2 to 26, each its
own symbol's).

`XMID` is a documented middleware format with no in-house extension and no
traced consumer. Writing a decoder for it would be reimplementing a third party's
sequencer for content nothing loads.

## Open items

- ~~Whether the campaign shell starts `XMID` sequences.~~ Answered
  2026-10-13: it never does (above).
- ~~The second integer in a `MUS` record has no identified consumer.~~
  Answered 2026-10-13: it is written to the sequence slot and always
  overwritten (above).
- ~~Whether `TRACK0` means "stop" or "no selection".~~ Answered 2026-10-13:
  no music (above).
- Whether the one `XMID` resource that is neither `MIDB*` nor `MT3*` is a test
  file in intent as well as in name.

## Related specifications

- [SNDS audio resources](snds.md)
- [BWD audio selection records](bwd-audio-records.md)
- Audio middleware interface
- [PRJ resource archive](prj.md)

# Legacy reference environment

## Recommended layout

Use two deliberately separate environments:

| Lane | Purpose | Authority |
|---|---|---|
| 86Box + Windows 98 SE | Stable period-machine baseline | Authoritative |
| Windows 11 + compatibility wrapper | Fast iteration and convenient capture | Comparative only |

VirtualBox is an acceptable fallback for installation/file-access experiments,
but not the preferred graphics/timing reference. Windows 9x receives limited
support there, lacks Guest Additions, and cannot use the newer guest graphics
path on which VirtualBox Direct3D acceleration relies.

## Authoritative 86Box machine

Start with the following reproducible profile; record any necessary deviation:

| Component | Initial profile | Reason |
|---|---|---|
| Guest OS | Windows 98 Second Edition | Stable Win9x environment close to the game's release |
| Machine class | 1998-era Intel 440BX-compatible board | Period-correct, common PCI/AGP platform |
| CPU | Pentium II 300 MHz, one processor | Period-correct headroom without modern CPU exposure |
| RAM | 64 MB | Ample for the 16 MB minimum without extreme Win9x memory sizes |
| Graphics | Emulated 3dfx Voodoo3 3000, 16 MB if offered | Period hardware and 2D/3D support for Titanium |
| Sound | Sound Blaster 16-compatible | Simple, well-understood Windows/DOS-era baseline |
| Input | PS/2 mouse and keyboard initially | Repeatable input capture; joystick added separately |
| Network | Disabled | Isolation and reduced nondeterminism |
| Display | 640 x 480 initial game mode | Matches the documented minimum/reference composition |

The exact board/card labels available can vary by 86Box release. Preserve the
exported configuration and record the emulator build rather than silently
substituting hardware. If the Voodoo3 path fails, create a separate experimental
machine; do not mutate the known baseline without a powered-off checkpoint
clone.

## Media handling

- Use only legitimately held Windows, driver, DirectX, and game media.
- Preserve the original game-disc structure. Prefer a verified disc image over
  rebuilding an ISO from a folder, especially if the original has audio tracks,
  a significant volume label, or unusual filesystem metadata.
- Keep all images, firmware/ROMs, virtual disks, extracted files, and product
  keys outside the repository.
- Hash the game media and installed tree with `mercs-tool inventory`.
- Mount transfer media read-only where practical. A small generated ISO is safer
  and more reproducible than enabling guest networking.

## Checkpoint sequence

86Box 6.0 does not provide the VirtualBox-style snapshot workflow assumed by
the earlier draft. At each checkpoint, shut down the guest cleanly, stop the
machine, and use the manager's Clone command or make a verified cold copy of the
complete machine directory. Use these names:

1. `00-os-clean`: Windows installed, no game drivers or tools beyond baseline.
2. `01-period-drivers`: chipset, graphics, sound, and DirectX installed.
3. `02-mercs-clean`: unmodified Titanium installation, first launch not run.
4. `03-mercs-configured`: renderer/audio/input selected and a pilot created.
5. `04-capture-ready`: only reviewed capture/observation helpers added.

Never replace an earlier checkpoint. Branch a new clone for patches,
alternative drivers, or experiments. Never copy a disk image while its machine
is running.

After cloning, verify that the new configuration references its own disk image.
If a VHD is stored outside the original machine directory, the manager may leave
both configurations pointing at that shared external disk. In that case, while
both machines are fully stopped, make a separate cold VHD copy and update the
checkpoint configuration to reference it before either machine is restarted.

## Installation and baseline checklist

1. Record the 86Box version and preserve its configuration metadata.
2. Install Windows 98 SE and the chosen period drivers while networking is off.
3. Mount the original game media, install both color-depth variants if offered,
   and preserve the resulting installed directory before first launch.
4. Record installed-file and media inventories separately.
5. Launch the unmodified game, select the renderer explicitly, and note every
   warning, crash, registry entry, generated file, and configuration change.
6. Confirm the title screen, shell, MechLab, mission loading, one playable run,
   and a clean shutdown. Capture these only when a concrete comparison requires
   retained primary evidence.
7. Export only metadata and deliberate observations to this repository.

## Reference capture rules

- Capture the emulator window and audio from the Windows 11 host. Do not install
  invasive capture software in Windows 98 unless needed for a specific test.
- Disable variable speed/turbo modes and record host/emulator frame limiting.
- Begin every measured run from a named checkpoint clone or saved-game hash.
- Record input device, renderer, resolution, difficulty, economy mode, chassis,
  mission, and every non-default setting.
- Run timing-sensitive experiments at least three times and report variance.
- Use the template in [reference-run-template.md](reference-run-template.md).
- Tag claims as `behavior`, `dynamic`, or `inference` according to the
  [research protocol](research-protocol.md).

### OBS baseline capture profile

OBS Studio supplies continuous video, timing context, and host-rendered audio.
Use 86Box's built-in screenshots as the companion evidence for important still
frames, since those avoid video encoding and presentation scaling.

Installed host capture tool at baseline:

- OBS Studio 32.1.2
- Executable: `C:\Program Files\obs-studio\bin\64bit\obs64.exe`
- SHA-256: `738BC532219CF526000B5448CB2EFDB57E9129E25A6B5E6F0E0DBB95F4E3EC2E`

Create an OBS scene named `MW2 Reference` with these settings:

- Source: **Window Capture**, targeting the 86Box virtual-machine window.
- Capture method: **Automatic**.
- Client Area: enabled.
- Capture Cursor: disabled.
- Base and output canvas: 1280x960, a 2x integer presentation of 640x480.
- Frame rate: 60 fps.
- Source scale filtering: Point.
- Recording container: MKV.
- Recording quality: Indistinguishable Quality, Large File Size, or a hardware
  encoder using constant-quality mode around CQP 14-16.
- Rescale output: disabled.
- Audio: 48 kHz stereo.
- Desktop Audio: enabled and verified in the mixer.
- Microphone/Auxiliary Audio: disabled or muted.
- Recording directory: `ref_env\reference-captures\<run-id>`.

Desktop Audio is intentional: the reference machine uses the host system MIDI
device, so capturing only an application audio stream could omit music. Silence
notifications and close other audio-producing applications during a run.

Before the first controlled run, record a 30-second shakedown containing the
Windows desktop, game launch, main-menu animation, sound effects, and music.
Check that the result has no black frame, incorrect crop, interpolation blur,
speed-up, frame-pacing problem, or missing audio.

## Windows 11 comparative lane

Work only on a disposable copy of the installed game:

1. Attempt an unwrapped launch and record the exact failure.
2. Try one compatibility mechanism at a time and retain its version/config/log.
3. Start with a wrapper that covers old DirectDraw/Direct3D APIs. A pure
   DirectDraw software-renderer wrapper is insufficient for a Direct3D path.
4. Keep renderer, input, sound, CD/media, and executable-affinity changes as
   independent experiments.
5. Compare menu flow, mission load, movement timing, weapon timing, color/fog,
   audio, and input response against the 86Box capture.

Do not patch executables, remove media checks, or fold wrapper DLLs into the new
engine repository. A custom shim may later log API behavior from a private copy,
but that is a separate research decision.

## Completion criteria

The reference laboratory is ready when:

- a named checkpoint clone boots the game reproducibly;
- installed and media trees have stored local inventories;
- at least one mission is playable from briefing through debrief and can be
  captured on demand;
- a reference-run record can identify every relevant environment input; and
- the clean installed directory is available read-only to project tools.

## External references

- [86Box project and supported scope](https://github.com/86Box/86Box)
- [86Box releases](https://github.com/86Box/86Box/releases)
- [Oracle VirtualBox Windows Guest Additions support](https://docs.oracle.com/en/virtualization/virtualbox/7.0/user/guestadditions.html)
- [Oracle VirtualBox legacy guest support notes](https://docs.oracle.com/en/virtualization/virtualbox/6.0/user/guestossupport.html)
- [DxWrapper project](https://github.com/elishacloud/dxwrapper)

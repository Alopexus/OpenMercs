# Driving and watching the client on the Mac

Scripts for testing what the owner sees on the M2, without the owner at the
keyboard: they start the client, step through the shell's menus, swing the
mouse or press keys, capture the screen, and stop the client themselves.
They were written on 2026-11-30 to chase the shell-to-flight fault
(`crates/mercs-client/src/handover.rs`).

**Permissions.** VS Code (or the terminal that runs them) needs
Screen Recording for `screencapture`, and Accessibility for the mover and
the key poster to post events (System Settings, Privacy & Security; restart
the app after granting). `build.sh` compiles the two Swift helpers into
`bin/` (ignored) on first use.

**The screen is taken over** while a script runs: the client opens
fullscreen and the mouse moves. Each script stops the client at its end
(SIGTERM, then SIGKILL) and never leaves one running.

| Script | What it does |
| --- | --- |
| `pace_check.sh <out> <args or ia> [KEY=VALUE ...]` | Runs a flight until it has printed three frame-rate lines. `ia` reaches Instant Action through the menus with `MERCS_SHELL_PAD_SCRIPT`. It reports whether the pacing guard engaged (UNPACED) and the rates. Add `MERCS_FRAME_LOG=<csv>` and read the CSV with `stepdist.py`. |
| `capture.sh <out> <args or ia> [KEY=VALUE ...]` | Waits for the flight's first frame-rate line, then swings the mouse for 20 s while capturing the screen about 4 times a second. |
| `two_flights.sh <out> [steps ...]` | Instant Action, then leaves the mission by the given steps, so the shell takes Instant Action again; captures once a second. To abort the mission: `esc click:840,680 click:840,524` (Abort, then the confirmation's Abort). Posted Return keys are ignored by the mission menu. `EXTRA=KEY=VALUE` adds one lever. |
| `tour.sh <out> <scene> [KEY=VALUE ...]` | A scene's frame cost at his settings: the standard run's script recorded on the scene with no window (so the recording names the remade sheets a played flight collides with), then replayed fullscreen with `MERCS_FRAME_LOG` and `MERCS_REPLAY_CLOSE=1`. `REPLAY_ONLY=1` replays the folder's recording again. Takes no input from the mouse or keys. |
| `frames.py <frames.csv> [label]`, `phases.py <run dir>...` | A frame log by refreshes missed, and by the script's stretches (quiet, weapons, after), measured from the flight's first frame. With `MERCS_VSYNC=off` their medians compare levers. |
| `stepdist.py <frames.csv>` | Frame intervals against the 60 Hz refresh, the image wait, and the steps per frame. A display-paced flight is about 99% on the refresh with a 10 to 23 ms wait. |
| `hudcount.sh <dir of sNNN.jpg> [first]` | For each capture, whether the Enhanced HUD's compass bar is drawn (H) or not (.). |
| `sheets.sh <run dir>`, `sheet.py` | 16-up contact sheets of a run's captures, to look at with an image viewer. |
| `bin/mover <s> <px> <period>`, `bin/keys <step>...` | The mouse swing, and keys (`esc`, `down`, `up`, `return`, `left`, `right`) or `click:X,Y` in screen points. |

The shell's menu: the first Down gives the title menu focus on MERCENARY
COMMANDER; Instant Action is three more. `MERCS_SHELL_PAD_SCRIPT` counts
the shell's own frames, so give each step about 30 frames
(`40:Down,70:Down,100:Down,130:Down,170:Accept`). A shell drawn in software
needs single-digit frames.

Faults on the Mac can be intermittent: judge a change by several runs, not
one. A single clean run has turned out to be luck.

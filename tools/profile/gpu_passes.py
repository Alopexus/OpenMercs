"""The Catapult cockpit's per-pass GPU profile (the Enhanced world plan's B1).

Runs `mercs-client --selftest sig2scn1 --mech catapult` under the profile
lever (`MERCS_SELFTEST_PROFILE`) with the per-pass GPU timers
(`crates/mercs-client/src/hardware/gpu_timer.rs`) at each resolution and
preset asked for, and writes one table per configuration:

  * `parts` runs (hold on): each row's mean, 95th percentile and worst, in
    milliseconds, over the frames that count;
  * `frame` runs (hold on): the frame's span alone, the independent
    measurement the rows' sum is held to;
  * one `hold off` run: the CPU's phase split, whose `device` phase and whole
    frames the hold would inflate.

`parts` and `frame` alternate, `--repeats` times each, because run-to-run
spread on the GPU is about 0.3 ms. Nothing
else may run on the machine for figures to be quoted; under load, label them
preliminary.

    python tools/profile/gpu_passes.py --exe <mercs-client.exe> --out <new folder>
        [--resolutions 3840x2160,2016x2240] [--presets classic,enhanced]
        [--seconds 20] [--repeats 2]

`--out` must not exist yet (a file open in a viewer will not overwrite).
`MERCS_PRJ` must be set, or `--prj` given. Run from the project root. Every
run's stdout and per-frame CSV are kept beside `summary.md` and
`summary.csv`. A run that exits non-zero stops the script.
"""
import argparse
import csv
import datetime
import os
import re
import subprocess
import sys
from pathlib import Path

SCENE = ["--selftest", "sig2scn1", "--mech", "catapult"]

# The selftest flies the Enhanced ruleset and presentation when no career
# is loaded (`campaign::flight_rules`); Classic is every lever's classic
# word, the remade Mechs kept, since the remade cockpit is what is measured.
COMMON = {
    "MERCS_MECHS": "remade",
    "MERCS_RENDERER": "hardware",
    "MERCS_SELFTEST_PROFILE": "1",
    # A target held, so the HUD's target pane draws a view.
    "MERCS_SELFTEST_LOCK": "scanned",
}
PRESETS = {
    "enhanced": {
        "MERCS_TEXTURE_FILTER": "linear",
        "MERCS_ENHANCED_HUD": "1",
    },
    "classic": {
        "MERCS_DURABILITY": "1",
        "MERCS_LEG_LOSS": "classic",
        "MERCS_ARMOUR_FACING": "classic",
        "MERCS_CONVERGENCE": "classic",
        "MERCS_AI_LINE_OF_FIRE": "classic",
        "MERCS_AI_WRECKS": "classic",
        "MERCS_FLYERS": "classic",
        "MERCS_RETICLE": "classic",
        "MERCS_AUDIO_PAN": "classic",
        "MERCS_TEXTURE_FILTER": "nearest",
        "MERCS_FADES": "lookup",
        "MERCS_EIGHT_BIT": "1",
        "MERCS_DAMAGE_SHADE": "classic",
        "MERCS_EFFECT_DEPTH": "classic",
        "MERCS_DEATH_CARD": "classic",
        "MERCS_CORNER_MARKS": "classic",
        "MERCS_VIEW_PITCH": "level",
        "MERCS_ENHANCED_HUD": "0",
        "MERCS_WORLD_FAN": "original",
        "MERCS_LIGHT_FALLOFF": "off",
    },
}

ROW = re.compile(r'^profile: gpu row "(?P<label>[^"]+)" mean (?P<mean>[\d.]+) p95 (?P<p95>[\d.]+) max (?P<max>[\d.]+) ms')
TIMERS = re.compile(r"^profile: gpu timers: (?P<text>level .*)$")
CPU = re.compile(r"^profile: total steps (?P<steps>[\d.]+) ms/frame, frame hooks (?P<hooks>[\d.]+) ms/frame; (?P<frames>\d+) frames: frame (?P<frame>[\d.]+) ms, (?P<rest>.*)$")
PHASE = re.compile(r"(?P<name>[a-z]+) (?P<mean>[\d.]+) \(worst (?P<worst>[\d.]+)\)")
WHOLE = re.compile(r"^profile: whole frames (?P<text>.*)$")


def run(exe, prj, env_extra, log, seconds):
    env = dict(os.environ)
    env.update(COMMON)
    env.update(env_extra)
    env["MERCS_PRJ"] = prj
    env["MERCS_SELFTEST_SECONDS"] = str(seconds)
    with open(log, "w", encoding="utf-8", errors="replace") as out:
        status = subprocess.run([exe, *SCENE], env=env, stdout=out, stderr=subprocess.STDOUT).returncode
    text = Path(log).read_text(encoding="utf-8", errors="replace")
    if status != 0:
        sys.exit(f"{log}: exit status {status}")
    rows, timers, cpu, whole = {}, None, None, None
    for line in text.splitlines():
        if m := ROW.match(line):
            rows[m["label"]] = (float(m["mean"]), float(m["p95"]), float(m["max"]))
        elif m := TIMERS.match(line):
            timers = m["text"]
        elif m := CPU.match(line):
            phases = {p["name"]: (float(p["mean"]), float(p["worst"])) for p in PHASE.finditer(m["rest"])}
            cpu = {
                "steps": float(m["steps"]),
                "hooks": float(m["hooks"]),
                "frames": int(m["frames"]),
                "frame": float(m["frame"]),
                "phases": phases,
            }
        elif m := WHOLE.match(line):
            whole = m["text"]
    if timers is None:
        sys.exit(f"{log}: no GPU timer report; is this a build with hardware/gpu_timer.rs?")
    if "timers off" in text:
        sys.exit(f"{log}: the timers are off on this adapter")
    return {"rows": rows, "timers": timers, "cpu": cpu, "whole": whole}


def merge(runs):
    """The mean of each row's mean and p95 over runs, and the worst max."""
    labels = []
    for r in runs:
        for label in r["rows"]:
            if label not in labels:
                labels.append(label)
    merged = {}
    for label in labels:
        values = [r["rows"].get(label, (0.0, 0.0, 0.0)) for r in runs]
        merged[label] = (
            sum(v[0] for v in values) / len(values),
            sum(v[1] for v in values) / len(values),
            max(v[2] for v in values),
            [v[0] for v in values],
        )
    return merged


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--exe", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--prj", default=os.environ.get("MERCS_PRJ"))
    parser.add_argument("--resolutions", default="3840x2160,2016x2240")
    parser.add_argument("--presets", default="classic,enhanced")
    parser.add_argument("--seconds", type=int, default=20)
    parser.add_argument("--repeats", type=int, default=2)
    args = parser.parse_args()
    if not args.prj:
        sys.exit("MERCS_PRJ is not set and --prj was not given")
    if args.seconds % 10:
        sys.exit("--seconds must be a multiple of ten: the CPU split folds every ten seconds")
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=False)
    summary = [
        "# The Catapult cockpit's GPU passes",
        "",
        f"{datetime.datetime.now():%Y-%m-%d %H:%M}, `{args.exe}`, {args.seconds} s runs, "
        f"{args.repeats} of each level. Preliminary unless nothing else ran on the machine.",
        "",
    ]
    table = []
    for resolution in args.resolutions.split(","):
        for preset in args.presets.split(","):
            name = f"{preset}-{resolution}"
            base = {"MERCS_RESOLUTION": resolution, **PRESETS[preset]}
            parts, frames = [], []
            for k in range(args.repeats):
                for level, into in (("parts", parts), ("frame", frames)):
                    stem = out / f"{name}-{level}-{k + 1}"
                    env = {**base, "MERCS_SELFTEST_PROFILE_GPU": level, "MERCS_SELFTEST_PROFILE_CSV": str(stem) + ".csv"}
                    print(f"{name}: {level} run {k + 1}", flush=True)
                    into.append(run(args.exe, args.prj, env, str(stem) + ".txt", args.seconds))
            stem = out / f"{name}-holdoff"
            env = {**base, "MERCS_SELFTEST_PROFILE_HOLD": "0", "MERCS_SELFTEST_PROFILE_CSV": str(stem) + ".csv"}
            print(f"{name}: hold off", flush=True)
            hold_off = run(args.exe, args.prj, env, str(stem) + ".txt", args.seconds)
            rows = merge(parts)
            spans = merge(frames)["frame span"]
            sum_rows = rows["sum of rows"]
            summary += [f"## {preset}, {resolution}", ""]
            for r in parts:
                summary.append(f"- parts: {r['timers']}")
            for r in frames:
                summary.append(f"- frame: {r['timers']}")
            summary += [
                "",
                "| row | mean ms | p95 ms | worst ms | share of span |",
                "| --- | ---: | ---: | ---: | ---: |",
            ]
            span_mean = rows["frame span"][0] or 1.0
            for label, (mean, p95, worst, per_run) in rows.items():
                if label in ("hold (not in the frame)", "CPU recording (beside the hold)"):
                    continue
                share = "" if label in ("frame span", "sum of rows") else f"{100 * mean / span_mean:.1f}%"
                summary.append(f"| {label} | {mean:.3f} | {p95:.3f} | {worst:.3f} | {share} |")
                table.append({"config": name, "row": label, "mean_ms": f"{mean:.4f}", "p95_ms": f"{p95:.4f}", "worst_ms": f"{worst:.4f}", "runs": " ".join(f"{v:.3f}" for v in per_run)})
            summary.append(
                f"| **independent: frame span, `frame` runs** | {spans[0]:.3f} | {spans[1]:.3f} | {spans[2]:.3f} | "
                f"rows' sum {100 * (sum_rows[0] - spans[0]) / (spans[0] or 1.0):+.1f}% |"
            )
            table.append({"config": name, "row": "independent frame span", "mean_ms": f"{spans[0]:.4f}", "p95_ms": f"{spans[1]:.4f}", "worst_ms": f"{spans[2]:.4f}", "runs": " ".join(f"{v:.3f}" for v in spans[3])})
            cpu = hold_off["cpu"]
            summary += ["", f"CPU, hold off ({cpu['frames'] if cpu else 0} frames): "]
            if cpu:
                phases = ", ".join(f"{n} {m:.2f}" for n, (m, _w) in cpu["phases"].items() if m >= 0.005)
                summary.append(f"steps {cpu['steps']:.2f} ms, hooks {cpu['hooks']:.2f} ms, compose {cpu['frame']:.2f} ms: {phases}.")
                for n, (m, w) in cpu["phases"].items():
                    table.append({"config": name, "row": f"cpu {n}", "mean_ms": f"{m:.4f}", "p95_ms": "", "worst_ms": f"{w:.4f}", "runs": ""})
            summary += [f"Whole frames, hold off: {hold_off['whole']}.", ""]
            ho = hold_off["rows"]
            if "frame span" in ho:
                busy = ho["frame span"][0] - ho.get("between submissions (hold off)", (0.0,))[0]
                summary += [f"Hold off, the GPU's busy time {busy:.3f} ms of a {ho['frame span'][0]:.3f} ms span (the rest waits on the CPU).", ""]
    (out / "summary.md").write_text("\n".join(summary) + "\n", encoding="utf-8")
    with open(out / "summary.csv", "w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=["config", "row", "mean_ms", "p95_ms", "worst_ms", "runs"])
        w.writeheader()
        w.writerows(table)
    print(f"wrote {out / 'summary.md'}")


if __name__ == "__main__":
    main()

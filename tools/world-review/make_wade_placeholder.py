"""The placeholder wading splash, assets/sounds/wade.wav (item 11).

A slosh, a thump and droplets: 0.55 s, 44.1 kHz mono 16-bit, from seeded
noise, so it remakes byte for byte. Run: python make_wade_placeholder.py <out.wav>
"""
import sys
import wave

import numpy as np

RATE = 44_100
LENGTH = 0.55
rng = np.random.default_rng(11)
t = np.arange(int(RATE * LENGTH)) / RATE


def band(noise, low, high):
    spectrum = np.fft.rfft(noise)
    freqs = np.fft.rfftfreq(len(noise), 1 / RATE)
    shape = np.exp(-0.5 * ((np.log(np.maximum(freqs, 1)) - np.log((low * high) ** 0.5)) / (np.log(high / low) / 2.5)) ** 2)
    return np.fft.irfft(spectrum * shape, len(noise))


# The slosh: water pushed aside, a quick rise and a long fall.
slosh = band(rng.standard_normal(len(t)), 350, 2_600)
slosh *= np.minimum(t / 0.018, 1.0) * np.exp(-t / 0.16)
# A second, later wash as the water falls back.
wash = band(rng.standard_normal(len(t)), 500, 4_000)
wash *= np.exp(-((t - 0.22) / 0.09) ** 2)
# The thump of the foot going in.
thump = np.sin(2 * np.pi * (95 - 40 * t) * t) * np.exp(-t / 0.06) * np.minimum(t / 0.004, 1.0)
# Droplets falling back: short bright ticks.
drops = np.zeros(len(t))
for _ in range(14):
    at = int(RATE * rng.uniform(0.08, 0.5))
    n = int(RATE * 0.006)
    if at + n >= len(t):
        continue
    tick = band(rng.standard_normal(n * 8), 2_500, 7_000)[:n]
    drops[at:at + n] += tick * np.hanning(n) * rng.uniform(0.3, 1.0)
mix = 1.0 * slosh / np.abs(slosh).max() + 0.45 * wash / np.abs(wash).max() + 0.6 * thump + 0.35 * drops / max(np.abs(drops).max(), 1e-9)
# Fade the tail to silence.
mix *= np.minimum((LENGTH - t) / 0.05, 1.0)
mix *= 0.7 / np.abs(mix).max()
samples = (mix * 32_767).astype(np.int16)
with wave.open(sys.argv[1], "wb") as out:
    out.setnchannels(1)
    out.setsampwidth(2)
    out.setframerate(RATE)
    out.writeframes(samples.tobytes())
print(len(samples) / RATE, float(np.abs(mix).max()), float(np.sqrt(np.mean(mix ** 2))))

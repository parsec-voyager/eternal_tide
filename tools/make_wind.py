"""Make the game's wind (godot/sounds/wind.wav, played by godot/sound.gd), synthesized from nothing but numbers, so it's
the game's own and can be made again:

    python3 tools/make_wind.py [--out <file>]

It needs numpy. The same seed makes the same file.

A soft wind in stereo, looped forever while flying, played lower and slower at a crawl and up to 1.5 times as high at
full speed (sound.gd's WIND_PITCH). So:
- it closes on itself: its noise is shaped in the frequency domain of the whole loop, which is circular, a slice of
  time at a time under windows that go round the loop's end, and everything that changes over it (the gusts, the
  whistles' pitch) makes a whole number of turns in it;
- no hiss: nothing is made above TOP, and what's there falls away from a few hundred hertz up, as the wind round a
  canopy does, not a fan's;
- the two ears' noise is the same in the deep and their own further up, which is what makes it wide, and all of it is
  still there played to one ear.
"""

import argparse
import os
import wave

import numpy as np

RATE = 22050        # enough for TOP, at half the size
SECONDS = 24
TOP = 5000.0        # Hz
PEAK = 0.5          # of full scale: what its highest samples lean against
CREST = 3.0         # PEAK over its loudness (RMS) before that: a noise's rare high samples bent over, not heard, and all
                    # of it as much louder for the same peak
SEED = 20261223
SLICE = 1024        # samples: a slice of time shaped alike, a new one every quarter of it


def turns(n, count, phase):
    """A sine making a whole number of turns over the n slices of the loop, from -1 to 1"""
    return np.sin(2 * np.pi * (count * np.arange(n) / n + phase))


def wander(rng, n, most):
    """A slow wandering that closes on itself, from about -1 to 1: sines of 1 to most turns a loop, the slower the
    larger"""
    out = sum(turns(n, k, rng.uniform()) / k ** 0.7 for k in range(1, most + 1))
    return out / np.abs(out).max()


def shaped(noise, shape):
    """Noise (a loop) with its spectrum's magnitude multiplied by shape[slice, frequency]"""
    n, hop = len(noise), SLICE // 4
    window = np.sin(np.pi * (np.arange(SLICE) + 0.5) / SLICE) ** 2
    out = np.zeros(n)
    for k in range(n // hop):
        at = (k * hop + np.arange(SLICE)) % n
        out[at] += np.fft.irfft(np.fft.rfft(noise[at] * window) * shape[k], SLICE) * window
    return out


def wind(rng):
    hop = SLICE // 4
    n = SECONDS * RATE // hop * hop
    slices = n // hop
    f = np.maximum(np.fft.rfftfreq(SLICE, 1 / RATE), 1.0)
    gusts = wander(rng, slices, 7)
    # The body: a broad low rush, swelling and brightening a little with the gusts
    corner = 260.0 * 2 ** (0.45 * gusts)
    body = 1 / np.sqrt(1 + (f[None, :] / corner[:, None]) ** 2.6) * (1 + 0.35 * gusts)[:, None]
    body *= f / np.sqrt(f ** 2 + 60.0 ** 2)
    # The whistles: three soft peaks that wander up and down, each coming and going by itself
    for middle, wide, strength in ((420.0, 0.16, 0.5), (760.0, 0.13, 0.26), (1350.0, 0.12, 0.12)):
        pitch = middle * 2 ** (0.4 * wander(rng, slices, 9))
        there = np.clip(0.5 + 0.7 * wander(rng, slices, 6) + 0.25 * gusts, 0.0, None)
        body += strength * there[:, None] * np.exp(-0.5 * (np.log2(f[None, :] / pitch[:, None]) / wide) ** 2)
    body *= 1 / (1 + (f / (0.75 * TOP)) ** 8) * (f < TOP)
    # What the ears share: all of the deep, a third of the rest
    shared = np.sqrt(0.33 + 0.67 / (1 + (f / 220.0) ** 4))
    both = shaped(rng.standard_normal(n), body * shared)
    ears = [both + shaped(rng.standard_normal(n), body * np.sqrt(1 - shared ** 2)) for _ear in range(2)]
    return np.stack(ears, axis=1)


def write_wav(path, x):
    x = x - x.mean(axis=0)
    x = PEAK * np.tanh(x / (CREST * np.sqrt((x ** 2).mean())))
    with wave.open(path, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(np.round(x * 32767).astype("<i2").tobytes())


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", default=os.path.join(here, "..", "godot", "sounds", "wind.wav"))
    args = parser.parse_args()
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    x = wind(np.random.default_rng(SEED))
    write_wav(args.out, x)
    print(f"{os.path.basename(args.out)}: {len(x) / RATE:.2f} s")


if __name__ == "__main__":
    main()

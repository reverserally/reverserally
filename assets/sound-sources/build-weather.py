# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.3.5"]
# ///
"""Synthesize the RR sound pack's rain loops and thunder. Run with uv run."""

import argparse
import io
import wave
from pathlib import Path

import numpy as np

RATE = 22_050
PACK = Path(__file__).resolve().parent.parent / "sounds" / "RR"

# Broad EQ for the heavy rain bed and its close drops together, in Hz and dB.
HEAVY_EQ = [(20, -19), (85, -4.5), (170, -8), (500, -2), (950, 0),
            (2200, -1.5), (5600, 0), (7500, -2), (11025, -10)]

# Tone of the soft loop's steady rain and of the drops landing in it.
SOFT_BED_EQ = [
    (30, -48), (42, -44.5), (53, -40), (67, -36), (76, -35), (95, -35.5),
    (107, -34), (120, -32.5), (135, -36), (151, -39), (170, -40.5), (190, -41),
    (240, -40), (302, -37), (428, -37), (480, -39), (605, -39), (679, -37.5),
    (762, -35), (855, -34), (960, -34), (1078, -34.5), (1210, -36),
    (1378, -36.5), (1723, -38), (2067, -39), (2412, -40.5), (2756, -41),
    (3445, -41), (4134, -42), (5168, -42), (6202, -43.5), (7235, -44),
    (8269, -44.5), (9302, -46.5), (10336, -48), (10680, -49.5), (11025, -52.5),
]
SOFT_DROP_EQ = [
    (20, -60), (2000, -26), (2756, -17), (3101, -13), (3445, -8.5),
    (4134, -5), (4823, -1.5), (5512, -0.5), (6891, 0), (8269, -1),
    (9647, -3), (10336, -3), (11025, -5),
]


def tone(hz, eq):
    """Gain per FFT bin for a curve given as (Hz, dB) points."""
    bands, gains = np.array(eq).T
    gain = 10 ** (np.interp(np.log2(np.maximum(hz, 1)), np.log2(bands), gains) / 20)
    gain[0] = 0
    return gain


def soft_rain(frames, seed):
    """Steady light rain with sparse, very short drops of widely varying size."""
    rng = np.random.Generator(np.random.PCG64(seed))
    hz = np.fft.rfftfreq(frames, 1 / RATE)
    bed = np.fft.irfft(np.fft.rfft(rng.standard_normal(frames)) * tone(hz, SOFT_BED_EQ), n=frames)
    # The steady rain swells and fades by a fraction of a decibel.
    swell = np.fft.rfft(rng.standard_normal(frames)) / (1 + (hz / 10) ** 2)
    swell[0] = 0
    swell = np.fft.irfft(swell, n=frames)
    bed *= 10 ** (0.6 * swell / swell.std() / 20)

    dull = np.zeros(frames)
    bright = np.zeros(frames)
    for start in rng.integers(frames, size=round(frames / RATE * 78)):
        # Most drops are faint. A few land close and loud.
        size = min(1 + rng.pareto(1.8), 15)
        hits = [(0, 1.0)]
        # A bigger drop is more likely to scatter splashes over the next few
        # milliseconds.
        if rng.random() < 0.12 * size:
            hits += [(rng.exponential(0.004), rng.uniform(0.25, 0.9))
                     for _ in range(rng.geometric(0.5))]
        for delay, scale in hits:
            # Each hit is a burst of noise that dies away within a millisecond,
            # so no two drops share a waveform or a pitch.
            decay = RATE * np.exp(rng.uniform(np.log(0.00009), np.log(0.0006)))
            length = max(2, int(np.ceil(6 * decay)))
            burst = rng.standard_normal(length) * np.exp(-np.arange(length) / decay)
            burst *= size * scale / np.sqrt(np.sum(burst**2))
            at = (start + round(delay * RATE) + np.arange(length)) % frames
            # Drops differ in colour: some are a dull tick, others a bright one.
            colour = rng.beta(0.35, 0.35)
            dull[at] += np.sqrt(2 * colour) * burst
            bright[at] += np.sqrt(2 - 2 * colour) * burst
    high = (hz / 4500) ** 4 / (1 + (hz / 4500) ** 4)
    drops = np.fft.rfft(dull) * np.sqrt(1 - high) + np.fft.rfft(bright) * np.sqrt(high)
    drops = np.fft.irfft(drops * tone(hz, SOFT_DROP_EQ), n=frames)

    # The drops carry about a quarter of the loop's power.
    bed *= np.sqrt(0.76 / np.mean(bed**2))
    drops *= np.sqrt(0.24 / np.mean(drops**2))
    return bed + drops


def spray(frames, rng, drops_per_second):
    """Place distinct splashes and the diffuse rain audible around each one."""
    drops = np.zeros(frames)
    wash = np.zeros(frames)
    count = round(frames / RATE * drops_per_second)
    # Reserve part of each interval for a gap, including the one at the seam.
    gaps = 0.3 + rng.exponential(0.7, count)
    starts = np.rint(frames * np.cumsum(gaps) / gaps.sum()).astype(int)
    wash_samples = np.arange(-round(RATE * 0.035), round(RATE * 0.035) + 1)
    wash_envelope = np.hanning(len(wash_samples))
    for start in starts + rng.integers(frames):
        width = rng.uniform(0.00028, 0.00085)
        pitch = rng.triangular(2500, 8200, 10200)
        level = rng.uniform(0.35, 1.0) ** 1.5
        near = (start + wash_samples) % frames
        wash[near] = np.maximum(wash[near], np.sqrt(level) * wash_envelope)
        radius = round(3 * width * RATE)
        samples = np.arange(-radius, radius + 1)
        time = samples / RATE
        envelope = np.exp(-0.5 * (time / width) ** 2)
        for _ in range(3):
            # Water breaks up over a few milliseconds. Offset the crests so
            # they don't all arrive as one impact with the same decay.
            offset = round(RATE * rng.uniform(0, 2 * width))
            hz = pitch * rng.uniform(0.82, 1.07)
            sweep = rng.uniform(-0.08, 0.08) * hz / width
            phase = 2 * np.pi * (hz * time + 0.5 * sweep * time**2 + rng.random())
            drops[(start + offset + samples) % frames] += level * envelope * np.sin(phase)
    return drops, wash


def heavy_rain(*, frames, seed, eq, drops_per_second, spray_level, wash_floor):
    rng = np.random.Generator(np.random.PCG64(seed))
    bed = rng.standard_normal(frames)
    drops, wash = spray(frames, rng, drops_per_second)
    bed *= wash_floor + (1.10 - wash_floor) * wash
    drops *= spray_level / np.sqrt(np.mean(drops**2))

    # Leave room for the spray in the upper octaves of the wash.
    hz = np.fft.rfftfreq(frames, 1 / RATE)
    bed_gain = 1 - spray_level**2 * np.exp(-0.5 * ((hz - 6700) / 2400)**2)
    spectrum = bed_gain * np.fft.rfft(bed) + np.fft.rfft(drops)
    bands, gains = np.array(eq).T
    gain_db = np.interp(np.log2(np.maximum(hz, 1)), np.log2(bands), gains)
    spectrum[0] = 0
    signal = np.fft.irfft(spectrum * 10 ** (gain_db / 20), n=frames)
    return signal


def thunder(seconds=64, seed=0x36F17A8D):
    """Three distant rolls apart in one loop, with long silent gaps between."""
    frames = seconds * RATE
    noise = np.empty(frames)
    low = np.empty(frames)
    deep = np.empty(frames)
    state, low_value, deep_value = seed, 0.0, 0.0
    for i in range(frames):
        # Xorshift, so the rumble is the same on every machine.
        state ^= (state << 13) & 0xFFFFFFFF
        state ^= state >> 17
        state ^= (state << 5) & 0xFFFFFFFF
        value = state / 0xFFFFFFFF * 2 - 1
        low_value += (value - low_value) * 0.028
        deep_value += (value - deep_value) * 0.006
        noise[i], low[i], deep[i] = value, low_value, deep_value
    time = np.arange(frames) / RATE
    rumble = np.zeros(frames)
    for start, duration, pitch in [(8, 7, 37), (29, 9, 43), (51, 8, 32)]:
        age = time - start
        heard = (age >= 0) & (age < duration)
        age = age[heard]
        envelope = np.minimum(age / 0.7, 1) * (1 - age / duration) ** 2
        roll = 0.65 + 0.35 * np.sin(age * 3.7 + np.sin(age * 1.3))
        bass = np.sin(age * 2 * np.pi * pitch + np.sin(age * 2.1))
        rumble[heard] += (low[heard] * 1.8 + deep[heard] * 3.5 + bass * 0.22) * envelope * roll
    pcm = np.trunc(np.clip(rumble, -0.98, 0.98) * 32767)
    stream = io.BytesIO()
    with wave.open(stream, "wb") as wav:
        wav.setparams((1, 2, RATE, len(pcm), "NONE", "not compressed"))
        wav.writeframes(pcm.astype("<i2").tobytes())
    return stream.getvalue()


def encode(signal, level_db):
    signal *= 10 ** (level_db / 20) / np.sqrt(np.mean(signal**2))
    pcm = np.rint(signal * 32768)
    if pcm.min() < -32768 or pcm.max() > 32767:
        raise ValueError("Rain loop would clip")
    stream = io.BytesIO()
    with wave.open(stream, "wb") as wav:
        wav.setparams((1, 2, RATE, len(pcm), "NONE", "not compressed"))
        wav.writeframes(pcm.astype("<i2").tobytes())
    return stream.getvalue()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare without writing")
    args = parser.parse_args()
    files = {
        "rain-soft.wav": encode(soft_rain(49_664, seed=27), level_db=-41.2),
        "rain-heavy.wav": encode(
            heavy_rain(
                frames=57_856, seed=9182, eq=HEAVY_EQ,
                drops_per_second=38, spray_level=0.32, wash_floor=0.80,
            ),
            level_db=-30.3,
        ),
        "thunder.wav": thunder(),
    }
    for name, data in files.items():
        path = PACK / name
        if args.check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"Regenerate {path}")
        else:
            path.write_bytes(data)


if __name__ == "__main__":
    main()

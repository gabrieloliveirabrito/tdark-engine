"""Reproduce original, deterministic demo footstep samples (no external recordings)."""
from pathlib import Path
import math
import random
import struct
import wave

ASSETS = Path(__file__).resolve().parents[1] / "Assets"
RATE = 22050


def synthesize(surface: str, variant: int) -> bytes:
    rng = random.Random(f"tdark:{surface}:{variant}")
    duration, frequency, decay, brightness = {
        "stone": (0.16, 95, 28, 0.25),
        "wood": (0.20, 145, 23, 0.12),
        "metal": (0.28, 320, 17, 0.42),
    }[surface]
    frequency *= 1 + variant * 0.045
    samples = []
    low = 0.0
    for index in range(int(RATE * duration)):
        t = index / RATE
        low += brightness * (rng.uniform(-1, 1) - low)
        body = math.sin(2 * math.pi * frequency * t) * 0.40
        if surface == "metal":
            body += 0.13 * math.sin(2 * math.pi * frequency * 2.71 * t)
        envelope = min(1, t / 0.002) * math.exp(-decay * t)
        tail = min(1, max(0, (duration - t) / 0.015))
        value = max(-1, min(1, (low * 0.55 + body) * envelope * tail))
        samples.append(struct.pack("<h", round(value * 32767)))
    return b"".join(samples)


if __name__ == "__main__":
    ASSETS.mkdir(parents=True, exist_ok=True)
    for surface in ("stone", "wood", "metal"):
        for variant in range(2):
            path = ASSETS / f"step-{surface}-{variant + 1}.wav"
            with wave.open(str(path), "wb") as output:
                output.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
                output.writeframes(synthesize(surface, variant))
            print(path.name)

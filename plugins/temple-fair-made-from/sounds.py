"""Makes the three sounds of the look, like the wooden bars of a ranat. `python3 sounds.py ../temple-fair`"""

import sys
import wave
from math import exp, pi, sin
from pathlib import Path

RATE = 22_050


def sound(name, seconds, strokes):
    """Each stroke has its second, its pitch in Hz and its strength."""
    samples = [0.0] * int(seconds * RATE)
    for start, pitch, strength in strokes:
        first = int(start * RATE)
        for at in range(first, min(len(samples), first + RATE)):
            time = (at - first) / RATE
            bar = sin(2 * pi * pitch * time) * exp(-7 * time) + 0.3 * sin(2 * pi * 3.9 * pitch * time) * exp(-30 * time)
            samples[at] += strength * min(1, time * 500) * bar
    # The last moment fades, so that the end does not click.
    for back in range(200):
        samples[-1 - back] *= back / 200
    with wave.open(str(Path(sys.argv[1]) / name), "wb") as file:
        file.setparams((1, 2, RATE, 0, "NONE", ""))
        file.writeframes(b"".join(int(max(-1, min(1, it)) * 32_000).to_bytes(2, "little", signed=True) for it in samples))


# Seven steps of the same size in an octave, as a ranat is tuned.
def bar(step):
    return 392 * 2 ** (step / 7)


sound("start.wav", 1.6, [(at * 0.13, bar(step), 0.5) for at, step in enumerate([0, 2, 4, 7])])
sound("end.wav", 2.4, [(at * 0.11, bar(step), 0.5) for at, step in enumerate([7, 6, 4, 2, 4, 6, 7, 9])])
ticks = [(second, bar(second % 2), 0.4) for second in range(10)]
sound("countdown.wav", 10, ticks + [(second + 0.5, bar(7), 0.3) for second in range(7, 10)])

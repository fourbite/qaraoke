"""Draws krathong.png, a float of banana leaves with a flower, a candle and incense, for the stage to start from.

    python3 krathong.py ../start-here/krathong.png

It needs nothing but Python, and gives the same picture each time.
"""

import struct
import sys
import zlib

WIDE, HIGH = 240, 200
# Each pixel is the mean of so many points in both directions.
POINTS = 4

LEAF, LIGHT_LEAF, PETAL, HEART = (47, 107, 58), (86, 150, 74), (233, 128, 158), (255, 210, 122)
WAX, FLAME, STICK = (245, 243, 255), (255, 178, 36), (178, 86, 58)


def inside(corners, x, y):
    is_in = False
    for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
        if (ay > y) != (by > y) and x < (bx - ax) * (y - ay) / (by - ay) + ax:
            is_in = not is_in
    return is_in


def petal(middle, top, half, bottom):
    return [(middle, top), (middle + half, (top + bottom) / 2), (middle, bottom), (middle - half, (top + bottom) / 2)]


# From the lowest to the highest.
SHAPES = [
    (STICK, [(86, 40), (89, 40), (92, 120), (88, 120)]),
    (STICK, [(151, 40), (154, 40), (152, 120), (148, 120)]),
    (WAX, [(114, 52), (126, 52), (126, 120), (114, 120)]),
    (FLAME, petal(120, 16, 9, 52)),
    *[(PETAL, petal(x, 72, 17, 142)) for x in (72, 104, 136, 168)],
    *[(HEART, petal(x, 96, 9, 142)) for x in (88, 120, 152)],
    (LEAF, [(16, 124), (224, 124), (186, 182), (54, 182)]),
    *[(LIGHT_LEAF, [(x, 112), (x + 15, 132), (x, 160), (x - 15, 132)]) for x in range(30, 220, 30)],
]


def pixel(column, row):
    total = [0, 0, 0, 0]
    for down in range(POINTS):
        for across in range(POINTS):
            x, y = column + (across + 0.5) / POINTS, row + (down + 0.5) / POINTS
            color = next((color for color, corners in reversed(SHAPES) if inside(corners, x, y)), None)
            if color:
                total = [one + more for one, more in zip(total, (*color, 1))]
    count = total[3]
    return bytes([*(round(one / max(count, 1)) for one in total[:3]), round(255 * count / POINTS**2)])


def part(kind, content):
    return struct.pack(">I", len(content)) + kind + content + struct.pack(">I", zlib.crc32(kind + content))


rows = b"".join(b"\0" + b"".join(pixel(column, row) for column in range(WIDE)) for row in range(HIGH))
with open(sys.argv[1], "wb") as file:
    file.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", WIDE, HIGH, 8, 6, 0, 0, 0)))
    file.write(part(b"IDAT", zlib.compress(rows, 9)) + part(b"IEND", b""))

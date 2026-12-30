"""Draws the picture of the look: flat shapes with sharp edges. `python3 fair.py | rsvg-convert -o ../temple-fair/fair.png`"""

from math import cos, pi, sin

SKY, FAR, NEAR, GROUND = "#1C1030", "#2C1A47", "#3A2259", "#120A1E"
LAMPS = ["#FFB52E", "#FF7D6E", "#5FD3C4", "#C58BFF"]
shapes = [f'<rect width="1920" height="1080" fill="{SKY}"/>']


def circle(x, y, r, color, line=0):
    look = f'fill="none" stroke="{color}" stroke-width="{line}"' if line else f'fill="{color}"'
    shapes.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" {look}/>')


def polygon(points, color):
    places = " ".join(f"{x:.1f},{y:.1f}" for x, y in points)
    shapes.append(f'<polygon points="{places}" fill="{color}"/>')


def line(x1, y1, x2, y2, color, width):
    shapes.append(f'<path d="M{x1:.1f} {y1:.1f}L{x2:.1f} {y2:.1f}" stroke="{color}" stroke-width="{width}"/>')


def chedi(x, foot, size):
    """A bell on steps, with a long point: every temple has one."""
    for step in range(3):
        wide, top = size * (0.95 - 0.17 * step), foot - size * 0.17 * (step + 1)
        polygon([(x - wide, top), (x + wide, top), (x + wide, foot), (x - wide, foot)], FAR)
    top = foot - size * 0.51
    sides = [(0.5, 0), (0.42, 0.12), (0.38, 0.35), (0.3, 0.55), (0.16, 0.68), (0.12, 0.72)]
    left = [(x - size * wide, top - size * up) for wide, up in sides]
    right = [(x + size * wide, top - size * up) for wide, up in reversed(sides)]
    polygon(left + right, FAR)
    polygon([(x - size * 0.17, top - size * 0.72), (x + size * 0.17, top - size * 0.72), (x, top - size * 1.7)], FAR)


def wheel(x, y, r):
    polygon([(x - r * 0.55, 980), (x - 12, y), (x + 12, y), (x + r * 0.55, 980)], FAR)
    circle(x, y, r, NEAR, 14)
    circle(x, y, r * 0.72, NEAR, 8)
    for spoke in range(12):
        turn = spoke * pi / 6
        end = (x + r * cos(turn), y + r * sin(turn))
        line(x, y, *end, NEAR, 6)
        roof = [(end[0] + 28 * cos(pi + at * pi / 16), end[1] + 26 + 28 * sin(pi + at * pi / 16)) for at in range(17)]
        polygon(roof, LAMPS[spoke % 4])
        polygon([(end[0] - 24, end[1] + 26), (end[0] + 24, end[1] + 26), (end[0] + 17, end[1] + 52), (end[0] - 17, end[1] + 52)], NEAR)
    circle(x, y, 30, LAMPS[0])


def stall(x, wide, color):
    top, foot = 830, 980
    polygon([(x, top), (x + wide, top), (x + wide, foot), (x, foot)], NEAR)
    stripes = 7
    for stripe in range(stripes):
        under = [x - 24 + (wide + 48) * (stripe + side) / stripes for side in (0, 1)]
        above = [x + wide * (stripe + side) / stripes for side in (0, 1)]
        places = [(under[0], top + 46), (above[0], top - 24), (above[1], top - 24), (under[1], top + 46)]
        polygon(places, color if stripe % 2 else "#EADCF2")
    polygon([(x, 925), (x + wide, 925), (x + wide, foot), (x, foot)], FAR)


def lamps(x1, x2, y, hangs):
    before = None
    for step in range(15):
        part = step / 14
        at = (x1 + (x2 - x1) * part, y + hangs * 4 * part * (1 - part))
        if before:
            line(*before, *at, NEAR, 4)
        before = at
        if 0 < step < 14:
            circle(at[0], at[1] + 14, 11, LAMPS[step % 4])


chedi(890, 980, 200)
wheel(1500, 560, 330)
for x, wide, color in [(70, 260, "#FF7D6E"), (400, 230, "#5FD3C4"), (1130, 210, "#FFB52E"), (1690, 210, "#C58BFF")]:
    stall(x, wide, color)
lamps(-40, 700, 90, 120)
lamps(700, 1300, 90, 90)
lamps(1300, 1960, 90, 60)
shapes.append(f'<rect y="975" width="1920" height="105" fill="{GROUND}"/>')
body = "\n".join(shapes)
print(f'<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080">\n{body}\n</svg>')

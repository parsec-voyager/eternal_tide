#!/usr/bin/env python3
"""earth_rim.py <both eyes' picture>...: how thick the air's blue rim is on each side of the globe, in each eye

Of a headset picture of the Earth from orbit (tools/quest_earth.sh: <out>/earth_orbit.full.png, the two eyes side by
side). The rim is the sky's (earth_sky.gdshader: the planet's air round its disc) and the globe is the tiles': drawn
from the same place they are concentric, and the rim is as thick on the left as on the right, the same in both eyes.
A sky worked out from one point for both eyes (main.gd --sky-one-eye: what a sky shader did) shows as a rim that
differs between the eyes (4 December 2026, 8,900 km up: 5 and 5 px in the left eye, 2 and 7 in the right; each eye
its own: 4 and 7 in both, the ellipsoid's own lopsidedness). A headset's own screenshot is one view and can't show it.
--verdict: RIM PASS while a globe stands in space in each eye of every picture with a rim of RIM_LEAST to RIM_MOST px on
both its sides, RIM FAIL otherwise (no air drawn; the sky's planet beside the globe: 0 and 56 px, 19 December 2026, the sky's rays by the pixel's place on screen under the
headset's dynamic resolution; 3 and 3 with them by the quad's corners, on tools/regress.sh's xr_sky).
Needs ffmpeg."""
import statistics
import subprocess
import sys


def rows_of(image, width, rows):
    """Those rows of the picture, each a list of (r, g, b): the band they're in decoded once"""
    top, height = rows[0], rows[-1] - rows[0] + 1
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", image, "-vf", f"crop={width}:{height}:0:{top}", "-f",
                          "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
    out = []
    for y in rows:
        line = raw[3 * width * (y - top):3 * width * (y - top + 1)]
        out.append(list(zip(line[0::3], line[1::3], line[2::3])))
    return out


def rim(pixel):
    """The air's rim: light blue, brighter than the tiles' sea beside it"""
    r, g, b = pixel
    return b > 205 and 110 < g < 205 and r < 150 and b - r > 95


def measure(lines):
    """Each eye's rim (the rows' median, px) on the globe's left and right, and in how many of the rows a globe stands
    with space on both sides of it (a white picture has none); None with none"""
    out = {}
    width = len(lines[0])
    for eye, (x0, x1) in {"left eye": (0, width // 2), "right eye": (width // 2, width)}.items():
        lefts, rights = [], []
        for line in lines:
            pixels = line[x0:x1]
            # The globe's chord with its rim: the widest run that isn't space
            best, start = (0, 0, 0), None
            for i, pixel in enumerate(pixels + [(0, 0, 0)]):
                if sum(pixel) >= 70:
                    start = i if start is None else start
                elif start is not None:
                    best = max(best, (i - start, start, i))
                    start = None
            length, a, b = best
            if length < 600 or a == 0 or b == len(pixels):
                continue
            left = right = 0
            for i in range(a, a + 60):
                if rim(pixels[i]):
                    left += 1
                elif left and i - a > 3:
                    break
            for i in range(b - 1, b - 61, -1):
                if rim(pixels[i]):
                    right += 1
                elif right and b - i > 3:
                    break
            lefts.append(left)
            rights.append(right)
        out[eye] = (statistics.median(lefts), statistics.median(rights), len(lefts)) if lefts else None
    return out


# The rows of a headset's capture (4128 x 2208) that are looked at
WIDTH = 4128
ROWS = range(760, 1360, 24)
# A side's rim at its thickest where the sky's planet is under the globe (8 px on Google's tiles, 3 to 4 on the made-up
# globe's; the scan ends at 60), and at its thinnest (0: the air isn't drawn, or the globe hides it)
RIM_MOST = 15
RIM_LEAST = 2
# The least rows the globe is to be found in, of the 25 (all 25 in every capture kept, 19 to 21 December 2026)
ROWS_LEAST = 20


def judge(found):
    """What's wrong in each eye of measure()'s, a line each; none: the sky passes"""
    wrong = []
    for eye, sides in found.items():
        if sides is None or sides[2] < ROWS_LEAST:
            wrong.append(f"the {eye}'s globe not found" + ("" if sides is None else f" in {len(ROWS) - sides[2]} rows"))
        elif max(sides[:2]) > RIM_MOST or min(sides[:2]) < RIM_LEAST:
            wrong.append(f"the {eye}'s rim {sides[0]} and {sides[1]} px")
    return wrong


def main():
    images = [word for word in sys.argv[1:] if word != "--verdict"]
    wrong = [] if images else ["no picture"]
    for image in images:
        found = measure(rows_of(image, WIDTH, ROWS))
        for eye, sides in found.items():
            print(f"{image}: {eye}: " + ("no globe found" if sides is None else f"rim {sides[0]} px on the left, {sides[1]} on the right ({sides[2]} rows)"))
        wrong += judge(found)
    if "--verdict" in sys.argv:
        print(f"RIM FAIL: {', '.join(wrong)} ({RIM_LEAST} to {RIM_MOST})" if wrong else "RIM PASS")


if __name__ == "__main__":
    main()

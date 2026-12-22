#!/usr/bin/env python3
"""stereo_pairs.py <both eyes' picture>...: whether a surface's levels stand at one depth to two eyes

Of tests/xr_stereo.gd's picture (tools/quest_test.sh: <out>/stereo_pairs.full.png, the headset's two eyes side by side):
in each eye, where each pair's small quad sits on its big one, and how far that differs between the eyes: 0 for levels
at one depth. A quad's middle is where its diagonals cross, from its four corners (its topmost, rightmost, lowest and
leftmost pixels): the Quest's eyes' pictures are turned against each other (its displays are canted), so the quads stand
as diamonds, and seen at an angle a box round one has its middle elsewhere.
--verdict: STEREO PASS while in every picture the shader's pair is at most ONE_DEPTH px apart between the eyes and the
pair scaled about the camera's one point, the way that was wrong, at least TWO_DEPTHS (a picture that can't tell the
two apart shows nothing), STEREO FAIL otherwise (a quad not found, or something lying over one: it may hide a corner,
and the px are then of another). In the headset, 3 December 2026: 3 px
and 20.
Needs ffmpeg."""
import subprocess
import sys

WIDTH = 4128
HEIGHT = 2208
ONE_DEPTH = 8.0
# The least of the space between a quad's corners that's to be its own color (a big one's: or its small one's). In the
# headset 1.00 to 1.04 with nothing over one (the lens bends the sides out), 0.94 to 0.97 with a stripe of the horizon's.
# (A line over a corner's very tip alone hides too little to be told: the test keeps the HUD off, this is for the rest)
WHOLE = 0.985
TWO_DEPTHS = 12.0
MAGENTA, GREEN, RED, YELLOW = "magenta", "green", "red", "yellow"
# Each pair: what it is, its small quad's color and its big one's
SHADER, SCALED = "the shader's push (now)", "scaled about the camera's point (before)"
PAIRS = [(SHADER, MAGENTA, GREEN), (SCALED, RED, YELLOW)]


def rows_of(image):
    """The picture's rows, each its bytes (r, g, b a pixel)"""
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", image, "-vf", f"scale={WIDTH}:{HEIGHT}:flags=neighbor",
                          "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
    return [raw[at:at + 3 * WIDTH] for at in range(0, len(raw), 3 * WIDTH)]


def color(r, g, b):
    """Which quad's color a pixel is, whatever its brightness; None: none of them"""
    top = max(r, g, b)
    if top < 64:
        return None
    high, low = 0.8 * top, 0.45 * top
    if r > high and b > high and g < low:
        return MAGENTA
    if g > high and r < low and b < low:
        return GREEN
    if r > high and g < low and b < low:
        return RED
    if r > high and g > high and b < low:
        return YELLOW
    return None


def corners(rows):
    """{(color, eye): [topmost, rightmost, lowest, leftmost pixel]}, eye 0 the left, and how many pixels each has"""
    out, known, count = {}, {}, {}
    for y, row in enumerate(rows):
        half = len(row) // 6
        for x, pixel in enumerate(zip(row[0::3], row[1::3], row[2::3])):
            if pixel not in known:
                known[pixel] = color(*pixel)
            which = known[pixel]
            if which is None:
                continue
            count[which, int(x >= half)] = count.get((which, int(x >= half)), 0) + 1
            four = out.setdefault((which, int(x >= half)), [(x, y)] * 4)
            if x > four[1][0]:
                four[1] = (x, y)
            if y > four[2][1]:
                four[2] = (x, y)
            if x < four[3][0]:
                four[3] = (x, y)
    return out, count


def inside(four):
    """How many pixels lie between a quad's corners"""
    return abs(sum(ax * by - bx * ay for (ax, ay), (bx, by) in zip(four, four[1:] + four[:1]))) / 2


def middle(four):
    """Where a quad's diagonals cross; None without the quad, or where they don't"""
    if four is None:
        return None
    (ax, ay), (cx, cy), (bx, by), (dx, dy) = four
    ux, uy, vx, vy = bx - ax, by - ay, cx - dx, cy - dy
    across = ux * vy - uy * vx
    if not across:
        return None
    t = ((dx - ax) * vy - (dy - ay) * vx) / across
    return ax + t * ux, ay + t * uy


def measure(rows):
    """Each pair's px apart between the eyes ({name: px}), None where a quad of it isn't found whole in an eye"""
    (found, count), out = corners(rows), {}
    for name, small, big in PAIRS:
        off = []
        for eye in (0, 1):
            here, there = found.get((small, eye)), found.get((big, eye))
            if here and there:
                own = count[small, eye]
                if own < WHOLE * inside(here) or own + count[big, eye] < WHOLE * inside(there):
                    here = None
            a, b = middle(here), middle(there)
            off.append(None if a is None or b is None else (a[0] - b[0], a[1] - b[1]))
        out[name] = None if None in off else ((off[0][0] - off[1][0]) ** 2 + (off[0][1] - off[1][1]) ** 2) ** 0.5
    return out


def judge(apart):
    """What's wrong in measure()'s, a line each; none: the picture passes"""
    wrong = [f"{name}: a quad not found whole in an eye" for name, px in apart.items() if px is None]
    if apart[SHADER] is not None and apart[SHADER] > ONE_DEPTH:
        wrong.append(f"{SHADER}: {apart[SHADER]:.1f} px apart, over {ONE_DEPTH:.0f}")
    if apart[SCALED] is not None and apart[SCALED] < TWO_DEPTHS:
        wrong.append(f"{SCALED}: {apart[SCALED]:.1f} px apart, under {TWO_DEPTHS:.0f}: the picture can't tell")
    return wrong


def main():
    images = [word for word in sys.argv[1:] if word != "--verdict"]
    wrong = [] if images else ["no picture"]
    for image in images:
        apart = measure(rows_of(image))
        for name, px in apart.items():
            print(f"{image}: {name}: " + ("a quad not found whole in an eye" if px is None else f"{px:.1f} px apart between the eyes"))
        wrong += judge(apart)
    if "--verdict" in sys.argv:
        print(f"STEREO FAIL: {'; '.join(wrong)}" if wrong else "STEREO PASS")


if __name__ == "__main__":
    main()

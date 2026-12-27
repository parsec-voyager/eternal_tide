"""Auto resolution (auto_resolution.py) over made-up frames: how far apart they come, given the resolution they're drawn
at. Run in Blender:

    Blender -b --python-exit-code 1 --python tools/checks/frame_pace.py

A floor that's too much for the graphics card is drawn at a lower resolution, also at 8 frames a second (until 27
December 2026 not under ten). Frames that come 30 or 24 a second for another reason, the screen's or the scene's, leave it
whole but for two seconds now and then, which find that out (until then it went to its least and stayed there). After a
short spell of them the floor is as quick as before. At rest, a view drawn a few times a second changes nothing.
"""
import math
import sys

import bpy

auto_resolution = next(found for key, found in sys.modules.items() if key.endswith("eternal_return.auto_resolution"))
bpy.ops.wm.read_homefile(use_factory_startup=True)


def flown(seconds, interval, flying=True):
    """The resolution at the end of so many seconds of frames, for how many of them it was below a whole one, and how
    long the last frames took (s). interval: how long one takes at a resolution and a time"""
    bpy.context.window_manager.er_fly_modal_running = flying
    auto, now, below, last = auto_resolution.AutoResolution(), 0.0, 0.0, []
    while now < seconds:
        share = auto.current(1.0, True)
        # (they jitter)
        took = interval(share, now) * (1.05 if len(last) % 2 else 0.95)
        now, below = now + took, below + (took if share < 1.0 else 0.0)
        last.append(took)
        auto.drawn(True, 1.0, True, now)
    bpy.context.window_manager.er_fly_modal_running = False
    return auto.current(1.0, True), below, sum(last[-60:]) / 60


def on_screen(rate, pixels, rest=0.003):
    """Frames shown at a screen's refreshes: a whole floor's take pixels seconds, all else's rest"""
    return lambda share, _now: max(1, math.ceil((pixels * share * share + rest) * rate)) / rate


for rate in (24, 30, 60, 144):
    share, below, _took = flown(60, on_screen(rate, 0.002))
    assert share == 1.0 and below < (9.0 if rate < 40 else 0.1), \
        f"{rate} Hz, nothing to do: {share}, {below:.1f} s below a whole one"
for case, interval in (("a scene of 30 ms", lambda share, _now: 0.030),
                       ("30 Hz and a hitch at first", lambda share, now: 0.08 if now < 0.24 else 1 / 30),
                       ("5 s of a slow scene", lambda share, now: 1 / 30 if 5.0 < now < 10.0 else 1 / 60)):
    share, below, _took = flown(60, interval)
    assert share == 1.0 and below < 8.0, f"{case}: {share}, {below:.1f} s below a whole one"

for rate, pixels, rest, least, most in ((60, 0.040, 0.003, 0.45, 0.6), (30, 0.080, 0.003, 0.5, 0.65),
                                        (60, 0.120, 0.003, 0.25, 0.4), (30, 0.080, 0.028, 0.2, 0.3)):
    share, _below, took = flown(60, on_screen(rate, pixels, rest))
    assert least <= share <= most and took < 1.2 / rate, \
        f"{rate} Hz, a floor of {pixels * 1000:.0f} ms and {rest * 1000:.0f} else: {share}, {took * 1000:.1f} ms a frame"
for pixels in (0.018, 0.025, 0.043, 0.070):
    for spell in (1.5, 4.0):
        floor = on_screen(60, pixels)
        share, _below, took = flown(60, lambda share, now: floor(share, now) + 0.05 * (10.0 < now < 10.0 + spell))
        assert took < 0.02, \
            f"{spell} s of a slow scene, a floor of {pixels * 1000:.0f} ms: {share}, {took * 1000:.1f} ms a frame"
share, _below, took = flown(60, lambda share, now: on_screen(60, 0.52 * min(1.0, now / 3.0))(share, now))
assert took < 0.05, f"a floor that grows heavy: {share}, {took * 1000:.1f} ms a frame"

share, _below, _took = flown(20, lambda share, _now: 0.2, flying=False)
assert share == 1.0, f"a view drawn 5 times a second at rest: {share}"
print("FRAME PACE PASS")

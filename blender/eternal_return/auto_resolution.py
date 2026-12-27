"""Auto resolution, shared by the shader floors that work a view out at a share of its pixels (the Mandelbrot floor,
mandelbrot.py, and the sphere, sphere.py): the share drops a step while frames miss the display's refresh and comes back
up once they've kept up for a while. The game has its own (crates/godot/src/low_pass.rs).

The frame time is measured between draws of the view looking through the drone camera (or of any view, while none
does), so a second viewport's draws don't count as frames. Only frames drawn one after another, as in flight, change the
resolution: not a redraw after a pause.

Blender doesn't tell how often the screen refreshes, nor what else a frame's time goes to. So how far apart frames are
due is found by trying: when they're still late at the least resolution, that's how they come for another reason than the
floor's pixels (a screen of 30 Hz, a heavy scene). They're due so far apart from then on, and the resolution goes back up
as far as they keep to it. What was found holds for a while, and is tried again then: longer each time it comes out so.
(Until 27 December 2026 the resolution stayed at its least there, at 30 frames a second or fewer on any computer.)"""

import collections
import time

import bpy

# Seconds between frames at the most a second they're asked for: the picture isn't made coarser for more than 60
REFRESH = 1.0 / 60.0
# A frame later than it's due by more than MISSED_FRAME missed the display's refresh (at 60 Hz it took two, 33 ms; flight
# jitters a few ms around 16.7 without missing any). MISSED_TO_LOWER of the last RECENT_FRAMES lower the resolution a
# step (a lone hitch doesn't; missed frames come between ones that make it, so not in a row), and FAST_FRAMES_TO_RAISE in
# a row without a miss raise it a step. A step up that turns out too slow doubles the wait before trying it again (up to
# MAX_RAISE_WAIT), so a resolution on the edge doesn't pulse.
MISSED_FRAME = 0.5 * REFRESH
RECENT_FRAMES = 12
MISSED_TO_LOWER = 2
FAST_FRAMES_TO_RAISE = 60
MAX_RAISE_WAIT = 480
RESOLUTION_STEP = 0.05
MIN_RESOLUTION = 0.2
# Frames due further apart are more uneven: later than that by more than UNEVEN of it is late. What was found by trying
# holds for HOLDS seconds of frames at first, twice as long each time up to MAX_HOLDS. Then it's down to the least
# resolution again and back up by QUICK steps at a time, up after QUICK_FRAMES that weren't late, to be over soon
UNEVEN = 0.25
HOLDS, MAX_HOLDS = 5.0, 160.0
QUICK, QUICK_FRAMES = 2, 2
# Draws further apart than IN_FLIGHT seconds aren't frames in a row (a tenth of a second till 27 December 2026: a
# computer at under ten frames a second, the one that needs it most, never had its resolution lowered), nor ones further
# apart than AT_REST with no flight and nothing playing, when a view is drawn as something in it changes; ones further
# apart than PAUSE restart the average
IN_FLIGHT = 0.5
AT_REST = 0.1
PAUSE = 0.5


class AutoResolution:
    """One floor's resolution and frame time. top: the object's "resolution" setting (the most it may draw at), on: its
    "auto_resolution" setting"""

    def __init__(self):
        self.resolution = None     # a multiple of RESOLUTION_STEP, up to top
        self.fast_frames = 0
        self.recent = collections.deque(maxlen=RECENT_FRAMES)  # the last frames' intervals (s) at this resolution
        # How far apart frames are due (s), for how much longer that holds and for how long it will the next time (s),
        # and whether that's being tried: down to the least resolution again, or back up from it
        self.due, self.held, self.holds, self.trying = REFRESH, 0.0, HOLDS, False
        self.raise_wait = FAST_FRAMES_TO_RAISE
        self.raised = False        # the last step was up, so slowing down now means it was one too far
        self.last_draw = None
        self.frame_time = None     # seconds, a running average

    def current(self, top, on):
        """The resolution to draw at now"""
        top = clamped(top)
        if not on:
            return top
        if self.resolution is None or self.resolution > top:
            self.resolution = top
        return self.resolution

    def drawn(self, timed, top, on, now=None):
        """After (or as) a view draws. timed: whether this view's draws are the frames (it looks through the drone
        camera, or no view does yet)"""
        if not (timed or not self.frame_time):
            return
        now = time.perf_counter() if now is None else now
        if self.last_draw is not None:
            interval = now - self.last_draw
            self.frame_time = interval if self.frame_time is None or interval > PAUSE else (
                0.9 * self.frame_time + 0.1 * interval)
            if on and (interval < AT_REST or interval < IN_FLIGHT and moving()):
                self.adjust(interval, top)
        self.last_draw = now

    def adjust(self, interval, top):
        """After each frame of interval seconds"""
        top = clamped(top)
        current = self.current(top, True)
        self.recent.append(interval)
        self.held -= interval
        if self.held <= 0.0 and self.due > REFRESH:
            self.due, self.trying = REFRESH, True
        found = self.due > REFRESH
        latest = self.due + max(MISSED_FRAME, UNEVEN * self.due)
        self.fast_frames = 0 if interval > latest else self.fast_frames + 1
        if sum(frame > latest for frame in self.recent) >= MISSED_TO_LOWER:
            if current > MIN_RESOLUTION:
                steps = QUICK if self.trying and not found else 1
                lower = round((current - steps * RESOLUTION_STEP) / RESOLUTION_STEP) * RESOLUTION_STEP
                self.step_to(max(MIN_RESOLUTION, lower))
                self.raise_wait = min(MAX_RAISE_WAIT, self.raise_wait * 2) if self.raised else FAST_FRAMES_TO_RAISE
                self.raised, self.trying = False, self.trying and not found
            elif len(self.recent) == RECENT_FRAMES:
                # (as far apart as they come, but for the one that may be missed)
                self.due, self.held = sorted(self.recent)[-MISSED_TO_LOWER], self.holds
                self.holds, self.trying = min(MAX_HOLDS, 2.0 * self.holds), True
                self.step_to(current)
        elif self.fast_frames >= (QUICK_FRAMES if self.trying and found else self.raise_wait):
            if not found:
                self.holds = HOLDS
            self.trying = self.trying and found and current < top
            if current < top:
                self.step_to(min(top, current + RESOLUTION_STEP * (QUICK if self.trying else 1)))
                self.raised = True

    def step_to(self, resolution):
        self.resolution = resolution
        self.recent.clear()
        self.fast_frames = 0


def moving():
    """Whether the views are drawn all the time: in flight, or while the timeline plays"""
    manager = bpy.context.window_manager
    return getattr(manager, "er_fly_modal_running", False) or any(
        window.screen.is_animation_playing for window in manager.windows)


def clamped(top):
    return min(1.0, max(MIN_RESOLUTION, float(top)))

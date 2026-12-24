"""The headset's GPU by segment of a tests/xr_gpu.gd run (tools/quest_test.sh <out> ... --test=res://tests/xr_gpu.gd):
    python3 tools/gpu_segments.py <out>
Each "XR GPU <segment>" line of <out>/all.txt with the VrApi lines of the seconds after it (the first two left out:
the change settling): the frames a second, the app's GPU time (VrApi's App=, ms a frame) and the GPU's use, each the
segment's median, with the GPU's clock then and the size drawn (SF=, a share of full resolution each way: the system's
choice, less under load, so the same time at a smaller size is more work)."""
import re
import statistics
import sys

# The Quest 3's GPU's top clock (MHz), what the times are told at
TOP = 680
DAY = 86400.0
stamp = re.compile(r"^\d\d-\d\d (\d\d):(\d\d):(\d\d)\.(\d+)")
# A segment's line, the test's own (not "OpenXR GPU memory ..." and the like)
segment = re.compile(r"(?<!\S)XR GPU (.*)")


def read(lines):
    """The log's segments (when, name) and the seconds' VrApi numbers (when, frames a second, GPU ms, use, level, MHz, the
    size drawn), each time in seconds from the first line's midnight, on through the next (the log's own date names no year)"""
    segments, seconds = [], []
    days, last = 0.0, None
    for line in lines:
        m = stamp.match(line)
        if m is None:
            continue
        t = days + int(m.group(1)) * 3600 + int(m.group(2)) * 60 + int(m.group(3)) + float("0." + m.group(4))
        # (lines of several threads can be a little out of order; half a day back is the next day)
        if last is not None and t < last - DAY / 2:
            days += DAY
            t += DAY
        last = t
        name = segment.search(line)
        if name:
            segments.append((t, name.group(1).strip()))
        elif "VrApi" in line and "FPS=" in line:
            fps = re.search(r"FPS=(\d+)/", line)
            app = re.search(r"App=([0-9.]+)ms", line)
            use = re.search(r"GPU%=([0-9.]+)", line)
            clock = re.search(r"CPU\d+/GPU=\d+/(\d+),\d+/(\d+)MHz", line)
            size = re.search(r"\bSF=([0-9.]+)", line)
            if fps and app and use and clock:
                seconds.append((t, int(fps.group(1)), float(app.group(1)), float(use.group(1)), int(clock.group(1)), int(clock.group(2)),
                                float(size.group(1)) if size else float("nan")))
    return segments, seconds


def report(segments, seconds):
    """A line for each segment, with what the run said between them (where it stood, how many shaders it changed: 0 and
    the segment after shows nothing); one with no second of its own says so"""
    out = []
    for k, (start, name) in enumerate(segments):
        end = segments[k + 1][0] if k + 1 < len(segments) else start + 12.0
        rows = [s for s in seconds if start + 2.0 <= s[0] < end]
        if name.startswith(("at:", "shaders changed")):
            out.append("  " + name[:200])
            continue
        if name == "DONE":
            continue
        if not rows:
            out.append(f"  {name:28s} NO SAMPLES (no VrApi line between 2 s after its start and the next)")
            continue
        # (the headset's governor slows the GPU's clock to keep it busy: the same picture takes longer at a lower clock,
        # so the work is the time times the clock, said as the time it would take at TOP MHz)
        work = statistics.median(r[2] * r[5] / TOP for r in rows)
        out.append(f"  {name:28s} fps {statistics.median(r[1] for r in rows):4.0f}   GPU {statistics.median(r[2] for r in rows):5.1f} ms a frame at "
                   f"{statistics.median(r[5] for r in rows):4.0f} MHz (level {statistics.median(r[4] for r in rows):.0f}), use "
                   f"{100 * statistics.median(r[3] for r in rows):3.0f}%: {work:5.1f} ms at {TOP} MHz, drawn at {statistics.median(r[6] for r in rows):.2f}   ({len(rows)} s)")
    return out


if __name__ == "__main__":
    with open(sys.argv[1] + "/all.txt", errors="replace") as log:
        print("\n".join(report(*read(log))))

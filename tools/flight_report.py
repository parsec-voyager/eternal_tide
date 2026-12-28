"""A flight's log read (main.gd's flight log: user://flights/<when>_<map>.jsonl, tools/flights.sh pulls a headset's):
what was flown and how it went, second by second.

    python3 tools/flight_report.py <flight.jsonl> [--all] [--around <wall clock HH:MM:SS>]

The header (the map, the settings flown with, the device), then the flight's numbers: how long, the frames a second
(their mean, their least, how many seconds fell short of SHORT of the display's rate), the longest frame; and from
the map's stats line each second, where it has them: how deep (n), the floor's finest level against the finest it
wants (a second it is 2 or more short is the floor behind), the frames' pieces against what they'd be without the
budget and their reach, the builds waiting and under way, the tick's cost; a frame's stretches on its thread at their
longest (its scripts, the time to its drawing, the renderer's turn, the wait for the next frame: the headset's own
pacing is in the last). Then the seconds that fell short, in runs,
each with its stats; --all prints every second; --around a wall clock time (a screenshot's name) the ten either side.
"""
import datetime
import json
import re
import sys

SHORT = 0.9     # of the display's refresh rate: under it a second fell short
BEHIND = 2      # levels the floor's finest may be short of the finest it wants
CONTROLLERS = {"quest": "the Quest controllers", "gamepad": "a gamepad", "joypad": "a radio",
               "keyboard": "a gamepad beside the keyboard"}


def number(pattern, text, cast=float):
    found = re.search(pattern, text)
    return cast(found.group(1)) if found else None


def read(path):
    header, seconds, states, sticks = {}, [], 0, {}
    with open(path) as lines:
        for line in lines:
            if line.startswith('{"t":'):
                states += 1
                continue
            # (the other lines are whole JSON objects, their keys in any order)
            try:
                entry = json.loads(line)
            except ValueError:
                # (the last line of a flight whose app was stopped as it wrote)
                continue
            if "h" in entry:
                header = entry["h"]
            elif "s" in entry:
                seconds.append(entry)
            elif "k" in entry:
                # (five numbers for each: when, and the four axes)
                sticks[entry["with"]] = sticks.get(entry["with"], 0) + len(entry["sticks"]) // 5
    return header, seconds, states, sticks


def row(second):
    stats = second.get("stats", "")
    finest = number(r"finest Some\((\d+)\)", stats, int)
    wants = number(r"wants fine \d+\.\.(\d+)", stats, int)
    return {
        "t": second["s"], "wall": second.get("wall"), "fps": second["fps"], "worst": second["worst_ms"],
        "n": number(r"\bn (-?\d+) \(", stats, int), "height": number(r"height ([0-9.e+-]+)", stats),
        "finest": finest, "wants": wants,
        "floor_behind": finest is None and wants is not None or (finest is not None and wants is not None and finest <= wants - BEHIND),
        "pieces": number(r"frames \d+ levels (\d+) pieces", stats, int),
        "unbudgeted": number(r"(\d+) without the budget", stats, int),
        "reach": number(r"reach x([0-9.]+)", stats),
        "unbuilt": number(r"(\d+) unbuilt", stats, int) or 0,
        "behind": number(r"unbuilt (\d+) behind", stats, int) or 0,
        "behind_time": number(r"behind for ([0-9.]+) s", stats) or 0.0,
        "behind_sum": number(r"behind for [0-9.]+ s \(([0-9.]+) level s\)", stats) or 0.0,
        "waiting": number(r"builds waiting (\d+)", stats, int), "under_way": number(r"under way (\d+)", stats, int),
        "tick": number(r"tick ([0-9.]+) ms", stats), "frames_tick_most": number(r"frames tick [0-9.]+ ms \(most ([0-9.]+)\)", stats),
        "build_most": number(r"build most ([0-9.]+) ms", stats), "giant": number(r"giant levels (\d+)", stats, int),
        "windows": number(r"giant levels \d+ \((\d+) windows", stats, int), "stats": stats,
        "cost": second.get("worst") or {}, "most": second.get("most") or {},
        # (the second's frames' mean GPU time, ms: logged since 16 December 2026; in the headset the compositor's turns in
        # a long frame are in it)
        "gpu_mean": (second.get("means") or {}).get("gpu_ms"),
    }


def clock(wall, fine=False):
    """A logged unix time as the clock's (to the millisecond with fine, as the headset's log has its lines)"""
    if not wall:
        return "?"
    return datetime.datetime.fromtimestamp(wall).strftime("%H:%M:%S.%f" if fine else "%H:%M:%S")[:12 if fine else 8]


def where(r):
    """Where the second's longest frame's time went, if it was a long one and the log says"""
    cost = r["cost"]
    if not cost or r["worst"] < 30.0:
        return ""
    tick = ", ".join(f"{k} {v}" for k, v in sorted(cost.get("tick", {}).items(), key=lambda kv: -kv[1]) if k != "total")
    # (process_ms: the logs before 18 December 2026, Godot's process time: the last second's longest, the renderer's
    # work and the headset's wait in it, and the tick of the frame after)
    work = (f"its scripts {cost['scripts_ms']:.0f} ms" if "scripts_ms" in cost
            else f"Godot's process step {cost.get('process_ms', 0):.0f} ms (the second before's longest)")
    # (the frame's stretches on its thread, logged since 19 December 2026, main.gd's frame_begin(): after its scripts
    # the time to the drawing's start, the renderer's whole turn, and the wait for the next frame's scripts, the
    # headset's own for its frame in it)
    rest = ""
    if "wait_ms" in cost:
        paced = cost.get("paced_ms")
        rest = (f", then {cost['between_ms']:.0f} ms to the renderer's turn of {cost['draw_ms']:.0f} ms (its setup "
                f"{cost.get('setup_ms', 0):.0f}) and a wait of {cost['wait_ms']:.0f} ms"
                f"{'' if paced is None else f' ({paced:.0f} before the physics step)'}; measured")
    # (the GPU's time as read back in the frames after, logged since 20 December 2026: the frame's own is among them,
    # the reading at the frame itself an earlier frame's)
    late = cost.get("gpu_next")
    late = f" (read in the {len(late)} frames after: {', '.join(f'{g:.0f}' for g in late)})" if late else ""
    return (f"  | its longest frame{' at ' + clock(cost['at'], True) if cost.get('at') else ''}: {work}"
            f"{' (the map' + chr(39) + 's tick ' + str(cost['tick'].get('total', '?')) + ': ' + tick + ')' if cost.get('tick') else ''}"
            f"{rest}, drawing {cost.get('render_ms', 0):.0f} ms, the GPU {cost.get('gpu_ms', 0):.0f} ms{late}"
            f"{' (' + format(cost['prims'] / 1e6, '.2f') + ' million triangles in ' + str(int(cost['draws'])) + ' draws)' if cost.get('prims') else ''}")


def text(r):
    show = lambda v, f="{}": "-" if v is None else f.format(v)
    return (f"{r['t']:7.1f} s {clock(r['wall'])}  fps {r['fps']:5.1f} worst {r['worst']:5.1f} ms{'' if not r['gpu_mean'] else f'  gpu {r["gpu_mean"]:4.1f} ms'}  n {show(r['n'])}  floor "
            f"{show(r['finest'])}/{show(r['wants'])}{' BEHIND' if r['floor_behind'] else ''}  frames {show(r['pieces'])} of "
            f"{show(r['unbudgeted'])} (reach x{show(r['reach'])}){' ' + str(r['unbuilt']) + ' UNBUILT ' + str(r['behind']) + ' BEHIND' if r['unbuilt'] else ''}  builds {show(r['waiting'])}+{show(r['under_way'])}  tick "
            f"{show(r['tick'])} ms (frames' most {show(r['frames_tick_most'])}, a build's {show(r['build_most'])})  giant "
            f"{show(r['giant'])} ({show(r['windows'])} windows){r.get('compiled', '')}{where(r)}")


def main():
    arguments = sys.argv[1:]
    everything = "--all" in arguments
    around = arguments[arguments.index("--around") + 1] if "--around" in arguments else None
    path = next(a for a in arguments if not a.startswith("--") and a != around)
    header, seconds, states, sticks = read(path)
    rows = [row(s) for s in seconds]
    # (the pipelines the renderer compiled in each second, logged since 19 December 2026 as counts so far: at a draw,
    # which holds its frame, and the special versions made behind the frames)
    for r, s, before in zip(rows, seconds, [{}] + seconds):
        now, was = s.get("pipelines"), before.get("pipelines") or [0, 0, 0, 0]
        r["compiled"] = "" if not now or (now[2] == was[2] and now[3] == was[3]) else (
            f"  pipelines compiled: {int(now[2] - was[2])} at a draw, {int(now[3] - was[3])} special")
    print(f"{path}")
    print(f"  {header.get('map')} flown {header.get('when')} on {header.get('device')} ({'the headset' if header.get('headset') else 'a screen'}"
          f", {header.get('refresh')} Hz), settings {header.get('app')}")
    if not rows:
        print(f"  no seconds logged ({states} states)")
        return
    refresh = header.get("refresh") or 0
    if header.get("headset") and not refresh > 0:
        refresh = 72.0
    floor = SHORT * refresh if refresh > 0 else 0.0
    # (the first seconds are the map's loading)
    flown = rows[3:] or rows
    rates = [r["fps"] for r in flown]
    short = [r for r in flown if r["fps"] < floor]
    behind = [r for r in flown if r["floor_behind"]]
    rates_seen = sorted({round(s.get("hz", 0)) for s in seconds if s.get("hz")})
    if len(rates_seen) > 1:
        # (the headset raises it to 90 when it runs hot, and holds the app to half of that: xr.gd's watch_refresh())
        hot = [s for s in seconds if round(s.get("hz", 0)) == 90]
        print(f"  THE DISPLAY'S RATE CHANGED in the flight: {rates_seen} Hz; {len(hot)} s at 90, "
              f"{sum(1 for s in hot if 40 <= s['fps'] <= 50)} of them at about 45 (the headset hot: its system held the app to half)")
    print(f"  {rows[-1]['t']:.0f} s, {states} states; frames a second: mean {sum(rates) / len(rates):.1f}, least {min(rates):.1f}, "
          f"{len(short)} of {len(flown)} s under {floor:.0f}; longest frame {max(r['worst'] for r in flown):.0f} ms; the floor behind "
          f"{len(behind)} s, the frames {rows[-1]['behind_time']:.1f} s (their finest level {rows[-1]['behind_sum'] / max(rows[-1]['t'], 1e-9):.2f} levels behind on average, {max(r['behind'] for r in flown)} at most by the seconds' samples); deepest n {max((r['n'] for r in flown if r['n'] is not None), default='-')}; most pieces "
          f"{max((r['pieces'] for r in flown if r['pieces'] is not None), default='-')}, least reach "
          f"x{min((r['reach'] for r in flown if r['reach'] is not None), default='-')}; most builds waiting "
          f"{max((r['waiting'] for r in flown if r['waiting'] is not None), default='-')}")
    # (logged since 28 December 2026)
    if sticks:
        print("  the sticks: " + ", ".join(f"{count} positions of {CONTROLLERS.get(name, name)}" for name, count in sticks.items()))
    # What the app held through the flight (logged since 14 December 2026): its first quarter's median against its
    # last's, GROWING where one rose by a fifth and by more than a little (a long flight's leak or pile-up: the slab's
    # stale instances were found by their pictures, not their count)
    held = [s for s in seconds[3:] if "mem_mb" in s]
    if len(held) >= 8:
        quarter = max(len(held) // 4, 1)
        median = lambda values: sorted(values)[len(values) // 2]
        parts = []
        for key, unit, least in (("mem_mb", " MB", 50.0), ("video_mb", " MB", 50.0), ("nodes", "", 500), ("objects", "", 2000)):
            first, last = median([h[key] for h in held[:quarter]]), median([h[key] for h in held[-quarter:]])
            growing = last > 1.2 * first and last - first > least
            parts.append(f"{key.split('_')[0]} {first:.0f} to {last:.0f}{unit}{' GROWING' if growing else ''}")
        # The whole process's (logged since 20 December 2026; mem_mb is Godot's own, blind to the engine's heap),
        # judged by each quarter's low (its tenth from the bottom): its builds swing it by half a gigabyte and more a
        # few seconds at a time, while what it keeps shows in what it falls back to; and its most
        whole = [h["process_mb"] for h in held if h.get("process_mb") is not None]
        if len(whole) >= 8:
            low = lambda values: sorted(values)[len(values) // 10]
            first, last = low(whole[:quarter]), low(whole[-quarter:])
            growing = last > 1.2 * first and last - first > 100.0
            parts.append(f"process {first:.0f} to {last:.0f} MB (lows; most {max(whole):.0f}){' GROWING' if growing else ''}")
        print(f"  held (first quarter's median to the last's): " + ", ".join(parts))
    # A frame's stretches on its thread (logged since 19 December 2026, main.gd's frame_begin()): each second's longest
    # of each, their median over the flight and their most; and the pipelines compiled at a draw (each holds its frame)
    told = [r["most"] for r in flown if r["most"]]
    if told:
        middle = lambda key: sorted(m[key] for m in told)[len(told) // 2]
        print("  a second's longest (the flight's median, its most): " + ", ".join(
            f"{name} {middle(key):.1f}, {max(m[key] for m in told):.0f} ms" for key, name in (
                ("scripts_ms", "scripts"), ("between_ms", "from them to the drawing"), ("draw_ms", "the renderer's turn"),
                ("wait_ms", "the wait for the next frame"))))
        drawn = [s["pipelines"][2] for s in seconds if s.get("pipelines")]
        if len(drawn) > 3 and drawn[-1] > drawn[2]:
            print(f"  pipelines compiled at a draw after the first seconds: {int(drawn[-1] - drawn[2])}")
    if everything:
        chosen = rows
    elif around:
        at = datetime.datetime.combine(datetime.date.fromtimestamp(rows[0]["wall"]), datetime.time.fromisoformat(around)).timestamp()
        chosen = [r for r in rows if r["wall"] and abs(r["wall"] - at) <= 10.0]
    else:
        bad = {i for i, r in enumerate(rows) if i >= 3 and (r["fps"] < floor or r["floor_behind"])}
        chosen = [r for i, r in enumerate(rows) if any(j in bad for j in (i - 1, i, i + 1))]
    last = None
    for r in chosen:
        if last is not None and r["t"] - last > 1.5:
            print("    ...")
        print("  " + text(r))
        last = r["t"]
    if around and chosen:
        print("  the stats at that time: " + min(chosen, key=lambda r: abs(r["wall"] - at))["stats"])


if __name__ == "__main__":
    main()

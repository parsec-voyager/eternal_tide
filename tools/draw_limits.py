#!/usr/bin/env python3
"""The speed alarm: what each map gives a graphics chip to draw in a set dive, held against what it gave before
(tools/draw_limits.txt). A change that has a map draw a lot more fails here, before anyone times it in a headset.

  GODOT=<Godot's program> tools/draw_limits.py                 every map of the list
  tools/draw_limits.py torus_cells rooms.rooms                 these alone
  tools/draw_limits.py --write [names]                         the list's counts written anew: where a change means to
                                                               draw more or less (its pull request says why)
  tools/draw_limits.py --maps=<folder> --list=<file>           maps that aren't public, against a list kept off GitHub:
                                                               one that isn't in it yet is added

For each map the triangles in the view that face the eye, on average over the dive's stops and at the heaviest one, and
the draw calls. In the headset a frame of many triangles goes by the first (the chip sorts them into its bins), the
frame's own thread by the second. SHARE more than the list says is a FAIL, and as much less is one too: something's missing from the picture,
or the list is to be written anew, or a later change could take back what this one gained and nobody would know.

What it doesn't see: how long a pixel takes (the maps drawn a ray a pixel, whose triangles are few), the builds' and the
flight's own time, what's drawn because a build came late, and how far ahead of the flight the frames are built (--no-lead). The headset's timing stays what counts (docs/quest.md).

Linux only, drawn by the processor (Mesa's lavapipe), with a layer under Godot that counts (draw_count.c):
apt-get install zsh xvfb mesa-vulkan-drivers libvulkan-dev gcc, the extension in godot/bin/, the project imported once.
LANES maps at once (as many as the machine has cores). Exits with 0 only if every map passed.
"""
import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
LIST = HERE / "draw_limits.txt"
# How far off is a FAIL. The same code's counts came within 0.035 of one another: 65 flights in a cloud session, 26 on
# GitHub's machines, whose Mesa is a year newer; most within 0.01
SHARE = 0.1
# The public maps that aren't counted: the Earth (made-up tiles are a few triangles on a globe, the real ones Google's),
# a scene whose meshes aren't in the repo (made:scene is in its place), and the solid fractals, each two triangles
UNCOUNTED = {"google_earth.earth", "r6c_configs.scene"} | {file.stem for file in (ROOT / "vectors/maps").glob("*.march.json")}
# So many more or fewer cost nothing, whatever share of a map's few they are; but a map is to have half its own left
LEAST = {"mean": 5000, "most": 5000, "calls": 15}
# On average over the dive, for maps that are new to a list: of 15 scenes timed in the headset in December 2026 the seven
# under it held 72 frames a second, six of the eight over it didn't. (A triangle that lies in several of the chip's bins
# costs it several times and is counted once here, one too small to touch a pixel nothing: so it's a map held against
# itself that a count tells most of)
HOLDS = 550_000
MINUTES = 5
# The headset's own ceilings and settings (main.gd's PIECES_MOST_HEADSET and REACH_MOST_HEADSET, ui_layout.json's
# headset_default), and a window as wide as its two eyes together (draw_limits.gd's HIGH). No frames led by the
# flight: it waits for every build, so the lead adds nothing but where they stand, which goes by the clock (the cube
# sphere's heaviest stop, led: 39,177 to 49,607 triangles by how fast the machine was)
FLIGHT = ["--window", "--no-link", "--detail=70", "--pieces-most=11.8", "--reach-most=9.8", "--view-reach=off",
          "--no-lead", "--set=app.far_arches=true", "--tiles=synthetic", "--test=res://tests/draw_limits.gd"]
GODOT = ["--resolution", "528x432", "--rendering-method", "mobile", "--fixed-fps", "60"]
# How fast the dive goes, in heights a second: slower where it soon ends at a bare surface, with nothing else in view
DIVE, DIVES = 8, {"scene": 2, "rooms": 0.3}

Counts = collections.namedtuple("Counts", "mean most calls")
Line = collections.namedtuple("Line", "words counts")
SAID = {"mean": "triangles on average", "most": "triangles at the heaviest moment", "calls": "draw calls"}

# The flights under way, and whether they're being stopped (Ctrl-C, or whoever runs this has no more time for it)
RUNNING, STOPPING = set(), threading.Event()


def read(path):
    """A list's maps: a name to its flight's own words and its counts (None: not counted yet)."""
    lines = {}
    for line in path.read_text(encoding="utf-8").splitlines() if path.exists() else []:
        if not line.strip() or line.startswith("#"):
            continue
        name, counts, words = (part.strip() for part in line.split("|"))
        lines[name] = Line(words.split(), Counts(*map(int, counts.split())) if counts else None)
    return lines


def written(path, lines):
    """The list with these lines, what's said at its head kept."""
    head = [line for line in path.read_text(encoding="utf-8").splitlines() if line.startswith("#")] if path.exists() else []
    wide = max(map(len, lines), default=0)
    body = [f"{name:{wide}} | {' '.join(f'{n:7}' for n in counts or ())} | {' '.join(words)}".rstrip()
            for name, (words, counts) in lines.items()]
    path.write_text("\n".join(head + body) + "\n", encoding="utf-8")


def judged(counts, before):
    """What's wrong with a map's counts, held against those before, in words: none is a pass."""
    wrong = []
    for name, now in counts._asdict().items():
        old = getattr(before, name)
        if abs(now - old) <= max(SHARE * old, LEAST[name]) and 2 * now >= old:
            continue
        if now > 2 * old:
            share = f"{now / old:.1f} times" if old else "against"
        else:
            share = f"{abs(now - old) / old:.0%} {'more' if now > old else 'less'} than"
        wrong.append(f"{now:,} {SAID[name]}, {share} the {old:,} before")
    return wrong


def counted(log):
    """A flight's counts, by its log; None if it didn't get to its end."""
    stops = re.findall(r"^DRAWN .*: (\d+) triangles, (\d+) draw calls", log, re.M)
    if "\nDRAWN ALL" not in log or not stops:
        return None
    triangles, calls = zip(*(map(int, stop) for stop in stops))
    return Counts(round(sum(triangles) / len(stops)), max(triangles), round(sum(calls) / len(stops)))


def layer(folder):
    """The counting layer built, and what tells Vulkan of it, and to draw by the processor whatever else is there."""
    drivers = sorted(pathlib.Path("/usr/share/vulkan/icd.d").glob("lvp_icd*.json"))
    if not drivers:
        sys.exit("Mesa's lavapipe isn't there: apt-get install mesa-vulkan-drivers")
    library = folder / "draw_count.so"
    subprocess.run(["cc", "-O2", "-shared", "-fPIC", "-fvisibility=hidden", "-Wall", "-Werror", "-o", library,
                    HERE / "draw_count.c"], check=True)
    manifest = {"file_format_version": "1.1.0", "layer": {
        "name": "VK_LAYER_ETERNAL_TIDE_draw_count", "type": "GLOBAL", "library_path": str(library), "api_version": "1.3.0",
        "implementation_version": "1", "description": "what each frame gives the graphics chip to draw",
        "functions": {"vkGetInstanceProcAddr": "count_instance", "vkGetDeviceProcAddr": "count_device"}}}
    (folder / "draw_count.json").write_text(json.dumps(manifest), encoding="utf-8")
    return {"VK_LAYER_PATH": str(folder), "VK_INSTANCE_LAYERS": manifest["layer"]["name"],
            "VK_DRIVER_FILES": str(drivers[0]), "VK_ICD_FILENAMES": str(drivers[0])}


def made(name, folder, godot):
    """A map this repo has the makings of, made: its file."""
    kind = name.removeprefix("made:")
    if kind == "scene":
        subprocess.run([godot, "--headless", "--path", ROOT / "godot", "--script", "res://tests/draw_scene.gd", "--", f"--out={folder}"],
                       check=True, stdout=subprocess.DEVNULL)
        return folder / "draw_scene.scene.json"
    raise SystemExit(f"no way to make {name}")


def flown_with(name, words):
    """A map's flight's own arguments, with the dive of its kind if they don't say how fast (torus_cells has no kind)."""
    dive = DIVES.get(re.split("[.:]", name)[-1], DIVE)
    return words if any(word.startswith("--dive=") for word in words) else [f"--dive={dive}", *words]


def end(flights):
    """Flights stopped whole: each its script, the made-up screen and the game. (The script gives the game 5 s to go, then
    sees to its log)"""
    def signalled(flight, number):
        try:
            flight.poll()
            os.killpg(flight.pid, number)
        except ProcessLookupError:
            return False
        return True

    flights = [flight for flight in flights if signalled(flight, signal.SIGTERM)]
    until = time.monotonic() + 8
    while (flights := [flight for flight in flights if signalled(flight, 0)]) and time.monotonic() < until:
        time.sleep(0.1)
    for flight in flights:
        signalled(flight, signal.SIGKILL)


def fly(words, file, folder, layer_says, godot):
    """A map's dive flown: its counts or None, and what went wrong. A flight that broke off is flown once more, and says
    so: Mesa's way of drawing outlines has crashed now and then, whatever was drawn. What it counts is never tried twice."""
    counts, problem, broke = flown(words, file, folder, layer_says, godot)
    if broke and not STOPPING.is_set():
        counts, second, _ = flown(words, file, folder / "again", layer_says, godot)
        problem = f"the first try broke off: {problem}" if counts else f"{second}, and so did a first try: {problem}"
    return counts, problem


def flown(words, file, folder, layer_says, godot):
    """One try at it: its counts or None, what went wrong, and whether it broke off without a word of why."""
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    # (a home of its own: its settings, and what it keeps of the map, are nobody's)
    env = {**os.environ, **layer_says, "GODOT": godot, "DRAW_COUNT": str(folder / "counts.txt"),
           "XDG_DATA_HOME": str(folder / "home")}
    # (on a made-up screen even where there's one: nobody's to resize it, or to look at it)
    env.pop("DISPLAY", None)
    flight = [HERE / "godot_test.sh", folder, *GODOT, "--", f"--map={file}", *FLIGHT, *words]
    # (a group of its own, to be stopped whole)
    running = subprocess.Popen(flight, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    RUNNING.add(running)
    if STOPPING.is_set():
        end([running])
    try:
        ended = running.wait(60 * MINUTES)
    except subprocess.TimeoutExpired:
        ended = f"still running after {MINUTES} minutes"
        end([running])
        running.wait()
    RUNNING.discard(running)
    log = (folder / "log.txt").read_text(encoding="utf-8", errors="replace") if (folder / "log.txt").exists() else ""
    shutil.rmtree(folder / "home", ignore_errors=True)
    errors = [line for line in log.splitlines() if re.match(r"(SCRIPT |USER )?ERROR", line) and "leaked at exit" not in line]
    errors += re.findall(r"^DRAWN FAIL: .*", log, re.M)
    if errors:
        return None, errors[0], False
    if not ended:
        counts = counted(log)
        return counts, "" if counts else "it ended before its last stop", counts is None
    return None, f"it ended with {ended}" if isinstance(ended, int) else ended, True


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*", metavar="map")
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--maps", type=pathlib.Path, default=ROOT / "vectors/maps")
    parser.add_argument("--list", type=pathlib.Path, default=LIST)
    parser.add_argument("--out", type=pathlib.Path)
    given = parser.parse_args()
    godot = shutil.which(os.environ.get("GODOT", "godot"))
    if not godot:
        sys.exit("Godot's program isn't found: GODOT=<its path> tools/draw_limits.py")
    lines = read(given.list)
    own = given.maps.resolve() != ROOT / "vectors/maps"
    if own and given.list.resolve() == LIST:
        parser.error("--maps wants a --list of its own: this repo's is public")
    if own:
        for file in sorted(given.maps.glob("*.json")):
            lines.setdefault(file.name.removesuffix(".json"), Line([], None))
    if unknown := [name for name in given.names if name not in lines]:
        sys.exit(f"not in {given.list}: {', '.join(unknown)}")
    names = given.names or list(lines)
    out = (given.out or pathlib.Path(tempfile.mkdtemp(prefix="draw_limits_"))).resolve()
    out.mkdir(parents=True, exist_ok=True)
    # (the game lists its own maps' folder, which a fresh checkout has none of, and errors without one)
    (ROOT / "godot/maps").mkdir(exist_ok=True)
    says = layer(out)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    failed, changed = [], []
    # (what's made is 100 MB, and nobody's once it's flown)
    with tempfile.TemporaryDirectory(prefix="draw_limits_made_") as makings, \
            concurrent.futures.ThreadPoolExecutor(int(os.environ.get("LANES", os.cpu_count()))) as pool:
        files = {name: made(name, pathlib.Path(makings), godot) if name.startswith("made:")
                 else (given.maps / f"{name}.json").resolve() for name in names}
        folders = {name: out / name.replace(":", "_") for name in names}
        flights = {name: pool.submit(fly, flown_with(name, lines[name].words), files[name], folders[name], says, godot) for name in names}
        try:
            for name in names:
                counts, problem = flights[name].result()
                before = lines[name].counts
                if counts is None:
                    failed.append(name)
                    print(f"draw {name}: FAIL ({problem}; its log: {folders[name]}/log.txt)", flush=True)
                    continue
                said = f"{counts.mean:,} triangles on average, {counts.most:,} at the most, {counts.calls} draw calls"
                said += f" ({problem})" if problem else ""
                if before is None or given.write:
                    lines[name] = lines[name]._replace(counts=counts)
                    heavy = f"; HEAVY: over {HOLDS:,}, few held 72 frames a second in the headset" if counts.mean > HOLDS else ""
                    print(f"draw {name}: {said}, {'new' if before is None else 'written'}{heavy}", flush=True)
                elif wrong := judged(counts, before):
                    failed.append(name)
                    changed.append(name)
                    print(f"draw {name}: FAIL: {'; '.join(wrong)}", flush=True)
                else:
                    print(f"draw {name}: PASS: {said}", flush=True)
        except BaseException:
            STOPPING.set()
            pool.shutdown(wait=False, cancel_futures=True)
            end(list(RUNNING))
            raise
    if given.write or own:
        written(given.list, lines)
    print(f"draw limits: {len(names) - len(failed)} of {len(names)} pass" + (f". Not: {' '.join(failed)}" if failed else ""))
    if changed:
        print(f"Where the change means to: tools/draw_limits.py --write {' '.join(changed)}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

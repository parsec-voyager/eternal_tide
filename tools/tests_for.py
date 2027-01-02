"""The game's tests (tools/regress_tests.txt) that a change can break, by the files it changes: what a pull request's
push flies on GitHub (what_to_run.py). A list of names for tools/regress.sh, of those marked @pc and of the headset's
that a made-up headset flies (@standin), for what this checkout has changed since a commit:

  tools/regress.sh /tmp/out public $(python3 tools/tests_for.py origin/main)
  tools/regress.sh /tmp/out standin $(python3 tools/tests_for.py origin/main)

A map's kind is in its name (sphere_cube.sphere.json; the surface maps have none), and each kind is drawn and flown by
files of its own, listed here: a change to those alone flies the tests that open a map of that kind. So does one to a
part of the game that few tests use. Any other file of the game's, or one that isn't listed, flies all of them; a file no
test here reads flies none (notes, the crates' own tests). In doubt a file isn't listed: what's left out here is flown
later all the same, on main after the merge, but one that fails there is found late.
"""
import collections
import fnmatch
import pathlib
import re
import subprocess
import sys

LIST = pathlib.Path(__file__).parent / "regress_tests.txt"
Test = collections.namedtuple("Test", "line script kinds slow")

# Files that every test goes by, and then those that none does (a kind of map's own, below, come before these)
ALL = [".github/workflows/game.yml", "tools/what_to_run.py", "tools/tests_for.py", "tools/regress.sh",
       "tools/regress_ci.sh", "tools/godot_test.sh", "tools/progress.sh", "crates/surface/src/lib.rs",
       "crates/earth/src/threads.rs"]
# What regress_ci.sh tries before the tests, whichever they are (regress_verdicts.sh): the fewest
VERDICTS = ["tools/regress_verdicts.sh"]
# The flights of Blender's that same_start is held to: the fewest too, which it's among
STARTS = ["vectors/starts/*"]
NONE = ["*.md", "*.uid", "docs/*", "crates/*/tests/*", "crates/*/examples/*", "crates/python/*", "python/*", "blender/*", "spec/*",
        "flights/*", "tools/*", "vectors/engine/*", "vectors/features/*", "vectors/flight/*", "vectors/physics/*",
        "vectors/rates/*", "LICENSE", "THIRD_PARTY.txt", "pyproject.toml", "*.gitignore", ".config/*", ".github/*",
        "godot/export_presets.cfg"]
# One short flight on a map of each kind, and every map of the repo's opened: flown with whatever else is chosen
ALWAYS = ["replay_smooth*", "same_start", "xr_maps_*", "ui_maps"]
# The panel, the menus and the controls, whatever the map
INTERFACE = ["ui_*", "menu_*", "pad_*", "radio_panel", "bindings_check", "hud_clock", "xr_hud_stub", "pointed_throttle",
             "easy_controls", "sound_check", "profile_*", "link_*", "pilots_followed", "cant_fly", "pressed_as_it_loads",
             "who_flies", "loop_shown"]
# A kind of map's own files: measured on 24 December 2026, by which functions of the Rust code each test runs. The first
# line that has a file counts, so a file that two kinds share stands above those of one
KINDS = [
    (["crates/godot/src/sphere/passes.rs", "crates/godot/src/low_pass.rs"], "sphere mandelbrot march copies"),
    (["crates/engine/src/mandelbrot.rs"], "mandelbrot march copies"),
    (["crates/engine/src/march.rs", "crates/engine/src/place.rs", "crates/godot/src/march_low.rs",
      "crates/godot/src/solid.rs"], "march copies"),
    (["crates/engine/src/planet.rs", "crates/godot/src/planet.rs", "godot/air*"], "sphere earth"),
    (["crates/engine/src/copies*", "crates/godot/src/copies*", "godot/copies*", "tools/copies_map.py",
      "tools/ice_crystal.py", "tools/horned_sphere.py", "tools/fractal_city.py", "tools/cathedral.py"], "copies"),
    (["crates/engine/src/march/*", "crates/godot/src/march.rs", "crates/godot/src/march_share.rs",
      "crates/godot/src/march_land.rs", "crates/godot/src/land.glsl", "godot/march_*", "tools/march_map.py",
      "tools/march_shapes.py"], "march"),
    (["crates/engine/src/sphere_*", "crates/godot/src/sphere*", "crates/godot/src/frames/sphere_worlds.rs",
      "crates/surface/src/sphere.rs", "godot/sphere*", "tools/sphere_map.py"], "sphere"),
    (["crates/engine/src/rooms*", "crates/godot/src/rooms*", "tools/rooms_map.py"], "rooms"),
    (["crates/earth/*", "crates/godot/src/earth.rs", "crates/godot/src/google_key.rs", "godot/earth_sky.gdshader", "tools/made_up_planet.py"], "earth"),
    (["crates/godot/src/mandelbrot.rs", "tools/mandelbrot_map.py"], "mandelbrot"),
    # (the surface maps' frames, which a sphere has too, and their floor. The Earth's tests begin on such a map)
    ([f"crates/engine/src/{name}.rs" for name in (
        "chart", "frames", "hash", "layout", "mesh", "mesh_giants", "mesh_pieces", "motion", "pieces", "settle",
        "solids")]
     + [f"crates/godot/src/{name}.rs" for name in (
         "frames", "frames/builder", "frames/frames_map", "frames/gates", "frames/giants", "frames/inside",
         "frames/layout", "frames/view", "workers")] + ["crates/surface/src/shape.rs"], "surface sphere earth copies"),
    ([f"crates/engine/src/{name}" for name in (
        "bars.rs", "below*", "cell_floor.rs", "cells.rs", "centers.rs", "faces.rs", "giant.rs",
        "giants.rs", "ground.rs", "inside.rs", "keep.rs", "kept.rs", "level.rs", "levels.rs", "motif.rs",
        "near*", "patch.rs", "records.rs", "rule.rs", "rule_giants.rs", "smooth*", "sub_*", "subdivide.rs", "supply*",
        "tick.rs", "tiling.rs")]
     + [f"crates/godot/src/{name}.rs" for name in (
         "built_levels", "first_draws", "floor_view", "meshes", "pace", "patches", "plain", "rays", "readouts",
         "rungs_ahead", "sub_patches", "warmer")]
     + ["crates/surface/*", "tools/curved_maps.py"], "surface earth"),
]
# A kind's older files, by what ends their names
OLDER = {"fractal": "copies"}
# The scripts that few tests do more with than load them, and the tests for each: with these any that names the script
# itself ("res://xr.gd")
SCRIPTS = {
    "bindings.gd gamepad.gd helm.gd pads.gd": INTERFACE,
    "earth_key.gd key_by_wifi.gd": ["google_key", "menu_check", "attribution_wrap"],
    "easy.gd": INTERFACE,
    "hud.gd": INTERFACE + ["attribution_wrap", "earth_synthetic", "fast_approach", "follow_refused", "orbit_height",
                          "spectator_*", "thumbnail"],
    "link.gd spectator.gd": INTERFACE + ["spectator_*", "follow_refused"],
    "menu.gd lesson.gd notice.gd start.gd worlds.json": INTERFACE + ["paused_*", "thumbnail"],
    "reload.gd": ["*reload*", "paused_*", "cant_fly"],
    "sound.gd": INTERFACE,
    "ui.gd ui_layout.json": INTERFACE + [
        "attribution_wrap", "camera_scale", "click_what_you_see", "deselect_*", "follow_refused", "mandelbrot_settings",
        "paused_*", "piece_size_live", "spectator_*", "thumbnail"],
    "xr.gd xr_screen.gd": INTERFACE,
}
# What the headset's tests go through that not every test does: a change to one of these flies them all, and so does one
# that flies every other test. (Their pictures are of where things are in each eye, not of how a map is drawn)
HEADSET = ["godot/xr.gd", "godot/tests/remote_hands.gd", "tools/stand_in_headset.sh", "tools/start_check.sh",
           "godot/earth_sky.gdshader", "tools/earth_rim.py", "tools/stereo_pairs.py"] + [
    f"godot/{name}" for names in SCRIPTS for name in names.split()]


def one_of(name, patterns):
    return any(fnmatch.fnmatch(name, pattern) for pattern in patterns)


def listed(text=None):
    """The tests a PC flies, in the list's order: each its line, its script, the kinds of map it opens, whether it's
    slow. Of the list as it is here, or as it's given."""
    tests = {}
    for line in (LIST.read_text(encoding="utf-8") if text is None else text).splitlines():
        if line.startswith("#") or "@pc" not in line or "@pc=no" in line:
            continue
        name, _, _, words = (part.strip() for part in line.split("|", 3))
        script = re.search(r"@test=(\S+)", words)
        maps = [pathlib.PurePath(file).name.removesuffix(".json").partition(".")
                for word in re.findall(r"--maps?=(\S+)", words) for file in word.split(",")]
        tests[name] = Test(line, script[1] if script else name, {OLDER.get(kind, kind) or "surface" for _, _, kind in maps},
                           "@pc=slow" in words)
    return tests


def unknown(names):
    """Those of the names that GitHub flies no test by, as each says: a test of another place's, or of none."""
    lines = [line.split("|") for line in LIST.read_text(encoding="utf-8").splitlines() if line.count("|") > 2]
    where = {line[0].strip(): line[1].strip() for line in lines if not line[0].startswith("#")}
    ours = {name for name, place in where.items() if place in ("mac", "mac!")} | set(headset())
    return [f"{name} (it's flown on {where[name]} alone)" if name in where else name for name in names if name not in ours]


def headset(text=None):
    """The headset's tests that a made-up headset flies on GitHub: the name of each, and its line."""
    lines = (LIST.read_text(encoding="utf-8") if text is None else text).splitlines()
    split = [[part.strip() for part in line.split("|", 3)] for line in lines if line.count("|") > 2 and line[0] != "#"]
    return {name: words for name, where, _, words in split if where == "standin" or "@standin" in words}


def new(before):
    """The tests that weren't flown on GitHub by the list as it was, a PC's or the headset's: those are flown there three
    times at once (regress_ci.sh), so that one that passes now and then shows before it's everybody's."""
    return [test for test in listed() if test not in listed(before)] + [test for test in headset() if test not in headset(before)]


def for_headset(files, before):
    """The headset's tests for a change to these files: all of them or none, 14 minutes on a machine of their own."""
    tests = headset()
    # (a test may be another's script, with arguments of its own: @test=)
    scripts = {(re.search(r"@test=(\S+)", words) or [None, test])[1] for test, words in tests.items()}
    texts = [(LIST.parent.parent / f"godot/tests/{script}.gd").read_text(encoding="utf-8") for script in scripts]
    for file in files:
        name = file.rpartition("/")[2]
        if file == "tools/regress_tests.txt":
            found = tests != headset(before)
        elif file.startswith("godot/tests/") and file.endswith(".gd"):
            found = name.removesuffix(".gd") in scripts or any(f"/{name}" in text for text in texts)
        else:
            found = one_of(file, HEADSET) or of_file(file, {}) is None
        if found:
            return list(tests)
    return []


def of_file(file, tests):
    """The names of those a change to this file can break; None if that may be any."""
    folder, _, name = file.rpartition("/")
    if one_of(file, ALL):
        return None
    for files, kinds in KINDS:
        if one_of(file, files):
            kinds = set(kinds.split())
            return [test for test in tests if tests[test].kinds & kinds
                    and not ("surface" in kinds and one_of(test, INTERFACE))]
    if one_of(file, VERDICTS + STARTS):
        return [test for test in tests if one_of(test, ALWAYS)]
    if one_of(file, NONE):
        return []
    if folder == "vectors/maps" and name.count(".") == 2:
        kind = name.split(".")[1]
        return [test for test in tests if OLDER.get(kind, kind) in tests[test].kinds]
    if folder == "godot/worlds":
        return [test for test in tests if one_of(test, INTERFACE)]
    if folder == "godot":
        for names, patterns in SCRIPTS.items():
            if name in names.split():
                return [test for test in tests if one_of(test, patterns) or names_it(tests[test].script, name)]
    return None


def names_it(script, name):
    """Whether a test's script names this one of the game's: made for it, as xr_refresh.gd is for xr.gd"""
    return f'"res://{name}"' in (LIST.parent.parent / f"godot/tests/{script}.gd").read_text(encoding="utf-8")


def chosen(files, before):
    """The names of the tests for a change to these files, `before` being the list of tests as it was: in the list's
    order. The slow ones only where their own script or line is what changed, or their kind of map has no other test."""
    tests, old = listed(), listed(before)
    plain = {test for test in tests if not tests[test].slow}
    names, own = set(), {test for test in tests if test not in old or tests[test].line != old[test].line}
    for file in files:
        if file == "tools/regress_tests.txt":
            continue
        if file.startswith("godot/tests/") and file.endswith(".gd"):
            script = pathlib.PurePath(file).stem
            flown = {test for test in tests if tests[test].script == script}
            own |= flown
            # (one that others load, or one that isn't flown here)
            found = None if not flown and used(script) else []
        else:
            found = of_file(file, tests)
        names |= plain if found is None else set(found)
    names = {test for test in names if test in plain or tests[test].kinds == {"rooms"}} | own
    return [test for test in tests if names and (test in names or one_of(test, ALWAYS))]


def used(script):
    return any(f"/{script}.gd" in other.read_text(encoding="utf-8")
               for other in (LIST.parent.parent / "godot/tests").glob("*.gd") if other.stem != script)


def since(commit, to=None):
    """The tests for what has changed since this commit, in the checkout as it is or in another commit, and those of
    them that are new."""
    def git(*command):
        return subprocess.run(["git", *command], capture_output=True, text=True, check=True, cwd=LIST.parent).stdout
    files = git("diff", "--name-only", "--no-renames", commit, *([to] if to else []), "--", ":/").splitlines()
    before = git("show", f"{commit}:tools/regress_tests.txt")
    return chosen(files, before) + for_headset(files, before), new(before)


if __name__ == "__main__":
    print(" ".join(since(sys.argv[1])[0]))

"""The tools' own checks tried on what they're to refuse (tools/earth_rim.py, stereo_pairs.py, png_diff.py,
gpu_segments.py, battery_compare.py, record_reference_features.py, draw_limits.py, game_copy.sh): made-up pictures, a
made-up Blender and a made-up library, so neither ffmpeg, Blender nor a headset is needed. The game's tests as
tests_for.py chooses them for a change, and the workflows as what_to_run.py does. And THIRD_PARTY.txt
(tools/third_party.py) held to the crates linked in, as cargo has them, the game's shaders to what a Mac takes and to
names of their own, and every crate with tests to being one whose tests are run. And which way a map made by hand starts
out looking (march_map.py's look(), copies_map.py's and rooms_map.py's too). Run: python -I
python/tests/test_tools.py"""
import contextlib
import io
import json
import math
import os
import re
import subprocess
import sys
import tempfile
import tomllib

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "tools"))
import battery_compare
import draw_limits
import earth_rim
import gpu_segments
import march_map
import png_diff
import record_reference_features as features
import stereo_pairs
import tests_for
import third_party
import what_to_run

SPACE, AIR, GLOBE, WHITE = (0, 0, 0), (91, 153, 251), (238, 232, 255), (255, 255, 255)


def eye(left, right, globe=GLOBE):
    """An eye's row: space, the rim, the globe, the rim, space"""
    middle = [AIR] * left + [globe] * (1200 - left - right) + [AIR] * right
    return [SPACE] * 400 + middle + [SPACE] * (2064 - 400 - len(middle))


def rim_passes(left_eye, right_eye, rows=25):
    lines = [left_eye + right_eye] * rows + [[SPACE] * 4128] * (25 - rows)
    return not earth_rim.judge(earth_rim.measure(lines))


def test_rim():
    good = eye(3, 4)
    assert rim_passes(good, good)
    assert rim_passes(eye(4, 7), eye(4, 7)), "Google's tiles' rim"
    for bad, what in [([WHITE] * 2064, "all white"), ([SPACE] * 2064, "all black"), (eye(0, 0), "no air"),
                      (eye(0, 0, (120, 120, 120)), "a gray globe with no air"), (eye(0, 4), "no air on one side"),
                      (eye(0, 56), "the sky's planet beside the globe")]:
        assert not rim_passes(bad, bad), what
        assert not rim_passes(good, bad) and not rim_passes(bad, good), what + ", in one eye"
    assert not rim_passes(good, good, rows=12), "half a globe"


def test_look():
    def turned(q, v):
        w, x, y, z = q
        t = [2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0])]
        return [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2],
                v[2] + w * t[2] + x * t[1] - y * t[0]]

    ways = [(-1.63, 2.71, -1.42), (0, 0, -1), (0, 0, 1), (0, 0, -5.0), (1, 0, 0), (0, -1, 0), (1, 2, 3), (-1, -2, -3)]
    for ahead in ways:
        for up in [(0, 0, 1), (0, 1, 0), (1, 2, 3)]:
            q = march_map.look(ahead, up)
            assert abs(math.hypot(*q) - 1.0) < 1e-12, (ahead, up, q)
            seen, right, over = turned(q, (0, 0, -1)), turned(q, (1, 0, 0)), turned(q, (0, 1, 0))
            assert math.dist(seen, [x / math.hypot(*ahead) for x in ahead]) < 1e-12, (ahead, up, seen)
            along = [ahead[1] * up[2] - ahead[2] * up[1], ahead[2] * up[0] - ahead[0] * up[2],
                     ahead[0] * up[1] - ahead[1] * up[0]]
            if math.hypot(*along) > 1e-9:
                # Up is up in the picture: nothing of it to the side
                assert abs(sum(a * b for a, b in zip(right, up))) < 1e-9 < sum(a * b for a, b in zip(over, up)), (ahead, up)


def test_recording():
    name, duration = "auto_scale_capped", 2.0
    whole = {"name": name, "dt": 0.01, "settings": {"loop": 1}, "initial": {"scale": 1.0}, "steps": [{}] * 200}
    real = features.subprocess.run
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, name + ".json")

        def flown(code, written):
            """The recording left at path after a Blender that exits with code, having written that; whether it failed"""
            with open(path, "w") as f:
                f.write("the old one")

            def blender(command, env, **_):
                assert command.index("--python-exit-code") < command.index("--python")
                if written is not None:
                    with open(env["FEATURES_VECTOR"], "w") as f:
                        f.write(written)
                return subprocess.CompletedProcess(command, code, "", "")

            features.subprocess.run = blender
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    features.fly("scene", "plan", folder, path, name, "", duration, moved=True)
                failed = False
            except SystemExit as error:
                failed = "FEATURES FAIL" in str(error.code)
            finally:
                features.subprocess.run = real
            assert os.listdir(folder) == [name + ".json"], "something left beside it"
            with open(path) as f:
                return f.read(), failed

        for code, written, what in [(9, None, "a failed Blender"), (9, json.dumps(whole), "failed after writing"),
                                    (0, None, "nothing written"), (0, "{", "half a file"),
                                    (0, json.dumps(dict(whole, steps=[])), "no ticks"),
                                    (0, json.dumps(dict(whole, name="scale_up")), "another scenario's")]:
            assert flown(code, written) == ("the old one", True), what
        text, failed = flown(0, json.dumps(whole))
        assert not failed and json.loads(text) == dict(whole, moved=True)

        # A scenario that isn't one: said, before Blender or the scene are touched
        features.subprocess.run = lambda *_, **__: (_ for _ in ()).throw(AssertionError("Blender run"))
        argv, sys.argv = sys.argv, ["record", folder, "auto_scale_caped"]
        try:
            features.main()
            raise AssertionError("a misspelled scenario passed")
        except SystemExit as error:
            assert "auto_scale_caped" in str(error.code)
        finally:
            sys.argv, features.subprocess.run = argv, real


def diamond(rows, x, y, size, rgb):
    """A quad standing on a corner, its middle at (x, y)"""
    for down in range(-size, size + 1):
        half = size - abs(down)
        rows[y + down][3 * (x - half):3 * (x + half + 1)] = bytes(rgb) * (2 * half + 1)


def stereo(shader_px, scaled_px, magenta=(200, 10, 190), stripe=None):
    """What's wrong in a picture whose pairs sit that many px apart between the eyes, a white line down it at stripe"""
    rows = [bytearray(3 * 800) for _ in range(200)]
    for eye in (0, 400):
        diamond(rows, eye + 100, 100, 60, (10, 180, 20))
        diamond(rows, eye + 100 + (shader_px if eye else 0), 100, 25, magenta)
        diamond(rows, eye + 280, 100, 60, (240, 230, 30))
        diamond(rows, eye + 280 + (scaled_px if eye else 0), 100, 25, (220, 20, 10))
    for row in rows if stripe is not None else []:
        row[3 * stripe:3 * stripe + 15] = b"\xff" * 15
    return stereo_pairs.judge(stereo_pairs.measure(rows))


def test_stereo():
    assert not stereo(3, 20), "the headset's own, 3 December 2026"
    assert len(stereo(20, 20)) == 1, "the levels at two depths"
    assert len(stereo(3, 3)) == 1, "a picture that can't tell"
    assert len(stereo(3, 20, (0, 0, 0))) == 1, "a quad missing"
    assert not stereo(3, 20, stripe=20), "a line beside the quads"
    for at in (100, 280, 296, 520):
        assert len(stereo(3, 20, stripe=at)) == 1, f"a line over a quad, at {at}"
    assert len(stereo_pairs.judge(stereo_pairs.measure([bytes(3 * 800)] * 200))) == 2, "a black picture"


def test_png_blocks():
    """A picture whose sides aren't whole blocks: its last rows and columns are looked at"""
    width, height = 10, 7
    black = [bytes(3 * width)] * height
    corner = black[:-1] + [bytes(3 * width - 3) + b"\xff" * 3]
    whole = png_diff.blocks(width, height, 3, black, 4, 0)
    assert [len(row) for row in whole] == [3, 3]
    apart = [(y, x) for y, row in enumerate(png_diff.blocks(width, height, 3, corner, 4, 0)) for x, mean in enumerate(row) if mean != whole[y][x]]
    assert apart == [(1, 2)]
    # (each block's mean its own pixels': 1 white of the 2 x 3 there)
    assert png_diff.blocks(width, height, 3, corner, 4, 0)[1][2] == (255 / 6,) * 3


def test_gpu_segments():
    """A run over midnight, and a line of the runtime's that only sounds like a segment"""
    def second(at, ms):
        return f"{at} 1 2 I VrApi : FPS=72/72,Prd=40ms,CPU4/GPU=3/4,1000/680MHz,App={ms}ms,GPU%=0.80"
    log = ["12-22 23:59:50.000 1 2 I godot : XR GPU baseline"]
    log += [second(f"12-22 23:59:{s}.500", 10.0) for s in range(53, 60)]
    log += ["12-22 23:59:59.900 1 2 I godot : OpenXR GPU memory 5 MB"]
    log += [second(f"12-23 00:00:0{s}.500", 10.0) for s in range(3)]
    log += ["12-23 00:00:03.000 1 2 I godot : XR GPU no fog"]
    log += [second(f"12-23 00:00:{s:02}.500", 5.0) for s in range(4, 12)]
    log += ["12-23 00:00:12.000 1 2 I godot : XR GPU shaders changed: 0", "12-23 00:00:12.000 1 2 I godot : XR GPU unshaded",
            "12-23 00:00:20.000 1 2 I godot : XR GPU DONE"]
    segments, seconds = gpu_segments.read(log)
    assert [name for _, name in segments] == ["baseline", "no fog", "shaders changed: 0", "unshaded", "DONE"]
    lines = gpu_segments.report(segments, seconds)
    assert lines[2].strip() == "shaders changed: 0" and lines[3].split()[:3] == ["unshaded", "NO", "SAMPLES"], lines
    assert len(lines) == 4 and "10.0 ms at" in lines[0] and "(10 s)" in lines[0] and "5.0 ms at" in lines[1], lines


def test_battery_pops():
    line = "4 loop/recenter events, 1 picture jumps outside them, 0 lone; the view's motion taken out: %d pops in 900 frames, the most 0.0100 of the picture"

    def flagged(before, after):
        return battery_compare.flags("loops", battery_compare.numbers(line % before), battery_compare.numbers(line % after))
    assert flagged(0, 3) == ["pops 0 to 3"] and flagged(5, 10) == ["pops 5 to 10"]
    assert not flagged(0, 2) and not flagged(5, 8) and not flagged(9, 0)


def test_battery_gone():
    # Tests that passed before and crash, run out of time or are missing now: "0 lines flagged" till 25 December 2026
    def compared(before, after):
        with tempfile.TemporaryDirectory() as folder:
            paths = [os.path.join(folder, name) for name in ("before.txt", "after.txt")]
            for path, lines in zip(paths, (before, after)):
                with open(path, "w") as f:
                    f.write("\n".join(lines) + "\n")
            said, asked = io.StringIO(), sys.argv
            sys.argv = ["battery_compare.py", *paths]
            try:
                with contextlib.redirect_stdout(said):
                    battery_compare.main()
            finally:
                sys.argv = asked
            return said.getvalue()

    loops = "torus loops: 4 loop/recenter events; the view's motion taken out: 2 pops in 900 frames, the most 0.0100 of the picture"
    before = ["regress one: PASS, 4 s", "regress two: PASS, 4 s", "regress three: PASS, 4 s", loops, "torus yoyo: YOYO PASS: fine",
              "regress two errors: 3 of Godot's in its log FAIL", "torus pilot a_flight: again least 60.0"]
    assert "0 lines flagged of 7" in compared(before, before)
    said = compared(before, ["regress one: NO VERDICT (a crash), 4 s", "regress two: PASS, 5 s", "torus loops: NO RESULT ()",
                             "torus yoyo: NO RESULT (ERROR: it fell)"])
    assert "4 lines flagged of 4" in said, said
    # (a pilot's flight that wasn't followed to its end: its first line is the flight as it was flown)
    pilot = ["torus pilot a_flight: flown least 60.0", "torus pilot a_flight: again (its busiest 120 s) least 60.0"]
    assert "[1] GONE: a FAIL now: again (its busiest 120 s) REPLAY FAIL" in compared(
        pilot, [pilot[0], "torus pilot a_flight: again (its busiest 120 s) REPLAY FAIL (mac): it ended with 124"])
    for words in (r"one +\[0\] PASS to no verdict: NO VERDICT \(a crash\)", r"loops +\[0\] GONE: pops, most: NO RESULT",
                  r"yoyo +\[0\] PASS to no verdict", r"three +NOT IN THE LATER ONE: PASS"):
        assert re.search(words, said), words + " isn't in:\n" + said
    assert "PASS to FAIL: FAIL (it fell)" in compared(["regress one: PASS, 4 s"], ["regress one: FAIL (it fell), 4 s"])


def test_third_party():
    """Every crate that's linked into the game or the Blender wheel is in THIRD_PARTY.txt, in the version Cargo.lock has,
    and none that isn't"""
    with open(third_party.OUT, encoding="utf-8") as f:
        named = re.findall(r"^(\S+) (\d\S*): .* \(([^()]*)\)$", f.read().split("\n2. OTHER PARTS")[0], re.M)
    for build, package in third_party.CRATES.items():
        there = {(name, version) for name, version, builds in named if build in builds.split(", ")}
        linked = third_party.linked(package)
        assert len(linked) > 40 and there == linked, (f"run tools/third_party.py again. In the {build} and not in "
            f"THIRD_PARTY.txt: {sorted(linked - there)}; there and not in the {build}: {sorted(there - linked)}")


def varyings(folder, name, read=None):
    """How many varyings a shader of the game's has, as Godot counts them: one each, however small, and a matrix's
    columns; its includes' too"""
    read = {name} if read is None else read
    with open(os.path.join(folder, name), encoding="utf-8") as f:
        text = re.sub(r"//.*", "", f.read())
    many = 0
    for kind, copies in re.findall(r"^\s*varying\s+(?:flat\s+|smooth\s+)?(\w+)\s+\w+\s*(?:\[(\d+)\])?\s*;", text, re.M):
        many += {"mat2": 2, "mat3": 3, "mat4": 4}.get(kind, 1) * int(copies or 1)
    for other in re.findall(r'^\s*#include\s+"res://(.+)"', text, re.M):
        if other not in read:
            read.add(other)
            many += varyings(folder, other, read)
    return many


def test_varyings():
    # The headset takes 28 of them and a Mac 31, 15 are Godot's own, and a shader with more isn't made there, though it is
    # on Linux: the Cantor cubes were drawn wrong on a Mac with 17, and in the headset with 15 (24 December 2026)
    folder = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "godot")
    many = {name: varyings(folder, name) for name in os.listdir(folder) if name.endswith(".gdshader")}
    assert many["copies_cube.gdshader"] > 8, many
    over = {name: count for name, count in many.items() if count > 28 - 15}
    assert not over, f"more than the 13 varyings the headset has room for: {over}"


def test_shader_names():
    # A name of the game's global uniforms (project.godot) given to anything else in a shader that has both: Godot takes
    # it, and puts the uniform there too in what it makes of it, which then doesn't compile. The Earth on a shape had its
    # ground black or not there at all, its air's er_far being a length (25 December 2026)
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    with open(os.path.join(root, "godot", "project.godot"), encoding="utf-8") as f:
        names = re.findall(r"^(\w+)=\{", f.read().split("[shader_globals]")[1].split("\n[")[0], re.M)
    assert len(names) > 15, names
    own = re.compile(r"^(?!\s*(?://|global\b)).*\b(?:bool|int|uint|float|[biu]?vec[234]|mat[234])\s+(%s)\b" % "|".join(names),
                     re.M)
    folders = ["godot", os.path.join("crates", "godot", "src")]
    files = [os.path.join(root, folder, name) for folder in folders for name in os.listdir(os.path.join(root, folder))
             if name.endswith((".gdshader", ".gdshaderinc", ".rs"))]
    taken = {}
    for path in files:
        with open(path, encoding="utf-8") as f:
            if found := own.findall(f.read()):
                taken[os.path.basename(path)] = found
    assert not taken, f"a global uniform's name (project.godot) used for something else: {taken}"


def test_tests_for():
    def chosen(*files):
        return set(tests_for.chosen(files, tests_for.LIST.read_text(encoding="utf-8")))

    everything = chosen("godot/main.gd")
    copies, floor = chosen("crates/engine/src/copies/near.rs"), chosen("crates/engine/src/tick.rs")
    panel = chosen("godot/ui.gd")
    assert "copies_fork" in copies and "march_bulb" not in copies and "ui_fits" not in copies, copies
    assert "cells_sierpinski" in copies & chosen("vectors/maps/sierpinski.fractal.json"), "a map file in the older form"
    assert "reload_map" in floor and "copies_fork" not in floor and "ui_fits" not in floor, floor
    assert "ui_fits" in panel and "copies_fork" not in panel, panel
    assert copies | floor | panel < everything
    headset = [bool(tests_for.for_headset([file], tests_for.LIST.read_text(encoding="utf-8"))) for file in (
        "godot/main.gd", "godot/xr.gd", "godot/tests/xr_panel.gd", "godot/tests/remote_hands.gd", "tools/start_check.sh",
        "godot/tests/xr_earth.gd", "tools/earth_rim.py", "godot/tests/hud_clock.gd", "tools/regress_tests.txt", "crates/engine/src/copies/near.rs", "TODO.md")]
    assert headset == [True] * 7 + [False] * 4, headset
    for names in (copies, floor, panel, chosen("godot/tests/hud_clock.gd")):
        assert "replay_smooth_sphere" in names, "a flight on each kind of map, whatever is chosen"
    assert "same_start" in chosen("vectors/starts/flights.json") <= copies & floor & panel
    assert chosen("a_new_file") == everything == chosen("TODO.md", "crates/godot/src/lib.rs")
    assert chosen("TODO.md", "crates/engine/tests/below.rs") == set()
    # (a file that's been renamed or split up since is to be listed again)
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    files = [os.path.relpath(os.path.join(folder, name), root).replace(os.sep, "/")
             for folder, _, names in os.walk(os.path.join(root, "crates")) for name in names]
    for patterns, _ in tests_for.KINDS:
        for pattern in patterns:
            assert not pattern.startswith("crates/") or any(tests_for.one_of(file, [pattern]) for file in files), pattern
    # (so is a test or a script of the game's)
    listed = [line.split("|")[0].strip() for line in tests_for.LIST.read_text(encoding="utf-8").splitlines()
              if line.count("|") > 2 and not line.startswith("#")]
    for pattern in sum(tests_for.SCRIPTS.values(), tests_for.ALWAYS + tests_for.INTERFACE):
        assert any(tests_for.one_of(test, [pattern]) for test in listed), f"tests_for.py: no test is named {pattern}"
    for script in " ".join(tests_for.SCRIPTS).split():
        assert os.path.isfile(os.path.join(root, "godot", script)), f"tests_for.py: there's no godot/{script}"
    assert "radio_panel" in chosen("godot/gamepad.gd") & chosen("godot/ui.gd"), "a radio's way through the panel"
    assert "xr_refresh" in chosen("godot/xr.gd") and "rooms_log" in chosen("godot/link.gd"), "a test made for the script"


def test_flown_on_github():
    """Every test of the game's says in its line how GitHub flies it, or that it doesn't: of 38 tests written in a few days
    17 had no word of it, and flew when somebody asked for them alone (27 December 2026)"""
    text = tests_for.LIST.read_text(encoding="utf-8")
    ways = {"@pc", "@pc=headless", "@pc=beside", "@pc=slow", "@pc=no", "@public=no"}
    for line in text.splitlines():
        if line.startswith("#") or line.count("|") < 3 or line.split("|")[1].strip() not in ("mac", "mac!"):
            continue
        said = {word for word in line.split("|", 3)[3].split() if word.startswith("@pc") or word == "@public=no"}
        assert said and said <= ways, f"how GitHub flies it, one of {sorted(ways)} (the list's head has what each is): {line}"
    assert tests_for.new(text) == []
    without = "\n".join(line for line in text.splitlines() if not line.startswith(("ui_fits ", "xr_panel ")))
    assert tests_for.new(without) == ["ui_fits", "xr_panel"]
    assert {"ui_fits", "xr_panel"} <= set(tests_for.chosen(["tools/regress_tests.txt"], without)
                                          + tests_for.for_headset(["tools/regress_tests.txt"], without))
    assert "sphere_modes" not in tests_for.listed(), "@pc=no"


def test_named():
    """Tests asked for by name (what_to_run.py): one that isn't there stops the run, in place of being left out"""
    def asked(names):
        said = subprocess.run([sys.executable, what_to_run.__file__, "workflow_dispatch"], capture_output=True, text=True,
                              env={**os.environ, "TESTS": names}, cwd=os.path.dirname(what_to_run.__file__))
        return said.returncode, said.stdout + said.stderr

    code, said = asked("ui_fits xr_panel")
    assert code == 0 and "tests=ui_fits xr_panel" in said, said
    code, said = asked("ui_fits ui_fist")
    assert code != 0 and "no such test on GitHub: ui_fist." in said, said
    assert "tools/regress_verdicts.sh" in tests_for.VERDICTS and "ui_maps" in tests_for.chosen(
        ["tools/regress_verdicts.sh"], tests_for.LIST.read_text(encoding="utf-8"))


def test_what_applies():
    def applies(*files):
        return [name for name in ("game", "wheels", "addon") if what_to_run.applies(f"{name}.yml", files)]

    assert applies("TODO.md", "docs/testing.md", "blender/README.md") == []
    assert applies("crates/engine/src/tick.rs") == ["game", "wheels"]
    assert applies("godot/main.gd") == applies("tools/regress.sh") == applies("tools/stand_in_headset.sh") == ["game"]
    assert applies("tools/regress_verdicts.sh") == ["game"]
    assert applies("tools/draw_limits.txt") == ["game", "wheels"], "the counts, and whether it's written as it's read"
    for shape in ("ice_crystal", "cathedral", "horned_sphere"):
        assert "game" in applies(f"tools/{shape}.py"), f"{shape}: its map is made anew for the tests"
    assert applies("vectors/starts/flights.json") == ["game", "addon"], "the flights both are held to"
    assert applies("godot/fog.gdshaderinc") == ["game", "wheels"]
    assert applies("python/tests/test_tools.py") == ["wheels"]
    assert applies("blender/eternal_tide/hud.py", "blender/README.md") == ["addon"]
    for read_by_all in ("vectors/maps/sierpinski.fractal.json", "tools/copies_map.py", "tools/march_map.py"):
        assert applies(read_by_all) == ["game", "wheels", "addon"], read_by_all
    assert applies("crates/engine/src/tick.rs", "blender/tools/ci_register.py") == ["game", "wheels", "addon"]


def test_draws():
    """A change that can have a map draw more is counted, and a count that grew or shrank is told from one that didn't"""
    for file in ("crates/engine/src/tick.rs", "godot/main.gd", "godot/ui_layout.json", "vectors/maps/knobs.json",
                 "tools/draw_limits.txt", "godot/tests/draw_limits.gd", "Cargo.lock"):
        assert what_to_run.draws(["TODO.md", file]), file
    assert not what_to_run.draws(["TODO.md", "docs/maps.md", "crates/engine/tests/below.rs", "crates/python/src/lib.rs",
                                  "godot/tests/hud_clock.gd", "tools/regress.sh", "blender/README.md"])

    Counts, judged = draw_limits.Counts, draw_limits.judged
    before = Counts(100_000, 200_000, 100)
    assert judged(before, before) == judged(Counts(108_000, 185_000, 87), before) == []
    for counts, said in [(Counts(112_000, 200_000, 100), "112,000 triangles on average, 12% more than the 100,000 before"),
                         (Counts(130_000, 200_000, 100), "130,000 triangles on average, 30% more than the 100,000 before"),
                         (Counts(100_000, 700_000, 100), "700,000 triangles at the heaviest moment, 3.5 times the 200,000 before"),
                         (Counts(60_000, 200_000, 100), "60,000 triangles on average, 40% less than the 100,000 before"),
                         (Counts(100_000, 200_000, 160), "160 draw calls, 60% more than the 100 before")]:
        assert judged(counts, before) == [said], judged(counts, before)
    assert judged(Counts(900, 1200, 9), Counts(300, 400, 3)) == [], "a few triangles more"
    assert len(judged(Counts(0, 0, 0), Counts(1784, 2548, 11))) == 3, "an empty picture, of a map of few triangles"
    assert judged(Counts(300_000, 300_000, 9), Counts(0, 0, 3))[0].startswith("300,000 triangles on average"), "none before"

    log = "a word\nDRAWN 0.0 s, height 2: 100 triangles, 4 draw calls, 900 triangles sent\n" \
          "DRAWN 0.5 s, height 1e-3: 301 triangles, 7 draw calls, 900 triangles sent\n"
    assert draw_limits.counted(log + "DRAWN ALL\n") == Counts(200, 301, 6)
    assert draw_limits.counted(log) is None, "a flight that ended early"

    flown_with = draw_limits.flown_with
    assert flown_with("knobs", ["--lit"]) == ["--dive=8", "--lit"] and flown_with("knobs", ["--dive=2"]) == ["--dive=2"]
    assert flown_with("a.scene", []) == flown_with("made:scene", []) == ["--dive=2"]

    lines = draw_limits.read(draw_limits.LIST)
    maps = {name.removesuffix(".json") for name in os.listdir(draw_limits.ROOT / "vectors/maps") if name.endswith(".json")}
    assert {name for name in lines if not name.startswith("made:")} == maps - draw_limits.UNCOUNTED, "every public map"
    assert all(line.counts for line in lines.values()), "a map that was never counted"
    with tempfile.TemporaryDirectory() as folder:
        copy = draw_limits.pathlib.Path(folder) / "limits.txt"
        copy.write_bytes(draw_limits.LIST.read_bytes())
        draw_limits.written(copy, draw_limits.read(copy))
        assert copy.read_text(encoding="utf-8") == draw_limits.LIST.read_text(encoding="utf-8"), "written as it was read"


def test_builds_code():
    """A game for others isn't built round an extension of other Rust code than the checkout's (game_copy.sh)"""
    if os.name == "nt":  # (its scripts aren't run there, and Windows' own `bash` is another system's)
        return
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    with tempfile.TemporaryDirectory() as made:
        def write(name, text):
            os.makedirs(os.path.dirname(os.path.join(made, name)), exist_ok=True)
            with open(os.path.join(made, name), "wb") as f:
                f.write(text)

        def run(command):
            said = subprocess.run(["bash", "-c", f"set -euo pipefail; source '{made}/tools/game_copy.sh'; {command}"],
                                  capture_output=True, text=True)
            return said.returncode, said.stdout + said.stderr

        def needed():
            return run('touch "$root/godot/bin/$own"; need_extension game.dll')

        with open(os.path.join(root, "tools", "game_copy.sh"), "rb") as f:
            write("tools/game_copy.sh", f.read())
        write("godot/project.godot", b'config/version="1.2.3"\n')
        for name in ("Cargo.toml", "Cargo.lock", "crates/a/src/lib.rs", "crates/a/tests/a.rs", "crates/python/src/lib.rs"):
            write(name, b"one\n")
        code, name = run("code_name")
        assert code == 0 and re.fullmatch(r"\d+-\d+\n", name), name
        write("godot/bin/game.dll", b"\0\xffnothing said")
        code, said = needed()
        assert code != 0 and "game.dll isn't built from the Rust code of this checkout (an old one" in said, said
        write("godot/bin/game.dll", b"\0\xffeternal_tide_code=" + name.strip().encode() + b";\0")
        assert needed() == (0, "")
        write("crates/a/tests/a.rs", b"two\n")
        write("crates/python/src/lib.rs", b"two\n")
        write("crates/a/src/.DS_Store", b"two\n")
        assert needed() == (0, ""), "what isn't in the extension changed"
        write("crates/a/src/lib.rs", b"two\n")
        code, said = needed()
        assert code != 0 and "game.dll isn't built from the Rust code of this checkout" in said, said


def test_every_crates_tests_run():
    """A crate's tests are run by `cargo nextest run`, as GitHub does, if it's one of the workspace's default members, and
    compiled for the other systems if check_systems.sh names it"""
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    with open(os.path.join(root, "Cargo.toml"), "rb") as f:
        workspace = tomllib.load(f)["workspace"]
    with open(os.path.join(root, "tools", "check_systems.sh"), encoding="utf-8") as f:
        checked = f.read()
    for crate in workspace["members"]:
        if os.path.isdir(os.path.join(root, crate, "tests")):
            assert crate in workspace["default-members"], f"{crate}'s tests aren't run: Cargo.toml's default-members"
            name = "eternal_tide_" + os.path.basename(crate)
            assert f"-p {name}" in checked, f"{crate}'s tests aren't checked for other systems: tools/check_systems.sh"


if __name__ == "__main__":
    # (every one above: named one by one here, a new one was forgotten and never ran)
    for name, test in list(globals().items()):
        if name.startswith("test_"):
            test()
    print("the tools' checks: ok")

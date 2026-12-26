"""The engine's functions through the Python binding, against the golden vectors of vectors/engine/ (the same ones
crates/engine/tests/vectors.rs holds the Rust to, to the bit). Needs the compiled module: run after the wheel is
built and unpacked over python/ (see test_vectors.py), with nothing but the standard library:

    python -I python/tests/test_engine.py
"""

import array
import base64
import json
import math
import pathlib
import struct
import sys
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "python"))

from eternal_return_core import _native  # noqa: E402


def floats(bits):
    """Numbers written as their 64 bits, as an array of doubles"""
    return array.array("d", struct.unpack(f"<{len(bits)}d", struct.pack(f"<{len(bits)}Q", *bits)))


def same(a, b):
    """The same numbers: the same bits, or equal (a zero of either sign)"""
    return len(a) == len(b) and all(x == y or struct.pack("<d", x) == struct.pack("<d", y) for x, y in zip(a, b))


def test_face_topology():
    """A mesh's faces as Blender takes them (face_topology): a pentagon fanned into a quadrilateral and a triangle
    sharing a diagonal, beside a quadrilateral; not fanned, each as it is; a face of two corners refused"""
    ints = lambda found: list(array.array("i", bytes(found)))
    corner_vert, face_starts, edges, corner_edge = _native.face_topology(array.array("q", [5, 4]), True)
    assert ints(corner_vert) == [0, 1, 2, 3, 0, 3, 4, 5, 6, 7, 8]
    assert ints(face_starts) == [0, 4, 7]
    assert ints(edges) == [0, 1, 1, 2, 2, 3, 3, 4, 4, 0, 5, 6, 6, 7, 7, 8, 8, 5, 0, 3]
    assert ints(corner_edge) == [0, 1, 2, 9, 9, 3, 4, 5, 6, 7, 8]
    corner_vert, face_starts, _edges, corner_edge = _native.face_topology(array.array("q", [5, 4]), False)
    assert ints(corner_vert) == list(range(9)) and ints(face_starts) == [0, 5] and ints(corner_edge) == list(range(9))
    try:
        _native.face_topology(array.array("q", [2]), True)
    except ValueError:
        pass
    else:
        raise AssertionError("a face of two corners was taken")


def test_features_vectors():
    """The flight features (Features.frame()) on the golden vectors the core's own test replays
    (vectors/features: the add-on's flight.py recorded tick by tick, crates/core/tests/features_vectors.rs): the same
    controls and selection each tick, and the camera's place, turn, scale and clip planes within that test's
    tolerances of what the add-on left. Through the binding: the settings and controls as dicts, the selection from a
    Python object's measure()."""
    import math

    def multiply(a, b):
        return (a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
                a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
                a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
                a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0])

    def angle(a, b):
        unit = lambda q: tuple(x / math.sqrt(sum(c * c for c in q)) for x in q)
        a, b = unit(a), unit(b)
        sign = -1.0 if sum(x * y for x, y in zip(a, b)) < 0.0 else 1.0
        minus = math.sqrt(sum((x - sign * y) ** 2 for x, y in zip(a, b)))
        plus = math.sqrt(sum((x + sign * y) ** 2 for x, y in zip(a, b)))
        return 4.0 * math.atan2(minus, plus)

    class Selected:
        """The add-on's selection: its origin, and a box's (the target cube's) nearest point to p for the Mesh settings"""
        def __init__(self):
            self.origin, self.half = None, None

        def measure(self, p):
            if self.origin is None:
                return None
            nearest = None if self.half is None else tuple(
                o + min(max(x - o, -h), h) for x, o, h in zip(p, self.origin, self.half))
            return (self.origin, nearest, False, (1.0, 0.0, 0.0, 0.0), 1)

    files = sorted((ROOT / "vectors/features").glob("*.json"))
    assert files, "no feature vectors"
    for path in files:
        v = json.loads(path.read_text())
        initial, s = v["initial"], v["settings"]
        on_drone = tuple(initial["camera_on_drone"]) if initial.get("camera_on_drone") else (1.0, 0.0, 0.0, 0.0)
        back = (on_drone[0], -on_drone[1], -on_drone[2], -on_drone[3])
        min_scale = max(s["min_scale"], 1e-6)
        settings = dict(
            auto_scale=s["auto_scale"], auto_scale_mesh=s["auto_scale_mesh"],
            auto_scale_max_distance=s.get("auto_scale_max_distance", 0.0),
            auto_scale_max_at_start=s.get("auto_scale_max_at_start", False),
            auto_scale_axes=None if s.get("auto_scale_axes") is None
            else (tuple(s["auto_scale_axes"][0]), tuple(s["auto_scale_axes"][1])),
            bounded=s["bounded"],
            default_clip_start=s["default_clip_start"], scale_lens_clip=s["scale_lens_clip"],
            scale_lens_clip_zoom=s["scale_lens_clip_zoom"], auto_brake=s["auto_brake"], brake_factor=s["brake_factor"],
            min_scale=min_scale, max_scale=s["max_scale"],
            loop_factor=min(s["loop_factor"], s["max_scale"] / min_scale) if s["loop"] else None,
            tidal_lock=s["tidal_lock"], tidal_lock_mesh=s.get("tidal_lock_mesh", False),
            gravity_mesh=s.get("gravity_mesh", False),
            orbit_axes={"selected_obj_axes": "selected", "world_axes": "world"}.get(s["orbit_axes"], "drone"),
            camera=on_drone, camera_tilt=s["camera_tilt"], physics=_native.DroneParams(gravity=(0.0, 0.0, 0.0)),
            gravity=s["gravity"])
        features = _native.Features(*initial["clip"])
        pose = (tuple(initial["position"]), multiply(initial["orientation"], back), (1.0, 0.0, 0.0, 0.0), initial["scale"])
        drone = _native.DroneState((0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (1.0, 0.0, 0.0, 0.0))
        moved = v.get("moved", False)
        selected = Selected()
        worst = [0.0] * 4
        for i, step in enumerate(v["steps"]):
            c = step["controls"]
            controls = dict(commands=_native.Commands(0.0 if moved else c["throttle"], c["pitch"], c["roll"], c["yaw"]),
                            scale=c["scale"], zoom=c["zoom"], lens_clip=c["lens_clip"], brake=c["brake"], orbit=c["orbit"])
            selected.origin = tuple(step["selected"]) if step["selected"] is not None else None
            selected.half = tuple(step["box"]) if step.get("box") else None
            pose, drone, _, _ = features.frame(pose, drone, controls, settings, v["dt"], selected)
            if moved:
                pose = (tuple(step["position"]), pose[1], pose[2], pose[3])
            want = step["position"]
            length = lambda a: math.sqrt(sum(x * x for x in a))
            lever = 0.0 if selected.origin is None else length([w - o for w, o in zip(want, selected.origin)])
            place = length([p - w for p, w in zip(pose[0], want)]) / (1.0 + length(want) + lever)
            turn = angle(multiply(pose[1], on_drone), step["orientation"])
            scale = abs(pose[3] / step["scale"] - 1.0)
            clip = max(abs(features.clip_start / step["clip"][0] - 1.0), abs(features.clip_end / step["clip"][1] - 1.0))
            worst = [max(w, x) for w, x in zip(worst, (place, turn, scale, clip))]
            assert place <= 1e-4 and turn <= 5e-4 and scale <= 1e-4 and clip <= 1e-4, \
                f"{v['name']}, tick {i}: place {place:.2e}, turn {turn:.2e}, scale {scale:.2e}, clip {clip:.2e}"
    # A setting misspelled, and an exception in measure(), are raised, not flown past
    for bad, wanted in ((dict(settings, auto_scael=True), ValueError), (settings, ZeroDivisionError)):
        class Broken:
            def measure(self, p):
                return 1 / 0
        try:
            features.frame(pose, drone, controls, bad, 0.02, Broken())
        except wanted:
            pass
        else:
            raise AssertionError(f"{wanted.__name__} not raised")


def sphere_texts(name):
    """A sphere vectors file"""
    return json.loads((ROOT / f"vectors/engine/{name}.json").read_text())


def near(got, wanted, share, floor=0.0):
    """Two lists of numbers the same to within share of the second's size (its biggest number, floor at least)"""
    size = max([floor] + [abs(x) for x in wanted])
    return len(got) == len(wanted) and all(g == w or abs(g - w) <= share * size for g, w in zip(got, wanted))


def test_sphere_worlds():
    """SphereWorld (a sphere map's anchor, both layouts) on the vectors' worlds: read from its text and written back,
    the points' heights and ways down, the rays, and the recenters, dives and climbs"""
    points, moves = 0, 0
    for layout, name in (("cube", "sphere_world"), ("ico", "sphere_ico")):
        for case in sphere_texts(name)["worlds"]:
            rho, at = floats([case["rho"]])[0], f"{name} {case['text'][:40]}"
            world = _native.SphereWorld(case["text"], rho)
            assert (world.layout, world.n, world.rho, world.text()) == (layout, case["n"], rho, case["text"]), at
            assert near(world.normal(), floats(case["normal"]), 1e-12), f"{at}: its normal"
            for point in case["points"]:
                p = floats(point["p"])
                assert near([world.height(p)], floats([point["height"]]), 1e-12, max(map(abs, p))), f"{at}: a height"
                assert near(world.down(p), floats(point["down"]), 1e-12), f"{at}: a way down"
                points += 1
            for origin, ray, hit in case["rays"]:
                got, hit = world.ray_hit(floats(origin), floats(ray)), floats([hit])[0]
                # (from inside the sphere the add-on met nothing: the engine's tests/sphere_world.rs has what's met)
                if world.height(floats(origin)) < 0.0:
                    assert hit == float("inf") and got > 0.0, f"{at}: a ray's hit from inside, {got}"
                    continue
                assert got == hit or abs(got - hit) <= 1e-9 * abs(hit), f"{at}: a ray's hit, {got} for {hit}"
            # The moves one after another, each from the recorded world before it
            before = case["text"]
            for move in case["moves"]:
                moved, p = _native.SphereWorld(before, rho), floats(move.get("p", []))
                if move["move"] == "recenter":
                    offset = moved.recenter(p, floats([move["reach"]])[0])
                elif move["move"] == "climb":
                    offset = moved.climb(move["k"], p)
                else:
                    offset = moved.dive(move["k"])
                    assert near(moved.normal(), floats(move["normal"]), 1e-12), f"{at}: a dived world's normal"
                # (deeper, a long move is more units than a float has digits, and the anchor as near as its rounding)
                assert moved.n > 40 or moved.text() == move["text"], f"{at}: {move['move']} to {moved.text()[:40]}"
                assert (offset is None) == (move.get("offset") is None), f"{at}: {move['move']}"
                if offset is not None:
                    assert near(offset, floats(move["offset"]), 1e-12, max(rho, *map(abs, p))), f"{at}: a move's offset"
                before = move["text"]
                moves += 1
            dived = _native.SphereWorld(case["text"], rho)
            dived.dive(3)
            assert dived.n == world.n + 3, f"{at}: a dive"
    assert points > 100 and moves > 100
    for text in ("", "3 8 0", "3 9 0 0", "3 1 1 1", "ico 3 0 4 2 1 1 1", "disc 3 8 0 0"):
        try:
            _native.SphereWorld(text, 1.0)
        except ValueError:
            continue
        raise AssertionError(f"a world was read from {text!r}")


def test_sphere_plans():
    """SphereWorld.plan() on the vectors' views over a planet, both layouts and motifs: the levels drawn, and what the
    shader is given, the level buffer's rows to the bit and the frame's rows"""
    vectors = sphere_texts("sphere_planet")
    names, pyramids = list(_native.SPHERE_ROWS), vectors["constants"]["pyramids"]
    most = _native.sphere_defines("cube", "sierpinski")["MAX_LEVELS"]
    plans, drawn = 0, 0
    for layout in ("cube", "ico"):
        for case in vectors[layout]:
            world = _native.SphereWorld(case["text"], floats([case["rho"]])[0])
            for want in case["plans"]:
                at = f"{layout} {case['text'][:40]}, {want['motif']}"
                camera = floats(want["camera"])
                pixel_angle, clip_end, handoff = floats([want["pixel_angle"], want["clip_end"], want["handoff"]])
                texel = floats([pyramids[want["pyramid"]]["finest_texel"]])[0]
                try:
                    plan = world.plan(want["motif"], camera, pixel_angle, clip_end, (texel, handoff))
                except ValueError:
                    assert "none" in want, f"{at}: no plan"
                    continue
                assert "none" not in want, f"{at}: a plan where the add-on had none"
                plans += 1
                assert plan.on_planet == want["on_planet"], at
                # (where more levels than a pixel walks had an edge in the view, the add-on left out the coarsest: the
                # engine's tests/sphere_sierpinski_plan.rs has what's drawn there)
                assert list(plan.levels) == want["levels"] or len(want["levels"]) == most, at
                assert near([plan.height], [world.height(camera)], 1e-15), f"{at}: its height"
                width = 4 * _native.sphere_defines(layout, want["motif"])["LEVEL_ROWS"]
                rows, heads = bytes(plan.level_rows()), bytes.fromhex(want["level_heads"])
                shown = list(plan.levels)
                for i, level in enumerate(want["levels"]):
                    if level not in shown:
                        continue
                    at_level = 4 * width * shown.index(level)
                    row = struct.unpack(f"={width}I", rows[at_level:at_level + 4 * width])
                    rest = case["level_rows"][want["motif"]][f"{level} {int(level >= want['fine_from'])}"]
                    assert row[:4] == struct.unpack(">4I", heads[16 * i:16 * i + 16]), f"{at}: level {level}'s first row"
                    assert row[4:] == struct.unpack(f">{width - 4}I", bytes.fromhex(rest)), f"{at}: level {level}'s rows"
                    drawn += 1
                frame = array.array("f", bytes(plan.rows(camera, (0.1, 0.2), [[k, 1, 2, 3] for k in range(5)],
                                                         (0.0, 0.6, 0.8), (640, 360, 320, 180), False)))
                assert len(frame) == 4 * len(names) and len(bytes(plan.fold())) == 64, at
                at_row = 4 * names.index("uCamera")
                assert near(frame[at_row:at_row + 3], camera, 1e-6), f"{at}: the camera's row"
    assert plans > 400 and drawn > 1000


def laid_mesh(mesh):
    """A mesh as SurfaceMap gives them, as arrays, once it's sound: every number there, each face's corners among its
    vertices and each corner's edge the one from it to the face's next"""
    count, *packed = mesh
    places, corners, starts, edges, corner_edges = (array.array(kind, bytes(a)) for kind, a in zip("fiiii", packed))
    assert count > 0 and len(places) == 3 * count and all(abs(x) < float("inf") for x in places)
    assert len(corners) == len(corner_edges) and starts[0] == 0
    ends = list(starts[1:]) + [len(corners)]
    for start, end in zip(starts, ends):
        assert end - start >= 3
        for k in range(start, end):
            pair = {corners[k], corners[k + 1] if k + 1 < end else corners[start]}
            assert set(edges[2 * corner_edges[k]:2 * corner_edges[k] + 2]) == pair and max(pair) < count
    return places, corners, starts


BOX = ([[x, y, z] for z in (-1.0, 1.0) for y in (-1.0, 1.0) for x in (-1.0, 1.0)],
       [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]])
FRAME = [{"on": "vertex", "polygon": [[-0.05, -0.05], [0.05, -0.05], [0.05, 0.05], [-0.05, 0.05]], "axes": "xy",
          "low": 0.0, "high": 0.4},
         {"on": "edge", "polygon": [[0.0, 0.3], [1.0, 0.3], [1.0, 0.4], [0.0, 0.4]], "axes": "xz", "low": -0.05,
          "high": 0.05}]


def box_map(chart="bilinear"):
    """A box's cells map as the add-on hands one over (its map_data.py): a frame's two bars in each cell"""
    side = [{"uv": uv, "paint": "gold"} for uv in ([0.0, 0.0, 1.0, 0.0, 0.9, 0.1, 0.1, 0.1],
                                                   [0.1, 0.1, 0.1, 0.9, 0.0, 1.0, 0.0, 0.0])]
    return {"mesh": {"chart": chart, "corners": BOX[1], "positions": sum(BOX[0], [])},
            "world": {"text": "0 0 4 0 0", "rho": 1.0, "k": 2},
            "motif": {"outline": 0.2, "strips": [], "pieces": side}}


def refused(call, *args):
    """That a call with these is refused with a ValueError"""
    try:
        call(*args)
    except ValueError:
        return True
    return False


# How 3D frames are drawn, as the add-on's parts.py asks for them with the drone 0.05 map units up: the levels from 0
# on (ten of them, three turns of colors), its own defaults, but giant levels from one height a cell
FRAMES_LOOK = ((0, 10, 3), (11.0, 32.0, 3.0, 32.0, 1.0, 1.25), (4.0, 8.0))


def frames_changes(answer):
    """A tick's changes to a map's 3D frames, sound: each written level's points, frames and what they are, how many of
    them show, and the giant ones' meshes. The levels written, the giant ones, and how many points show"""
    _freed, written, shown, _places, giants, giant_places = answer
    counts, showing = {}, 0
    for level, *packed in written:
        positions, frames, refs = (array.array(kind, bytes(a)) for kind, a in zip("ffi", packed))
        counts[level] = len(refs)
        assert len(refs) > 0 and len(positions) == 3 * len(refs) and len(frames) == 16 * len(refs), level
    for level, moved, on in shown:
        assert len(bytes(on)) == counts[level] and (moved is None or len(bytes(moved)) == 12 * counts[level]), level
        showing += sum(bytes(on))
    for level, turn, mesh in giants:
        assert turn == level % 3
        laid_mesh(mesh)
    assert [level for level, *_ in giant_places] == [level for level, *_ in giants]
    return set(counts), {level for level, *_ in giants}, showing


def test_surface_map():
    """SurfaceMap, a box's cells map flown as the add-on flies one: a start's meshes sound and their colors looked up, a
    tick standing still that changes nothing, a dive's loop and a climb's back, the way down to the surface and a move
    across it, its 3D frames, and what it refuses"""
    text = "0 0 4 0 0"
    flown = _native.SurfaceMap(json.dumps(box_map()))
    look = (960.0, 0.05, 0.2, 12.0, 1.5, [1.5, 3.0])

    def tick(height, first):
        return flown.tick(text, (1.0, 1.0, height), 1e5 * height, 1.25, 4.0, look, 0.0, first, False, 60.0)

    surface, (_middle, scale), (written, _recolored, freed, places, tint, pushed) = tick(0.05, True)
    laid_mesh(surface)
    assert scale > 0.0 and len(places) > 5 and not freed and (tint is None or len(tint) == 3)
    assert sorted(d for d, *_ in written) == sorted(d for d, *_ in places) == sorted(pushed)
    table = array.array("f", [k / 256 for k in range(4 * 64)])
    for d, _shown, mesh in written:
        laid_mesh(mesh)
        colors = array.array("f", bytes(flown.colors(d, table)))
        assert len(colors) == 4 * mesh[0] and set(colors) <= set(table)
    assert len(bytes(flown.colors(None, table))) == 16 * surface[0] and flown.colors(99, table) is None
    assert refused(flown.colors, pushed[0], array.array("f", [])), "a table of no colors was taken"
    # (nothing, a byte off a float's boundary, as some builds of Python place an empty array.array)
    nothing = memoryview(bytearray(12))[1:9].cast("f")[:0]
    assert refused(flown.colors, pushed[0], nothing), "a table of no colors was taken"
    still = tick(0.05, False)
    assert still[0] is None and not still[2][0] and not still[2][2], "a tick standing still wrote something"
    assert flown.counts()[1:] == (0, 0, 0)
    # Lens clip pushed out, its start 40 heights off: the levels too fine to show from there on go, the others stay
    flown.set_near(2.0)
    _wrote, _recolored, freed, stay, *_ = tick(0.05, False)[2]
    assert len(freed) > 3 and max(d for d, *_ in stay) < min(freed), (freed, stay)
    assert sorted([*freed, *(d for d, *_ in stay)]) == sorted(d for d, *_ in places)
    flown.set_near(0.0)
    assert sorted(d for d, *_ in tick(0.05, False)[2][3]) == sorted(d for d, *_ in places)

    assert near(flown.way_down(text, (1.0, 1.0, 0.5)), (0.0, 0.0, -0.5), 1e-12)
    assert near(flown.crossing(text, (1.0, 1.0, 0.5), (1.0, 1.0, -0.25)), (0.5, -0.25), 1e-12)
    assert flown.crossing(text, (1.0, 1.0, 0.5), (1.0, 1.0, 0.25)) is None
    deep = flown.dived(text, 30)
    assert deep.split()[0] == "30" and flown.climbed(deep, 30, (0.0, 0.0, 0.5)) == (text, [0.0, 0.0, 0.0])
    assert flown.recentered(text, (0.0, 0.0, 0.5)) is None

    flown.set_frames(json.dumps(FRAME))
    ask = (FRAMES_LOOK, 0.5, None, None, 0.0)
    drawn, giant, showing = frames_changes(flown.frames_tick(text, (1.0, 1.0, 0.05), *ask, False, False, 60.0))
    assert len(drawn) > 3 and len(giant) > 2 and max(giant) + 1 == min(drawn) and showing > 100, (drawn, giant, showing)
    colors = flown.giant_colors(min(giant), array.array("f", [0.5] * 4 * len(FRAME)))
    assert set(array.array("f", bytes(colors))) == {0.5}
    again = flown.frames_tick(text, (1.0, 1.0, 0.05), *ask, True, False, 60.0)
    assert not any(again), "standing still changed the frames"
    # A dive's loop: the same frames, four times as big from the same anchor
    ask = (FRAMES_LOOK, 2.0, None, None, 0.0)
    looped = flown.frames_tick(flown.dived(text, 2), (4.0, 4.0, 0.2), *ask, True, False, 60.0)
    assert not looped[0] and not looped[1] and not looped[4], "a loop built frames again"
    assert {(level, *at, scale) for level, at, scale in looped[3]} == {(level, 0.0, 0.0, 0.0, 4.0) for level in drawn}
    assert {(level, scale) for level, _at, scale in looped[5]} == {(level, 4.0) for level in giant}

    assert refused(_native.SurfaceMap, "{}") and refused(_native.SurfaceMap, "not a map")
    torn = json.loads(json.dumps(box_map()))
    torn["mesh"]["corners"][0][0] = 99
    assert refused(_native.SurfaceMap, json.dumps(torn)), "a face with no such corner was taken"
    # A map's file: the same map with what the engine worked out written out
    whole = json.loads(_native.surface_map_file(json.dumps(box_map())))
    over = (1.0, 1.0, 0.5)
    assert len(json.dumps(whole)) > len(json.dumps(box_map()))
    assert _native.SurfaceMap(json.dumps(whole)).way_down(text, over) == flown.way_down(text, over)


def test_surface_points():
    """surface_points() and surface_fitted(), a box's: its own corners flat; on the smooth surface, each corner drawn in
    alike; and fitted, the smooth surface through the corners it was given"""
    places, corners = array.array("d", sum(BOX[0], [])), array.array("q", sum(BOX[1], []))
    sides = array.array("q", [4] * 6)
    points = lambda at, chart: array.array("d", bytes(_native.surface_points(at, corners, sides, chart)))
    assert points(places, "bilinear") == places
    smooth = points(places, "catmull_clark")
    size = abs(smooth[0])
    assert 0.3 < size < 0.8 and near(smooth, [size * x for x in places], 1e-12), size
    fitted, miss, rounds = _native.surface_fitted(places, corners, sides)
    assert miss < 1e-6 and rounds > 0
    assert near(points(array.array("d", bytes(fitted)), "catmull_clark"), places, 1e-6)
    assert refused(_native.surface_points, places, corners[:-1], sides, "bilinear"), "a corner short of its faces"


def test_larger_faces():
    """A five-sided prism, its ends' faces whole: flown in a four-sided tile at each corner of every face, each colored
    by the face it's of, its vertices still the ones its world and surface_points() name; a box's faces as they are"""
    ring = [(math.cos(k * math.tau / 5), math.sin(k * math.tau / 5)) for k in range(5)]
    places = array.array("d", [x for z in (-1.0, 1.0) for a, b in ring for x in (a, b, z)])
    faces = [[k, (k + 1) % 5, 5 + (k + 1) % 5, 5 + k] for k in range(5)] + [[4, 3, 2, 1, 0], [5, 6, 7, 8, 9]]
    prism = box_map()
    prism["mesh"].update(corners=faces, positions=list(places))
    prism["world"]["text"] = "0 0 7 0 0"
    whole = json.loads(_native.surface_map_file(json.dumps(prism)))["mesh"]
    assert whole["from"] == [f for f, face in enumerate(faces) for _ in face]
    assert len(whole["corners"]) == 30 and {len(face) for face in whole["corners"]} == {4}
    assert near(whole["positions"][:30], places, 1e-7)
    assert "from" not in json.loads(_native.surface_map_file(json.dumps(box_map())))["mesh"]
    flown = _native.SurfaceMap(json.dumps(prism))
    look = (960.0, 0.05, 0.2, 12.0, 1.5, [1.5, 3.0])
    surface = flown.tick("0 0 7 0 0", (0.0, 0.0, 0.5), 1e5, 5.0, 4.0, look, 0.0, True, False, 60.0)[0]
    colors = array.array("f", bytes(flown.colors(None, array.array("f", [f / 8 for f in range(7) for _ in range(4)]))))
    assert len(colors) == 4 * surface[0] and 6 / 8 in colors and max(colors) == 6 / 8

    args = (array.array("q", sum(faces, [])), array.array("q", map(len, faces)))
    fitted, miss, _rounds = _native.surface_fitted(places, *args)
    fitted = array.array("d", bytes(fitted))
    on = array.array("d", bytes(_native.surface_points(fitted, *args, "stam_loop")))
    assert miss < 1e-6 and len(on) == len(places) and near(on, places, 1e-6)


def test_sphere_frames():
    """SphereFrames, the 3D frames of a sphere map flown as the add-on flies them, both layouts: a start's levels and
    giant levels sound, and nothing changed where nothing moved"""
    for name in ("sphere_world", "sphere_ico"):
        text = next(case["text"] for case in sphere_texts(name)["worlds"] if 4 < case["n"] < 40)
        world, frames = _native.SphereWorld(text, 1.0), _native.SphereFrames(json.dumps(FRAME), True)
        camera = [0.05 * x for x in world.normal()]
        ask = (world, camera, camera, ((3, 10, 3), *FRAMES_LOOK[1:]), 0.5, None, None, 0.0)
        drawn, giant, showing = frames_changes(frames.tick(*ask, False, False, 60.0))
        assert len(drawn) > 3 and len(giant) > 2 and showing > 50, (name, drawn, giant, showing)
        assert not any(frames.tick(*ask, True, False, 60.0)), f"{name}: standing still changed the frames"
        assert bytes(frames.giant_colors(min(giant), array.array("f", [0.25] * 4 * len(FRAME)))), name


def test_mandelbrot():
    """A Mandelbrot floor's place and orbit as the add-on uses them: kept as text, every point's c the same through a
    loop, the orbit's values those of plain iterations, the camera's offset from it, the skip-ahead tables, and what's
    refused"""
    Place, Orbit = _native.MandelbrotPlace, _native.MandelbrotOrbit
    exact = lambda text: tuple(int(x, 16) / 2 ** int(text.split()[2]) for x in text.split()[:2])
    place = Place.made((-0.5, 0.125), 0.05, (1.0, -2.0))
    texts = place.texts()
    assert texts[0] == f"{-2 ** 84:#x} {2 ** 82:#x} 85" and texts[1:] == ((1.0, -2.0), "0.8 -4"), texts
    assert Place(*texts).texts() == texts and place.units() == 0.05
    assert exact(place.c_at((3.0, -2.0))) == (-0.4, 0.125)
    looped = place
    for turn in range(40):
        looped = looped.looped(8.0, (3.0, 1.0))
    assert near([looped.log2_units()], [place.log2_units() - 120.0], 1e-12) and looped.texts()[1] == (3.0, 1.0)
    assert near(exact(looped.c_at((3.0, 1.0))), exact(place.c_at((3.0, 1.0))), 1e-15)
    assert looped.units_scaled(2.0, -124) == place.units_scaled(2.0, -4) == 1.6

    orbit, below = Orbit(), (1.0, -2.0)
    assert orbit.length == 0 and not orbit.values(4) and orbit.offset(place, below, 0) is None
    assert orbit.skip_tables(1.0) is None
    assert orbit.update(place, below, 0.05, 100), "no first orbit"
    values, z = array.array("f", bytes(orbit.values(16))), 0j
    assert len(values) == 2 * 16 * -(-orbit.length // 16) and orbit.length == 101
    for k in range(orbit.length):
        assert near(values[2 * k:2 * k + 2], (z.real, z.imag), 1e-6), k
        z = z * z + complex(-0.5, 0.125)
    assert near(orbit.offset(place, (1.0, 0.0), -4), (0.0, 1.6), 1e-12)
    ab, log_r, rows, count, span, levels, widest = orbit.skip_tables(0.01)
    assert (count, span, levels, rows) == (99, 256, 7, 1) and len(ab) == 4 * len(log_r) == 16 * 1024 and widest < 0.0
    for _frame in range(20):
        orbit.update(place, below, 0.05, 150)
    assert orbit.length == 151, "more iterations wanted, and not given in 20 frames"

    # With a reach, the tables come by themselves: with the first orbit, then made ahead for another scale
    assert orbit.tables() is None, "tables nobody asked for"
    ahead = Orbit()
    assert ahead.update(place, below, 0.05, 100, 80.0)
    c_max, ab, log_r, count, span, levels, widest = ahead.tables()
    assert (c_max, count, span, levels) == (4.0, 99, 256, 7) and ahead.tables() is None
    assert (ab, log_r, widest) == tuple(ahead.skip_tables(4.0)[k] for k in (0, 1, 6))
    for _frame in range(2000):
        ahead.update(place, below, 0.01, 100, 80.0)
        tables = ahead.tables()
        if tables is not None:
            break
        time.sleep(0.005)
    assert tables is not None and tables[0] == 0.8 and tables[1] == ahead.skip_tables(0.8)[0]

    for bad in (("", (0.0, 0.0), "0.5 1"), ("0x1 0x1", (0.0, 0.0), "0.5 1"), ("0x1 --1 3", (0.0, 0.0), "0.5 1"),
                ("0x1 0x1 -3", (0.0, 0.0), "0.5 1"), ("0x1 0x1 999999999999", (0.0, 0.0), "0.5 1"),
                ("0x1 0x1 9", (0.0, float("nan")), "0.5 1"), ("0x1 0x1 9", (0.0, 0.0), "0.5"),
                ("0x1 0x1 9", (0.0, 0.0), "-0.5 1"), ("0x1 0x1 9", (0.0, 0.0), "0.5 999999999999")):
        assert refused(Place, *bad), f"{bad} was taken"
    assert refused(place.looped, 0.0, below) and refused(place.looped, float("inf"), below)
    assert refused(orbit.update, place, below, 0.0, 100) and refused(orbit.update, place, below, 0.05, 100, 0.0)
    assert refused(orbit.values, 0)


def test_copies_map():
    """A solid fractal for the add-on (CopiesMap): the Sierpinski of a file as the add-on had it until 24 December 2026,
    its place written out as a map's file and read again, loops and recenters undone, what's near and in the way, and
    what's picked to be drawn, now or on a worker"""
    text = (ROOT / "vectors" / "maps" / "sierpinski.fractal.json").read_text()
    world = _native.CopiesMap(text)
    start = world.start
    assert world.endless
    (shape, defines, colors, shades, pixels, factor), = world.looks()
    assert (shape, defines, len(colors), len(shades), pixels, factor) == ("tetra", "#define KEPT 0xf\n", 4, 4, 6.0, 2)
    file = json.loads(world.file(start))
    assert file["kind"] == "copies" and set(file) >= {"rules", "center", "unit", "camera", "sky", "scene", "rig"}
    again = _native.CopiesMap(json.dumps(file))
    near = lambda a, b, off: all(abs(x - y) <= off for x, y in zip(a, b))
    off, by = world.finds(start, again.start)
    assert by == 1.0 and near(off, (0.0, 0.0, 0.0), 1.0e-9)

    # The nearest wall, and a move and a ray that meet it, from the file's camera
    eye = tuple(file["camera"])
    distance, way = world.measure(start, eye, 1.0e-6)
    along = lambda t: tuple(x + t * w for x, w in zip(eye, way))
    before, after = world.crossing(start, eye, along(1.5 * distance), 1.0e-6)
    assert abs(before - distance) < 0.01 * distance and abs(before + after - 1.5 * distance) < 1.0e-9 * distance
    assert world.crossing(start, eye, along(0.5 * distance), 1.0e-6) is None
    assert abs(world.seen(start, eye, way, 1.0e-3, 100.0 * distance) - distance) < 0.01 * distance

    # The origin moved to the drone, then 20 loops down and back: all about it as it was
    here = world.moved(start, eye)
    assert abs(world.measure(here, (0.0, 0.0, 0.0), 1.0e-6)[0] - distance) < 1.0e-5
    state = here
    for _ in range(20):
        state = world.scaled(state, 8.0, (0.0, 0.0, 0.0))
    assert world.finds(state, here)[1] == 2.0 ** 60
    for _ in range(20):
        state = world.scaled(state, 0.125, (0.0, 0.0, 0.0))
    off, by = world.finds(state, start)
    assert by == 1.0 and near(off, [-x for x in eye], 1.0e-9)

    # What's drawn: each piece sixteen float32, the nearest first, none nearer than the wall is
    asked = (here, (0.0, 0.0, 0.0), 2000.0, 2.0e-3, 0.5, 0.02)
    (numbers,), slack, thin, nearest = world.pick(*asked)
    pieces = array.array("f", bytes(numbers))
    assert len(pieces) % 16 == 0 and len(pieces) > 1000 * 16 and slack > 0.0 and thin == 2.0e-3
    assert abs(nearest - distance) < 0.05 * distance
    far = [math.dist(pieces[i + 12:i + 15], (0.0, 0.0, 0.0)) for i in range(0, len(pieces), 16)]
    assert far == sorted(far) and 0.02 * far[0] > 0.5 * distance
    assert world.finished() == [] and world.pick_later(7, *asked)
    done, until = [], time.monotonic() + 30.0
    while not done and time.monotonic() < until:
        done = world.finished()
        time.sleep(0.001)
    assert not world.picking(7)
    (number, ((picked,), *rest)), = done
    assert number == 7 and bytes(picked) == bytes(numbers) and rest == [slack, thin, nearest]

    trees = {"rules": {"kinds": {"tree": {"solids": [{"from": [0, 0, 0], "to": [0, 0, 1], "radii": [0.1, 0.1]}]}},
                       "home": "tree", "endless": False, "seed": 1}, "center": ["0", "0", "0"], "unit": 1.0}
    for refused, says in (("{", "EOF"), ("{}", "no rules"), (json.dumps(trees), "only the game draws")):
        try:
            _native.CopiesMap(refused)
        except ValueError as error:
            assert says in str(error), error
        else:
            raise AssertionError(f"taken: {refused}")
    # What the exporters ask before they write one (copies_problem()): with solids too, the game's rules in its words
    assert _native.copies_problem(text) is None and _native.copies_problem(json.dumps(trees)) is None
    kind = trees["rules"]["kinds"]["tree"]
    copy = {"id": "t 1", "kind": "tree", "position": [0, 0, 1], "turn": [1, 0, 0, 0], "scale": 0.5}
    for copies, says in (([copy], None), ([{**copy, "scale": 1.44}], "copy \"t 1\": comes back to tree at"),
                         ([copy, copy], 'two copies with the id "t 1"'),
                         ([{**copy, "id": str(i)} for i in range(1025)], "1025 copies, more than 1024")):
        kind["copies"] = copies
        said = _native.copies_problem(json.dumps(trees))
        assert said is None if says is None else says in str(said), said
    for wrong in (lambda: world.scaled(start, 3.0, eye), lambda: world.measure("{}", eye, 1.0e-6),
                  lambda: world.measure(start, (math.nan, 0.0, 0.0), 1.0e-6),
                  lambda: world.pick(start, eye, 0.0, 1.0e-3, 0.5, 1.0)):
        try:
            wrong()
        except ValueError:
            pass
        else:
            raise AssertionError("a number that's none was taken")


def test_planet_tiles():
    """PlanetTiles: the tiles a view needs, coarse first and finer from nearer (the vectors' views are held to the tile by
    crates/engine/tests/sphere_planet.rs); and the atlas's slots: a second frame of the same view needs nothing more, and
    one with no room for all it needs keeps what's in view"""
    world = _native.SphereWorld("0 1 0 0", 1.0)
    # The globe from 3 radii off, straight down (x) and past it, in a 600 pixel window
    tiles = _native.PlanetTiles(256, 2, 1, 6, 16)
    down, size = [[0.0, 0.5, 0.0], [0.0, 0.0, 0.5], [-1.0, 0.0, 0.0]], (2 / 600, 2 / 600)
    view = tiles.view(world, (3.0, 0.0, 0.0), down, size, 0.5)
    assert view and view == sorted(view, key=lambda tile: tile[0]) and len(view) == len(set(view))
    assert all(0 <= row < 1 << level and 0 <= column < 2 << level for level, row, column in view), view
    nearer = tiles.view(world, (0.5, 0.0, 0.0), down, size, 0.5)
    assert max(nearer)[0] > max(view)[0], "nearer, finer tiles"
    assert tiles.view(world, (3.0, 0.0, 0.0), [down[0], down[1], [1.0, 0.0, 0.0]], size, 0.5) == [], "the sky"
    tiles = _native.PlanetTiles(512, 2, 1, 4, 4)
    first = [(0, 0, 0), (0, 0, 1), (1, 0, 0), (1, 1, 3)]
    assert tiles.needed(first) == first
    placed = tiles.place(first, first)
    assert [t for t, _slot in placed] == first and len({slot for _t, slot in placed}) == 4 and tiles.loads == 4
    pages = tiles.pages()
    assert len(array.array("f", bytes(pages))) == 4 * tiles.page * tiles.page * 4 and tiles.pages() is None
    assert tiles.needed(first) == []
    # Sixteen slots: the coarsest level's two are never given up, nor what's in view
    more = [(3, row, column) for row in range(4) for column in range(5)]
    view = first[:2] + more
    needed = tiles.needed(view)
    assert needed == more
    placed = tiles.place(needed, view)
    assert len(placed) == 14 and tiles.needed(view) == more[14:]


def test_sphere_defines():
    """sphere_defines(): each shader's numbers, by the names its source has them by"""
    for layout in ("cube", "ico"):
        for motif in ("sierpinski", "stars"):
            defines = _native.sphere_defines(layout, motif)
            assert defines["MAX_LEVELS"] >= 16 and len(defines["SERIES_TABLE"]) > 10, f"{layout} {motif}"
            assert ("ICO_VERTICES" in defines) == (layout == "ico" and motif == "stars"), f"{layout} {motif}"
        for bad in (("disc", "stars"), (layout, "dots")):
            try:
                _native.sphere_defines(*bad)
            except ValueError:
                continue
            raise AssertionError(f"numbers for a {bad} shader")


# An 8 x 8 JPEG, all of it (198, 101, 50)
JPEG = base64.b64decode(
    "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDABALDA4MChAODQ4SERATGCgaGBYWGDEjJR0oOjM9PDkzODdASFxOQERXRTc4UG1RV19iZ2hnPk1xeXBk"
    "eFxlZ2P/2wBDARESEhgVGC8aGi9jQjhCY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2NjY2P/wAARCAAIAAgD"
    "ASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAL/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFAEBAAAAAAAAAAAAAAAAAAAABf/EABQRAQAA"
    "AAAAAAAAAAAAAAAAAAD/2gAMAwEAAhEDEQA/AJAFmX//2Q==")
EQUATOR = 6378137.0             # WGS84's radius there
EARTH = 6371008.8               # the add-on's sphere's


def write_earth(folder, fine_photo=None):
    """A made-up tileset at latitude 0, longitude 0 (ECEF's x axis): a square 4 km across, level, 100 m up, whose finer
    tile, 2 km across, is 120 m up; both textured (fine_photo: another image for the finer one). The path of its
    tileset.json."""
    def tile(name, half, height, error, photo=JPEG):
        # A glTF is y-up: its (x, y, z) is the tile's (x, -z, y)
        corners = [(0.0, z, -y) for y, z in ((-half, -half), (half, -half), (half, half), (-half, half))]
        parts = [struct.pack("<12f", *(x for corner in corners for x in corner)),
                 struct.pack("<8f", 0, 1, 1, 1, 1, 0, 0, 0), struct.pack("<6H", 0, 1, 2, 0, 2, 3), photo]
        views, binary = [], b""
        for part in parts:
            views.append({"buffer": 0, "byteOffset": len(binary), "byteLength": len(part)})
            binary += part + b"\0" * (-len(part) % 4)
        text = json.dumps({
            "asset": {"version": "2.0", "copyright": "Nobody; Someone"}, "scenes": [{"nodes": [0]}],
            "nodes": [{"mesh": 0, "translation": [EQUATOR + height, 0.0, 0.0]}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "indices": 2, "material": 0}]}],
            "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
            "textures": [{"source": 0}], "images": [{"bufferView": 3, "mimeType": "image/jpeg"}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3"},
                          {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2"},
                          {"bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR"}],
            "bufferViews": views, "buffers": [{"byteLength": len(binary)}]}).encode()
        text += b" " * (-len(text) % 4)
        (folder / name).write_bytes(
            struct.pack("<4sIIII", b"glTF", 2, 28 + len(text) + len(binary), len(text), 0x4E4F534A) + text
            + struct.pack("<II", len(binary), 0x004E4942) + binary)
        return {"boundingVolume": {"box": [EQUATOR + height, 0, 0, 5, 0, 0, 0, half, 0, 0, 0, half]},
                "geometricError": error, "refine": "REPLACE", "content": {"uri": name}}
    root = tile("coarse.glb", 2000.0, 100.0, 50.0)
    root["children"] = [tile("fine.glb", 1000.0, 120.0, 0.0, fine_photo or JPEG)]
    path = folder / "tileset.json"
    path.write_text(json.dumps({"asset": {"version": "1.0"}, "geometricError": 1000.0, "root": root}))
    return str(path)


def test_earth():
    """EarthTiles and EarthGround: a made-up tileset streamed for two views, the near one (the drone's) down to the finer
    tile, on the add-on's sphere (the ground's heights over the ellipsoid kept over its RADIUS); the ground measured under
    the drone, and the floor that holds it off"""
    with tempfile.TemporaryDirectory() as folder:
        tiles = _native.EarthTiles(write_earth(pathlib.Path(folder)))
        made = {}
        down, half = (-1.0, 0.0, 0.0), 0.5 ** 0.5
        # 45 degrees to each side, as planes n.x + d >= 0 inside
        planes = array.array("d", [-half, half, 0, 0, -half, -half, 0, 0, -half, 0, half, 0, -half, 0, -half, 0])
        views = {"near": ((EARTH + 620.0, 7.0, 3.0), True, 500.0), "far": ((EARTH + 9000.0, 7.0, 3.0), False, 0.0)}
        deadline = time.monotonic() + 20.0
        assert tiles.shown("near") is None
        while not (len(made) == 2 and all((tiles.shown(name) or (0, 0, False))[2] for name in views)
                   and tiles.shown("near")[0] != tiles.shown("far")[0]):
            assert time.monotonic() < deadline, f"never in: {tiles.info()} {tiles.trouble(False)}"
            tiles.take_results(1.0, lambda index, center, parts: made.update({index: (center, parts)}))
            for name, (camera, drone, around) in views.items():
                tiles.select(name, camera, down, planes, 500.0, 16.0, drone, around, False)
            time.sleep(0.03)
        assert tiles.dropped() == [] and tiles.trouble(False) is None and tiles.attribution("near") == "Nobody; Someone"
        (fine,), (coarse,) = tiles.shown("near")[0], tiles.shown("far")[0]
        for index, height, half_width in ((fine, 120.0, 1000.0), (coarse, 100.0, 2000.0)):
            center, [(positions, uv, triangles, (pixels, width, rows))] = made[index]
            corners = array.array("f", bytes(positions))
            assert near((center[0], abs(max(corners[1::3]))), (EARTH + height, half_width), 2e-3), (center, corners)
            assert list(array.array("f", bytes(uv))) == [0, 1, 1, 1, 1, 0, 0, 0]
            assert sorted(array.array("I", bytes(triangles))) == [0, 0, 1, 2, 2, 3]
            color = array.array("f", bytes(pixels))
            assert (width, rows, len(color)) == (8, 8, 256)
            assert all(abs(c - w / 255) < 0.02 for c, w in zip(color, (198, 101, 50, 255) * 64)), list(color[:4])
        # (the flat tile over the round Earth: 5 cm off its height a kilometer out, none in its middle)
        ground = _native.EarthGround()
        ground.set(-430.0, 0.0, 5.5)
        point = views["near"][0]
        assert abs(ground.height(tiles, point) - 500.0) < 0.01 and ground.height(tiles, (EARTH, 9e4, 0.0)) is None
        assert ground.measured() is None and abs(ground.distance(tiles, point) - 500.0) < 0.01
        assert abs(ground.measured() - 500.0) < 0.01
        ground.follow_base(tiles, point)
        assert abs(ground.base_height(point) - 1050.0) < 0.01
        # With a valley to look for, the level is the lowest ground round it
        valley = _native.EarthGround()
        valley.set(-430.0, 0.5, 5.5)
        valley.follow_base(tiles, point)
        assert abs(valley.base_height(point) - 500.0) < 0.1
        hit = tiles.step_meets_ground(point, (EARTH - 380.0, 7.0, 3.0))
        assert abs(hit - 500.0) < 0.01 and tiles.step_meets_ground(point, (EARTH + 130.0, 7.0, 3.0)) is None
        low = (EARTH + 121.0, 7.0, 3.0)
        assert abs(ground.floor_of(low) - 5.5) < 1e-9 and abs(ground.least(low) - 5.5) < 1e-9
        move = ground.floor_move(tiles, low)
        assert abs(move[0] - 4.5) < 0.01 and max(abs(move[1]), abs(move[2])) < 0.01, move
        assert ground.floor_move(tiles, point) is None
        # The far view the drone's: the ground is the coarse tile's
        for name, (camera, drone, around) in views.items():
            tiles.select(name, camera, down, planes, 500.0, 16.0, not drone, around, False)
        assert abs(_native.EarthGround().height(tiles, point) - 520.0) < 0.01
        lost = _native.EarthTiles(str(pathlib.Path(folder) / "none.json"))
        while lost.trouble(False) is None:
            assert time.monotonic() < deadline + 20.0
            lost.select("near", point, down, planes, 500.0, 16.0, True, 0.0, False)
            lost.take_results(1.0, print)
            time.sleep(0.01)
        assert "none.json" in lost.trouble(False) and lost.trouble(True) is None
        # A photo that isn't a JPEG: said, though the coarser tile shows
        png = _native.EarthTiles(write_earth(pathlib.Path(folder), b"\x89PNG\r\n\x1a\n"))
        while png.trouble(True) is None:
            assert time.monotonic() < deadline + 20.0
            png.select("near", point, down, planes, 500.0, 16.0, True, 500.0, False)
            png.take_results(1.0, lambda *tile: None)
            time.sleep(0.01)
        png.select("near", point, down, planes, 500.0, 16.0, True, 500.0, False)
        assert "PNG photos aren't supported" in png.trouble(True) and png.shown("near")[0], png.shown("near")


def test_drone():
    """The flight as Godot's host flies it (Scene, Drone: eternal_return_flight), from a map's export: its scene's
    settings make a flight, the throttle stick (its axis as the scene maps it) flies the drone off from rest, a frame's
    readouts follow the scene's own, two drones given the same frames end the same, and bad input is refused"""
    data = json.loads((ROOT / "vectors/flight/scene_monkey_smooth.json").read_text())
    scene = _native.Scene(json.dumps(data["scene"]), json.dumps(data["rig"]), json.dumps(data["configs"]), True)
    assert scene.error is None, scene.error
    throttle = int(data["scene"]["control_axes"]["throttle"])
    axes = [0.0] * 8
    # (3D mode, the throttle inverted: the stick pushed down flies forward)
    axes[throttle] = -1.0
    drones = [_native.Drone(scene, (0.0, 0.0, 10.0), 1.0) for _ in range(2)]
    start = drones[0].pose
    for _ in range(60):
        flown = [d.frame(scene, axes, {}, 1.0 / 60.0) for d in drones]
    assert flown[0][0] >= 1, flown
    poses = [d.pose for d in drones]
    assert poses[0] == poses[1], "the same frames flew two drones apart"
    moved = sum((a - b) ** 2 for a, b in zip(poses[0][0], start[0])) ** 0.5
    assert moved > 0.01, f"the throttle didn't fly the drone ({moved})"
    readouts = drones[0].readouts(scene, "2026-12-10 Thu 07:00:00")
    assert isinstance(readouts, str)
    # A setting changed live makes the flight again; a bad one is refused, as is a frame of no time's worth
    scene.set("control_settings", "auto_scale", "false")
    assert scene.error is None and json.loads(scene.settings)["control_settings"]["auto_scale"] is False
    for bad in (lambda: _native.Scene("{", "{}"), lambda: drones[0].frame(scene, axes, {}, -1.0),
                lambda: _native.Drone(scene, (0.0, 0.0, 0.0), 0.0)):
        try:
            bad()
        except ValueError:
            pass
        else:
            raise AssertionError("bad input taken")


def test_drone_hold_limits():
    """A float32 host's hold on the scale's limits (Scene(..., hold_limits=True): Blender's): the scale control held
    down for a minute with the scene's loop off and nothing selected leaves the drone at min_scale; without the hold
    (Godot's, the default) it shrinks on far below it, on a surface map (whose loops are the host's) the same"""
    data = json.loads((ROOT / "vectors/flight/scene_monkey_smooth.json").read_text())
    data["scene"]["control_settings"]["loop"] = False
    min_scale = data["scene"]["control_settings"]["min_scale"]
    settings, rig = json.dumps(data["scene"]), json.dumps(data["rig"])

    def scaled_down(scene):
        drone = _native.Drone(scene, (0.0, 0.0, 10.0), 1.0)
        for _ in range(3600):
            drone.frame(scene, [], {"scale": -1.0}, 1.0 / 60.0)
        return drone.pose[3]

    held = _native.Scene(settings, rig, None, False, hold_limits=True)
    assert held.error is None and held.hold_limits, held.error
    scale = scaled_down(held)
    assert abs(scale / min_scale - 1.0) < 1e-9, f"held at min_scale {min_scale}: {scale}"
    free = _native.Scene(settings, rig)
    assert not free.hold_limits
    scale = scaled_down(free)
    assert scale < min_scale * 1e-20, f"unheld, it shrinks on: {scale}"
    scale = scaled_down(_native.Scene(settings, rig, None, True))
    assert scale < min_scale * 1e-20, f"a surface map's limits are the host's loops: {scale}"
    scale = scaled_down(_native.Scene(settings, rig, None, True, hold_limits=True))
    assert abs(scale / min_scale - 1.0) < 1e-9, f"a surface map's, held at min_scale {min_scale}: {scale}"


def test_drone_carried():
    """A drone carried with what it rides on (Drone.carry(), for a parented Blender drone): the pose and what's shown of
    it moved, turned and scaled, as is the way it flies; what each step's physics was given can be read back
    (Drone.flown), and with Scale Camera off the camera keeps its size in the world"""
    data = json.loads((ROOT / "vectors/flight/scene_monkey_smooth.json").read_text())
    data["scene"]["control_settings"].update(scale_camera=False, auto_scale=False, loop=False, wrap=False)
    scene = _native.Scene(json.dumps(data["scene"]), json.dumps(data["rig"]), json.dumps(data["configs"]), False)
    assert scene.error is None, scene.error
    axes = [0.0] * 8
    axes[int(data["scene"]["control_axes"]["throttle"])] = -1.0
    still, ridden = (_native.Drone(scene, (0.0, 0.0, 10.0), 1.0) for _ in range(2))
    assert still.flown is None
    for drone in (still, ridden):
        for _ in range(30):
            drone.frame(scene, axes, {}, 1.0 / 60.0)
    assert 0.0 < sum(v * v for v in ridden.shown_velocity()), "no velocity shown"
    commands, params, share = ridden.flown
    assert commands.thrust > 0.0 and share == 1.0 and params.air_density >= 0.0, ridden.flown

    def carried(p):
        """Twice the size, a quarter turn about Z, moved"""
        return (5.0 - 2.0 * p[1], -1.0 + 2.0 * p[0], 0.5 + 2.0 * p[2])

    ridden.carry((0.5 ** 0.5, 0.0, 0.0, 0.5 ** 0.5), 2.0, (5.0, -1.0, 0.5))
    for frames in range(2):
        for way in ("pose", "shown"):
            a, b = (d.pose if way == "pose" else d.shown() for d in (still, ridden))
            off = max(abs(x - y) for x, y in zip(carried(a[0]), b[0]))
            assert off < 1e-9 and abs(b[3] / a[3] - 2.0) < 1e-9, f"{way}, flown on {30 * frames}: {off} off"
        for drone in (still, ridden):
            for _ in range(30):
                drone.frame(scene, axes, {}, 1.0 / 60.0)
    def camera_size(drone):
        return float(json.loads(drone.state())["camera_scale"])

    size, camera = still.pose[3], camera_size(still)
    for _ in range(60):
        still.frame(scene, [], {"scale": 1.0}, 1.0 / 60.0)
    assert still.pose[3] > 1.1 * size, "the scale control didn't scale the drone"
    grown = still.pose[3] * camera_size(still) / (size * camera)
    assert abs(grown - 1.0) < 1e-9, f"the camera grew {grown} times with the drone"
    # (nothing selected: nothing to stop at, and setting it is nothing)
    still.surface_start = (1.0, 2.0, 3.0)
    assert still.surface_start is None
    for bad in (((0.0,) * 4, 1.0, (0.0,) * 3), ((1.0, 0.0, 0.0, 0.0), 0.0, (0.0,) * 3)):
        try:
            still.carry(*bad)
        except ValueError:
            pass
        else:
            raise AssertionError(f"a bad ride taken: {bad}")


if __name__ == "__main__":
    test_face_topology()
    print("engine: a mesh's faces as Blender takes them, fanned and not")
    test_sphere_worlds()
    print("engine: a sphere map's worlds match their vectors, both layouts")
    test_sphere_plans()
    print("engine: a sphere's floor plans over a planet match their vectors, to the bit")
    test_surface_map()
    print("engine: a surface map flown as the add-on flies it, its floor, its 3D frames, its loops")
    test_surface_points()
    test_larger_faces()
    print("engine: a mesh's points on its smooth surface, and that surface through them")
    test_sphere_frames()
    print("engine: a sphere map's 3D frames, both layouts")
    test_mandelbrot()
    print("engine: a Mandelbrot floor's place, its orbit and its skip-ahead tables")
    test_copies_map()
    print("engine: a solid fractal flown and picked to be drawn (CopiesMap)")
    test_planet_tiles()
    print("engine: a planet's tiles in view, and their places")
    test_sphere_defines()
    print("engine: the sphere shaders' numbers")
    test_earth()
    print("engine: an Earth's tiles streamed on the add-on's sphere, and the ground under its drone")
    test_features_vectors()
    print("engine: the flight features (Features.frame()) fly the golden vectors")
    test_drone()
    print("engine: the drone flies a map's scene as Godot's host flies it (Scene, Drone)")
    test_drone_hold_limits()
    print("engine: a float32 host's drone is held at the scale's limits without a loop (Scene(hold_limits=True))")
    test_drone_carried()
    print("engine: a drone rides along with what carries it (Drone.carry()), and says what its steps were given")

"""One start of a flight for Blender and the game: the same map, the same sticks, and what the pilot sees and how the
drone goes the same in both, in every flight mode. This is Blender's part; the game's is godot/tests/same_start.gd. Both
are held to one file of flights, vectors/starts/flights.json, which this writes. 1 min, no window:

    Blender -b --python-exit-code 1 --python tools/checks/same_start.py
    Blender -b --python-exit-code 1 --python tools/checks/same_start.py -- --write [out.json] [map.json ...]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>.) The maps
are the game's files (vectors/maps/, or those given): their settings and their drone are put into Blender, and the real
Fly operator flies them (hand_flown.py). Each is flown with nothing selected; those a few lines of Blender make again
(made()) with the map there and selected too, so that tidal lock and auto scale are held as well.

A flight is 2.3 s: hands off, all four sticks moved, let go, and Camera Tilt changed on the way; in three of the four
modes it starts with another Camera Tilt than the map's. What's held: where the camera drawn looks, the drone's velocity,
and on a map that's there its height and the drone's size as the readouts have them. Prints a SAME START line a map, then
SAME START PASS or FAIL."""
import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion

CHECKS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(CHECKS)))
FLIGHTS = os.path.join(REPO, "vectors", "starts", "flights.json")
MAPS = os.path.join(REPO, "vectors", "maps")
sys.path[:0] = [CHECKS, os.path.join(REPO, "tools")]
import curved_maps  # noqa: E402
import hand_flown  # noqa: E402

core_flight, mandelbrot, physics, sphere, surface, tiling = (
    hand_flown.module(name) for name in ("core_flight", "mandelbrot", "physics", "sphere", "surface", "tiling"))

# (a power of two: the frames' lengths add up exactly, and the core takes its steps in the same frames in both)
FPS = 64
MODES = ("ACRO", "ANGLE", "HORIZON", "3D")
# Camera Tilt at the start (rad; None: the map's own), as a pilot who set another has it: the view is the map's all the
# same, the drone turned under it
TILTS = {"ACRO": None, "ANGLE": 1.0, "HORIZON": 0.6, "3D": 0.0}
# The sticks from a frame on (throttle: the share of the most), and the frame Camera Tilt changes at, by how much (rad)
STICKS = ((0, {}), (20, {"throttle": 0.25, "yaw": -0.3, "pitch": 0.75, "roll": 0.25}), (70, {}))
FRAMES, TILTED_AT, TILTED_BY = 150, 110, -0.5
SEEN_EVERY = 25
# How far apart a flight may be from the file's: the way the camera looks (its axes' ends), the velocity (a share of the
# file's, or of 1 m/s), and the readouts' height and size (log10). Blender keeps the rig in float32
NEAR = {"view": 5e-6, "velocity": 5e-6, "readouts": 1e-6}


def fresh_scene():
    """An empty scene with the drone in it"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()
    scene = bpy.context.scene
    scene.render.fps, scene.render.fps_base = FPS, 1.0
    scene.frame_start, scene.frame_end = 1, 10000
    return scene


def quaternion(of):
    return Quaternion(of).normalized()


def settings_on(scene, groups):
    """A map's settings put on the scene; one the map was exported without stays the add-on's default, as in the game"""
    for name, values in groups.items():
        group = getattr(scene, name, None)
        if isinstance(values, dict) and group is not None:
            for prop, value in values.items():
                if prop in group.bl_rna.properties:
                    setattr(group, prop, value)


def drone_at(scene, place, rig, size):
    """The drone put where a map's file starts it: its camera at place, turned as the file's, the drone so big"""
    drone, camera = scene.drone_rig.drone, scene.drone_rig.camera
    bpy.context.view_layer.update()
    held = drone.matrix_world.inverted() @ camera.matrix_world
    seen = Matrix.LocRotScale(place, quaternion(rig["camera_rotation"]), (size,) * 3)
    drone.matrix_world = seen @ held.inverted()
    bpy.context.view_layer.update()


def made(path, data):
    """The map itself, made again in Blender as its file was, where the drone's camera was over it, and how high (map
    units); None for one that isn't made here"""
    name = os.path.basename(path).split(".")[0]
    if name in curved_maps.MAPS:
        # (the file's own place is told from the map's anchor, which the export put by the drone)
        shape, choices, place, _at = curved_maps.MAPS[name]
        shape()
        bpy.ops.er.tile_object(layout_kind="FACES", **choices)
        obj = bpy.context.active_object
        return obj, place, math.hypot(*surface.surface_vector(obj, place))
    if path.endswith(".sphere.json"):
        world = tiling._native.SphereWorld(data["world"], data["rho"])
        obj = bpy.data.objects.new("Sphere", None)
        bpy.context.scene.collection.objects.link(obj)
        obj["sphere"] = {"rho": data["rho"], "motif": data["motif"]}
        obj["sphere_state"] = world.text()
        bpy.context.view_layer.update()
        return obj, data["camera"], math.hypot(*sphere.surface_vector(obj, data["camera"]))
    if name == "mandelbrot":
        bpy.ops.mesh.primitive_plane_add(size=20000.0)
        obj = bpy.context.active_object
        center = complex(*(float(x) for x in data["center"]))
        mandelbrot.Mapping.write_new(obj, center, data["units"])
        bpy.context.scene[mandelbrot.SCENE_KEY] = obj.name
        return obj, data["camera"], data["camera"][2]
    return None


def axes_of(settings, mode, sticks):
    """The controller's raw axes for the sticks where they are, as the map's settings map them, all else at rest"""
    control, mapped = settings["control_settings"], settings["control_axes"]
    # (at rest at one end: a switch's, a trigger's, a throttle's that isn't centered)
    ends = [name for name in ("brake", "orbit", "click", "throttle") if not control.get(name + "_centered", False)]
    if mode == "3D":
        ends.remove("throttle")
    axes = [0.0] * 8
    for name, axis in mapped.items():
        if axis != "none":
            raw = sticks.get(name, 0.0)
            raw = 2.0 * raw - 1.0 if name in ends else raw
            # (+ 0.0: no -0.0 in the file)
            axes[int(axis)] = (-raw if control.get(name + "_invert", False) else raw) + 0.0
    return axes


def flown(path, mode, there):
    """A map's flight in a mode, with the map there and selected or nothing at all: the file's entry, or None for a map
    that isn't made here"""
    with open(path) as file:
        data = json.load(file)
    scene, name = fresh_scene(), os.path.basename(path).split(".")[0]
    settings_on(scene, data["scene"])
    settings = {("control_settings", "flight_mode"): mode}
    if not there:
        # (nothing to measure to: in the game the map's there all the same)
        settings.update({("control_settings", key): False for key in ("auto_scale", "tidal_lock")})
        place, size = data["camera"], data["rig"]["drone_scale"]
    else:
        found = made(path, data)
        if found is None:
            return None
        obj, place, height = found
        # (as big as the game's starts: ten of its meters over the ground. The map stays selected with nothing clicked)
        settings["control_settings", "auto_deselect"] = False
        size = height / 10.0
    for other in bpy.context.selected_objects:
        other.select_set(False)
    bpy.context.view_layer.objects.active = obj if there else None
    if there:
        obj.select_set(True)
    for (group, prop), value in settings.items():
        setattr(getattr(scene, group), prop, value)
    tilt = data["scene"]["drone_physics"]["camera_tilt"] if TILTS[mode] is None else TILTS[mode]
    scene.drone_physics.camera_tilt = tilt
    drone_at(scene, place, data["rig"], size)

    sticks = [[at, axes_of(data["scene"], mode, moved)] for at, moved in STICKS]
    now, seen = sticks[0][1], []
    hand_flown.controls.read_axes = lambda _controller: now
    hand_flown.fly(0)
    for frame in range(FRAMES):
        now = next(axes for at, axes in reversed(sticks) if at <= frame)
        if frame == TILTED_AT:
            scene.drone_physics.camera_tilt = tilt + TILTED_BY
        flying = hand_flown.operator.modal(bpy.context, hand_flown.TIMER)
        assert flying == {'PASS_THROUGH'}, f"{name}, {mode}: the flight stopped"
        hand_flown.clock += 1.0 / FPS
        scene.frame_set(scene.frame_current + 1)
        if (frame + 1) % SEEN_EVERY == 0:
            turn = scene.drone_rig.camera.matrix_world.to_3x3().normalized()
            state = json.loads(core_flight.current.drone.state())
            row = {"frame": frame + 1, "right": list(turn.col[0]), "ahead": list(-turn.col[2]),
                   "velocity": [float(x) for x in state["velocity"]]}
            if there:
                row["height"], row["size"] = (float(state["readings"][key]) for key in ("altitude", "scale"))
            seen.append({key: value if key == "frame" else rounded(value) for key, value in row.items()})
    hand_flown.land()
    physics.state = None
    return {"map": os.path.basename(path), "there": there, "mode": mode, "axes": sticks,
            "tilt": [[0, tilt], [TILTED_AT, tilt + TILTED_BY]],
            "settings": [[group, prop, value] for (group, prop), value in settings.items()], "seen": seen}


def rounded(value):
    return [round(x, 8) for x in value] if isinstance(value, list) else round(value, 8)


def apart(row, want):
    """How far a flight is from the file's at one of its frames, by kind"""
    def between(key):
        return math.dist(row[key], want[key])
    speed = max(1.0, math.hypot(*want["velocity"]))
    out = {"view": max(between("right"), between("ahead")), "velocity": between("velocity") / speed}
    if "height" in want:
        out["readouts"] = max(abs(row[key] - want[key]) for key in ("height", "size"))
    return out


def main():
    arguments = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    write = "--write" in arguments
    files = [argument for argument in arguments if argument != "--write"]
    out = files.pop(0) if files else FLIGHTS
    if write:
        # (r6c_configs' triangles aren't in the repo: the game can't open it)
        maps = files or [os.path.join(MAPS, name) for name in sorted(os.listdir(MAPS))
                         if name.endswith(".json") and not name.endswith(".scene.json")]
        wanted = [(path, there, mode, None) for path in maps for there in (False, True) for mode in MODES]
    else:
        with open(out) as file:
            wanted = [(os.path.join(MAPS, flight["map"]), flight["there"], flight["mode"], flight)
                      for flight in json.load(file)["flights"]]
    flights, worst = [], {}
    for path, there, mode, want in wanted:
        flight = flown(path, mode, there)
        if flight is None:
            continue
        flights.append(flight)
        if want is not None:
            line = worst.setdefault((flight["map"], there), {})
            for row, wants in zip(flight["seen"], want["seen"], strict=True):
                for kind, off in apart(row, wants).items():
                    line[kind] = max(line.get(kind, (0.0, "", 0)), (off, mode, wants["frame"]))
    if write:
        os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
        with open(out, "w") as file:
            rows = ",\n".join(json.dumps(flight, separators=(",", ":")) for flight in flights)
            file.write('{"fps": %d, "flights": [\n%s\n]}\n' % (FPS, rows))
        print(f"SAME START: {len(flights)} flights written to {out}")
        return
    passed = bool(worst)
    for (name, there), line in worst.items():
        ok = all(off <= NEAR[kind] for kind, (off, _mode, _frame) in line.items())
        passed = passed and ok
        said = ", ".join(f"{kind} {off:.1e} off ({mode}, frame {frame})" for kind, (off, mode, frame) in line.items())
        print(f"SAME START {'ok' if ok else 'WRONG'}: {name}{', the map there' if there else ''}: {said}")
    print(f"SAME START {'PASS' if passed else 'FAIL'}")
    if not passed:
        sys.exit(1)


main()

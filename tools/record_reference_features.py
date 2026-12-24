"""Record reference flights of the add-on's flight features (flight.py's FlightFeatures) as golden test vectors for the
core's features (crates/core/src/features.rs, spec/features.md).

Each scenario is flown headlessly through the add-on's own flight code by its flight harness (the add-on repo's
tools/flight_sim.py: the real ER_OT_Fly tick every 0.01 s, a virtual controller), with tools/features_probe.py logging
every tick. It drives the add-on from outside and contains none of its code. The drone stays at rest (no thrust, no
gravity), so what moves it is the features alone: the scale and zoom controls, lens clip, the loop and orbit, which
the core replays exactly, tick for tick; but for auto scale's, which needs flight (the thrust): the add-on's physics steps a frame at a time,
the core's a tick at a time, so a flight moved by the thrust is replayed along the add-on's own path ("moved").

The scene: the add-on's template (eternal_return.blend) with a cube to aim at, Keep Drone at Origin off; built once into
~/blender_tests/features_vectors/features.blend. A controller has eight axes, all mapped by default, so a scenario
that moves an unmapped control (zoom) takes another's axis in a copy of the scene. Run with the system Python, from the repo root:

    python3 tools/record_reference_features.py [vectors/features [scenario ...]]

Nothing is saved to the template. The add-on had that flight until it switched to the core's: ETERNAL_RETURN is a
checkout of it at f6fc22c, the last with it.
"""
import glob
import json
import os
import subprocess
import sys
import tempfile

BLENDER = "/Applications/Blender.app/Contents/MacOS/Blender"
ADDON = os.environ.get("ETERNAL_RETURN", os.path.expanduser("~/workspaces/eternal_tide_blender"))
# The user's template map in their cloud-synced Blender folder, found by pattern so the account name isn't written here
TEMPLATE = next(iter(sorted(glob.glob(os.path.expanduser(
    "~/Library/CloudStorage/ProtonDrive-*-folder/blender/eternal_return.blend")))), "eternal_return.blend")
SCENE = os.path.expanduser("~/blender_tests/features_vectors/features.blend")
HERE = os.path.dirname(os.path.abspath(__file__))

MAKE_SCENE = f"""
import bpy
bpy.ops.mesh.primitive_cube_add(size=10, location=(0, 60, 0))
target = bpy.context.object
target.name = "Target"
for o in bpy.context.scene.objects:
    o.select_set(o is target)
bpy.context.view_layer.objects.active = target
s = bpy.context.scene
s.control_settings.keep_drone_at_origin = False
s.control_settings.auto_scale = False
s.drone_physics.gravity = 0.0
bpy.ops.wm.save_as_mainfile(filepath={SCENE!r})
"""

START = {"location": [0.0, 0.0, 0.0], "look_at": [0.0, 60.0, 0.0], "scale": 1.0, "click_select": "Target"}
# A scenario's own start, where it isn't START
STARTS = {"tidal_lock_mesh": dict(START, look_at=[30.0, 60.0, 0.0]),
          "lens_clip_bounded_split": dict(START, location=[40.0, 0.0, 0.0])}

# The click held from just after the start: the target selected (the harness clicks on a press it saw released) and
# kept so with Auto Deselect
HOLD = [{"t": 0.0, "click": 0.0}, {"t": 0.02, "click": 1.0}]

# name: (description, control_settings overrides, stick keyframes, duration, control_axes overrides)
SCENARIOS = {
    "scale_up": ("The scale control held up for a second: the drone grows about its camera, the clip planes with it",
                 {}, HOLD + [{"t": 0.0, "scale": 0.0}, {"t": 0.05, "scale": 1.0}], 1.0, {}),
    "zoom_in": ("The zoom control held in for a second: the drone shrinks toward the target's origin",
                {}, HOLD + [{"t": 0.0, "zoom": 0.0}, {"t": 0.05, "zoom": -1.0}], 1.0, {"zoom": "4", "orbit": "none"}),
    "zoom_free": ("The zoom control held in for a second with nothing selected: about the camera",
                  {}, [{"t": 0.0, "zoom": 0.0}, {"t": 0.05, "zoom": -1.0}], 1.0, {"zoom": "4", "orbit": "none"}),
    "lens_clip_bounded": ("Lens clip held out for a second, Bounded: the clip start pushed toward the target, no "
                          "further than a little short of it", {"bounded": True},
                          HOLD + [{"t": 0.0, "lens_clip": 0.0}, {"t": 0.05, "lens_clip": 1.0}], 1.0, {}),
    "lens_clip_bounded_split": ("Lens clip held out for a second, Bounded, with auto scale's Split Axes on Y alone and "
                                "the drone 40 to the target's side: the clip start pushed to a little short of the "
                                "target along Y (60), not of its whole distance (72)",
                                {"bounded": True, "auto_scale_split_axes": True, "auto_scale_x": False,
                                 "auto_scale_y": True, "auto_scale_z": False},
                                HOLD + [{"t": 0.0, "lens_clip": 0.0}, {"t": 0.05, "lens_clip": 1.0}], 1.0, {}),
    "lens_clip_free": ("Lens clip held out for a second, not Bounded: both clip planes scaled", {"bounded": False},
                       HOLD + [{"t": 0.0, "lens_clip": 0.0}, {"t": 0.05, "lens_clip": 1.0}], 1.0, {}),
    "scale_loop": ("The scale control held down for two seconds with a loop by 4 between scales 0.5 and 2: the drone "
                   "loops about the target's origin", {"loop": True, "loop_factor": 4.0, "min_scale": 0.5,
                                                       "max_scale": 2.0},
                   HOLD + [{"t": 0.0, "scale": 0.0}, {"t": 0.05, "scale": -1.0}], 2.0, {}),
    "orbit_yaw": ("The orbit switch on and the yaw stick at half for a second: the drone turns about the target's "
                  "origin, the sticks not turning it in place as well",
                  {}, HOLD + [{"t": 0.0, "orbit": 1.0, "yaw": 0.0}, {"t": 0.05, "yaw": 0.5}], 1.0, {}),
    "auto_scale_capped": ("Auto scale on with Max Distance 63 and the throttle held for two seconds: the drone flies away "
                          "from the target's origin (60 away), auto scale growing it in step until 63, then holding it",
                          {"auto_scale": True, "auto_scale_max_distance": 63.0, "auto_scale_max_at_start": False},
                          HOLD + [{"t": 0.0, "throttle": 0.0}, {"t": 0.05, "throttle": -0.8}], 2.0, {}),
    "auto_scale_from_start": ("Auto scale on with Max Distance From the Start and the throttle held for two seconds: the "
                              "drone flies away from the target's origin (60 away at the start), auto scale holding it "
                              "at its starting size",
                              {"auto_scale": True, "auto_scale_max_at_start": True},
                              HOLD + [{"t": 0.0, "throttle": 0.0}, {"t": 0.05, "throttle": -0.8}], 2.0, {}),
    "auto_scale_mesh": ("Auto scale on with its Mesh setting and the throttle held for two seconds: the drone flies at "
                        "the target cube's near face (55 away), auto scale shrinking it with its distance to the face",
                        {"auto_scale": True, "auto_scale_mesh": True, "auto_scale_max_at_start": False},
                        HOLD + [{"t": 0.0, "throttle": 0.0}, {"t": 0.05, "throttle": 0.8}], 2.0, {}),
    "tidal_lock": ("Tidal lock on and the throttle held back for two seconds: the drone's frame turned to keep its down "
                   "toward the target's origin as it flies away", {"tidal_lock": True},
                   HOLD + [{"t": 0.0, "throttle": 0.0}, {"t": 0.05, "throttle": -0.8}], 2.0, {}),
    "tidal_lock_mesh": ("Tidal lock with its Mesh setting, the drone aimed past the target cube's edge and the throttle "
                        "held for two and a half seconds: the way to the cube's nearest point stays straight at its "
                        "face, then turns about its edge, and the frame with it, till just short of the face (the "
                        "sticks that turn the drone are left alone: the add-on's physics turns it a frame at a time, "
                        "the core a tick at a time; and the drone isn't let into the cube)",
                        {"tidal_lock": True, "tidal_lock_mesh": True},
                        HOLD + [{"t": 0.0, "throttle": 0.0}, {"t": 0.05, "throttle": 0.8}], 2.5, {}),
    "orbit_pitch": ("The orbit switch on and the pitch stick at half for a second: the drone swings round the target's "
                    "origin", {}, HOLD + [{"t": 0.0, "orbit": 1.0, "pitch": 0.0}, {"t": 0.05, "pitch": 0.5}], 1.0, {}),
}


def problem(vector, name, duration):
    """Why a recording isn't the scenario's flight, or None"""
    if vector.get("name") != name:
        return f"it's {vector.get('name')!r}'s"
    ticks = len(vector.get("steps", []))
    if abs(ticks - duration / vector["dt"]) > 2:
        return f"{ticks} ticks for {duration} s"
    if not vector.get("settings") or not vector.get("initial"):
        return "no settings or start in it"
    return None


def fly(scene, plan, work, path, name, description, duration, moved):
    """A scenario flown in Blender and its recording put at path. Written beside it first and put in its place only
    once it's whole: a flight that failed ends the script and leaves the recording there was as it was"""
    fresh = path + ".new"
    if os.path.exists(fresh):
        os.remove(fresh)
    env = dict(os.environ, FEATURES_VECTOR=fresh, FEATURES_NAME=name, FEATURES_DESCRIPTION=description)
    try:
        # (--python-exit-code: Blender exits 0 after a script's error without it)
        run = subprocess.run([BLENDER, "-b", scene, "--python-exit-code", "1", "--python",
                              os.path.join(ADDON, "tools", "flight_sim.py"), "--", plan, "--out", work, "--every", "100000",
                              "--timing", "--addon", "working", "--probe", os.path.join(HERE, "features_probe.py")],
                             env=env, capture_output=True, text=True)
        wrong = f"Blender exited {run.returncode}" if run.returncode else None
        if wrong is None and not os.path.exists(fresh):
            wrong = "nothing recorded"
        if wrong is None:
            try:
                with open(fresh) as f:
                    vector = json.load(f)
                wrong = problem(vector, name, duration)
            except (ValueError, KeyError) as error:
                wrong = f"not a recording ({error!r})"
        if wrong:
            sys.exit(f"{run.stdout[-2000:]}{run.stderr[-2000:]}\nFEATURES FAIL {name}: {wrong}; {path} left as it was")
        if moved:
            vector["moved"] = True
            with open(fresh, "w") as f:
                json.dump(vector, f, indent=1)
        os.replace(fresh, path)
    finally:
        if os.path.exists(fresh):
            os.remove(fresh)
    print("\n".join(line for line in run.stdout.splitlines() if line.startswith("FEATURES")))


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "vectors", "features")
    only = set(sys.argv[2:])
    if only - set(SCENARIOS):
        sys.exit(f"no scenario {', '.join(sorted(only - set(SCENARIOS)))} (there are {', '.join(SCENARIOS)})")
    os.makedirs(out, exist_ok=True)
    if not os.path.exists(SCENE):
        os.makedirs(os.path.dirname(SCENE), exist_ok=True)
        subprocess.run([BLENDER, "-b", TEMPLATE, "--python-exit-code", "1", "--python-expr", MAKE_SCENE], check=True, capture_output=True)
    with tempfile.TemporaryDirectory() as work:
        for name, (description, settings, sticks, duration, axes) in SCENARIOS.items():
            if only and name not in only:
                continue
            scene = SCENE
            if axes:
                scene = os.path.join(work, name + ".blend")
                expr = ("import bpy\n" + "".join(f"bpy.context.scene.control_axes.{k} = {v!r}\n" for k, v in axes.items())
                        + f"bpy.ops.wm.save_as_mainfile(filepath={scene!r})\n")
                subprocess.run([BLENDER, "-b", SCENE, "--python-exit-code", "1", "--python-expr", expr], check=True, capture_output=True)
            plan = os.path.join(work, name + ".json")
            with open(plan, "w") as f:
                json.dump({"start": STARTS.get(name, START), "settings": settings, "duration": duration, "sticks": sticks}, f)
            fly(scene, plan, os.path.join(work, name), os.path.join(out, name + ".json"), name, description, duration,
                # Flown by the thrust: the add-on steps its physics a frame at a time (60 a second), the core a tick at
                # a time, so the core replays such a flight along the add-on's own path ("moved": the replay takes each
                # tick's place from the recording, and checks what the features made of it)
                moved=any(key.get("throttle") for key in sticks))


if __name__ == "__main__":
    main()

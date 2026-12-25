"""The selected object moved over the drone: is the drone drawn on the side of it that it was on, in every frame? Flown
headless with tools/flight_sim.py, a few flights at once, the drone hovering while the object goes over it
(tools/probes/moved_over.py), stop at surface on.

    python3 tools/checks/moved_over.py <profile dir>      (BLENDER=<path>: another Blender than the Mac's)

<profile dir>: a test Blender profile the working add-on is installed in (tools/install_test.sh <profile dir>), never
the user's own. The scene is made here, by the add-on's Add Drone. The object slides over the drone at 60 and at 144 fps
(frames shorter than the core's step), turns over it, is moved by hand, has no mesh to stop at but a plane, or stands
still while the drone rides through it; and one of the flights is recorded and played back. Blender works out where the
object is only after the core has flown the frame, so without flight.stay_beside() the camera is inside it in most of
the frames it goes over the drone in. Prints a line a flight, then MOVED OVER PASS or FAIL.
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BLENDER = os.environ.get("BLENDER", "/Applications/Blender.app/Contents/MacOS/Blender")

# The scene at each frame rate: a drone and a cube 10 wide
MAKE_SCENES = """
import bpy

for obj in list(bpy.data.objects):
    bpy.data.objects.remove(obj)
bpy.ops.er.add_to_scene()
bpy.ops.mesh.primitive_cube_add(size=10, location=(0, 60, 0))
bpy.context.object.name = "Target"
scene = bpy.context.scene
scene.drone_physics.gravity = 0.0
scene.control_settings.keep_drone_at_origin = False
scene.frame_end = 10000
for fps in (60, 144):
    scene.render.fps = fps
    bpy.ops.wm.save_as_mainfile(filepath={work!r} + f"/{{fps}}.blend")
"""

SETTINGS = {"auto_scale": True, "auto_scale_mesh": True, "auto_scale_max_at_start": False, "auto_deselect": False,
            "wrap": False, "loop": False}
PLANE = {"auto_scale_mesh": False, "auto_scale_split_axes": True, "auto_scale_x": False, "auto_scale_y": True,
         "auto_scale_z": False}
RECORD = {"other_settings": {"record": True}}
# name: (how it moves, the scene's fps, more settings, more of the plan)
FLIGHTS = {
    "slides": ("slides", 60, {}, {}),
    "slides at 144 fps": ("slides", 144, {}, {}),
    "slides, recorded": ("slides", 60, {}, RECORD),
    "by hand": ("hand", 60, {}, {}),
    "turns": ("turns", 60, {}, {}),
    "a plane": ("plane", 60, PLANE, {}),
    "the drone rides": ("rides", 60, {}, {}),
}


def blender(profile, *args, **more):
    """Blender run headless in the test profile; its output"""
    run = subprocess.run([BLENDER, "-b", *args], env=dict(os.environ, BLENDER_USER_RESOURCES=profile, **more),
                         capture_output=True, text=True)
    return run.stdout + run.stderr


def fly(profile, work, name):
    """One flight: its line, and whether it passed"""
    move, fps, settings, more = FLIGHTS[name]
    plan = {"start": {"location": [0.0, 0.0, 0.0], "look_at": [0.0, 60.0, 0.0], "scale": 1.0, "click_select": "Target"},
            "settings": dict(SETTINGS, **settings), "duration": 1.4,
            "sticks": [{"t": 0.0, "click": 0.0, "throttle": 0.0}, {"t": 0.02, "click": 1.0}], **more}
    out = os.path.join(work, re.sub(r"\W+", "_", name))
    with open(out + ".json", "w") as f:
        json.dump(plan, f)
    said = blender(profile, os.path.join(work, f"{fps}.blend"), "--python", os.path.join(TOOLS, "flight_sim.py"), "--",
                   out + ".json", "--out", out, "--every", "100000", "--timing", "--addon", "working", "--probe",
                   os.path.join(TOOLS, "probes", "moved_over.py"), MOVE=move)
    found = re.search(r"^OVER (.*)$", said, re.M)
    if not found or "Traceback" in said:
        return f"{said[-3000:]}\n{name}: FAIL, it didn't fly", False
    flown = json.loads(found[1])
    line, passed = [], ("played" in flown) == bool(more)
    for what, seen in (("", flown), (", played back", flown.get("played"))):
        if seen:
            # (and the object did get to where the drone was)
            passed = passed and not seen["over"] and seen["would"] >= 10
            line.append(f"{name}{what}: over the drone in {seen['over']} of {seen['frames']} frames, by "
                        f"{abs(min(seen['worst'], 0.0)):.3g} units at most (past where it started in {seen['would']})")
    return "\n".join(line), passed


def main():
    profile = os.path.abspath(sys.argv[1])
    with tempfile.TemporaryDirectory() as work:
        make = os.path.join(work, "make.py")
        with open(make, "w") as f:
            f.write(MAKE_SCENES.format(work=work))
        said = blender(profile, "--python-exit-code", "1", "--python", make)
        if not os.path.exists(os.path.join(work, "144.blend")):
            sys.exit(f"{said[-3000:]}\nMOVED OVER FAIL: the scene wasn't built")
        with ThreadPoolExecutor(min(4, os.cpu_count() or 1)) as pool:
            flights = list(pool.map(lambda name: fly(profile, work, name), FLIGHTS))
    for line, _ in flights:
        print(line)
    passed = all(ok for _, ok in flights)
    print(f"MOVED OVER {'PASS' if passed else 'FAIL'}")
    sys.exit(0 if passed else 1)


if __name__ == "__main__":
    main()

"""Flight harness probe (tools/flight_sim.py --probe) of tools/checks/moved_over.py: its scene's Target, 10 wide, taken
over the drone while it hovers, and in every frame as it's drawn, how far in front of the Target's side the drone was on
the camera is. MOVE in the environment: slides (keyed along Y, over the drone and 20 units past it), hand (the same,
moved by a script between the frames, as by a hand), turns (a blade 80 long and 1 thick, sweeping over the drone), plane
(slides, with no mesh to stop at but the plane through its origin that auto scale measures to), rides (the Target stands
still, and what the drone is parented to takes it through). A flight that was recorded is then played back, and measured
again. Prints OVER and, as JSON, the frames, how many of them would have had the drone past that side had it stayed
where it was, how many have it there and the farthest it was (units), and the same of the playback."""
import json
import os

import bpy

MOVE = os.environ["MOVE"]
# The axis of the Target's own the drone is off it along, on its negative side, and half the Target's size along it
AXIS, HALF = {"turns": (0, 5.0), "plane": (1, 0.0)}.get(MOVE, (1, 5.0))
# Seconds the move starts and ends at
FROM, TO = 0.2, 1.2
STATE = {"frames": [], "free": []}


def key(obj, path, scene, values):
    """obj's path keyed from one value to the other over the move's time, evenly"""
    fps = scene.render.fps / scene.render.fps_base
    for seconds, value in zip((FROM, TO), values):
        setattr(obj, path, value)
        obj.keyframe_insert(data_path=path, frame=scene.frame_current + round(seconds * fps))
    for fcurve in obj.animation_data.action.layers[0].strips[0].channelbags[0].fcurves:
        for point in fcurve.keyframe_points:
            point.interpolation = 'LINEAR'


def setup(m):
    scene = bpy.context.scene
    target = scene.objects["Target"]
    if MOVE in ("slides", "plane"):
        key(target, "location", scene, ((0.0, 60.0, 0.0), (0.0, -30.0, 0.0)))
    elif MOVE == "turns":
        target.location, target.scale = (0.0, 20.0, 0.0), (0.1, 8.0, 1.0)
        key(target, "rotation_euler", scene, ((0.0, 0.0, 1.0), (0.0, 0.0, -1.0)))
    elif MOVE == "rides":
        carrier = STATE["carrier"] = bpy.data.objects.new("Carrier", None)
        scene.collection.objects.link(carrier)
        m.drone_obj.parent = carrier
        key(carrier, "location", scene, ((0.0, 0.0, 0.0), (0.0, 80.0, 0.0)))
    scene.frame_set(scene.frame_current)
    bpy.context.view_layer.update()
    STATE["start"] = m.drone_camera.matrix_world.translation.copy()


def in_front(m, scene):
    """How far the camera is in front of the Target's side, and how far the place it started at is (on its carrier), in
    the frame as it's drawn: negative, the Target is over it"""
    drawn = bpy.context.evaluated_depsgraph_get()
    target = scene.objects["Target"].evaluated_get(drawn).matrix_world
    camera = m.drone_camera.evaluated_get(drawn).matrix_world.translation
    carrier = STATE.get("carrier")
    start = STATE["start"] if carrier is None else carrier.evaluated_get(drawn).matrix_world @ STATE["start"]
    size, to_target = target.to_scale()[AXIS], target.inverted()
    return [size * (-(to_target @ point)[AXIS] - HALF) for point in (camera, start)]


def frame(t, number, m, scene):
    if MOVE == "hand":
        share = min(max((t - FROM) / (TO - FROM), 0.0), 1.0)
        scene.objects["Target"].location.y = 60.0 - 90.0 * share
        bpy.context.view_layer.update()
    STATE["frames"].append((scene.frame_current, *in_front(m, scene)))
    STATE["m"], STATE["scene"] = m, scene


def summary(frames):
    # (On the surface to a float32's rounding is in front of it)
    return {"frames": len(frames), "would": sum(start < -1e-4 for _, _, start in frames),
            "over": sum(camera < -1e-4 for _, camera, _ in frames), "worst": min(camera for _, camera, _ in frames)}


def report(out):
    m, scene = STATE["m"], STATE["scene"]
    result = summary(STATE["frames"])
    if m.physics.recording is not None:
        m.core_flight.stop()
        m.physics.stop()
        played = []
        for at, *_ in STATE["frames"]:
            scene.frame_set(at)
            played.append((at, *in_front(m, scene)))
        result["played"] = summary(played)
    print("OVER", json.dumps(result))

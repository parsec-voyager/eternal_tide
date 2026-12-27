"""The add-on's real Fly operator flown with no window and no controller, for the checks of a flight's start, end and
recording, and for any that flies a map (rebuilt_map.py): a made-up controller, its timer's events and playback's
frames made here, playback starting over at the timeline's end as Blender's does."""
import math
import sys
from types import SimpleNamespace

import bpy
from mathutils import Vector


def module(name):
    return next(found for key, found in sys.modules.items() if key.endswith("eternal_return." + name))


airborne, controls, flight, gamepad = (module(name) for name in ("airborne", "controls", "flight", "gamepad"))
TIMER = SimpleNamespace(type='TIMER')
ESC, ESC_HELD, ESC_LET_GO = (SimpleNamespace(type='ESC', value=value, is_repeat=repeat)
                             for value, repeat in (('PRESS', False), ('PRESS', True), ('RELEASE', False)))
operator = None              # the Fly operator last started
shown = {}                   # where the flight had the camera, by the frame
clock = 0.0                  # the flight's time (s): a frame of playback takes as long as it should
opened = []                  # what's open of SDL now: itself, the controller, and it as a gamepad
flight.time = SimpleNamespace(perf_counter=lambda: clock)


def sticks(_controller):
    """Some thrust, and a roll from side to side, so no two stretches of a flight are alike"""
    scene = bpy.context.scene
    axes = [0.0] * 16
    axes[int(scene.control_axes.throttle)] = 0.3
    axes[int(scene.control_axes.roll)] = 0.3 * math.sin(scene.frame_current / 7)
    return axes


def get_controller(_report):
    opened.extend(("SDL", "controller"))
    return "controller"


def open_gamepad(_controller):
    """None, as for a radio: SDL has no mapping for it"""
    opened.append(None)


controls.get_controller, controls.close_controller = get_controller, opened.remove
controls.quit_sdl = lambda: opened.remove("SDL")
controls.read_axes = sticks
gamepad.open_gamepad, gamepad.close_gamepad = open_gamepad, opened.remove


def flying():
    return airborne.current is not None


def camera_at(obj):
    """Where a camera is from the Cube, which Keep Drone at Origin moves with the rest of the scene (in a scene with no
    Cube, where it is)"""
    cube = bpy.data.objects.get("Cube")
    return obj.matrix_world.translation - (cube.matrix_world.translation if cube else Vector())


def play(frames):
    """The flight flown on for so many frames of playback"""
    global clock
    scene = bpy.context.scene
    for _ in range(frames):
        for _ in range(4):
            clock += scene.render.fps_base / scene.render.fps / 4
            assert operator.modal(bpy.context, TIMER) == {'PASS_THROUGH'}, "the flight stopped"
        first, last = ((scene.frame_preview_start, scene.frame_preview_end) if scene.use_preview_range
                       else (scene.frame_start, scene.frame_end))
        scene.frame_set(scene.frame_current + 1 if scene.frame_current < last else first)
        shown[scene.frame_current] = camera_at(scene.drone_rig.camera)


def fly(frames):
    global operator
    shown.clear()
    assert bpy.ops.er.fly() == {'RUNNING_MODAL'}
    operator = airborne.current.operator
    play(frames)


def land():
    """The Fly button pressed again"""
    assert bpy.ops.er.fly() == {'CANCELLED'}
    landed("the button")


def landed(way):
    """Landed by something else than the operator: its next event ends it, and goes on to Blender"""
    assert not flying(), f"{way} leaves it flying"
    assert operator.modal(bpy.context, TIMER) == {'CANCELLED', 'PASS_THROUGH'}, f"{way} leaves the operator running"

"""A flight's whole life: whatever ends it, or keeps it from starting, nothing it set up is left behind. 5 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/flight_life.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). Flown by
the real Fly operator (hand_flown.py), what a flight sets up (left()) compared with before it, after each:
- every way out: the Fly button, Esc, an error in a tick, an error in a frame (until 25 December 2026 the drone stood
  still without a word, the flight still on), the drone deleted, an undo and a redo, another scene shown in the window,
  the scene deleted, another file, and the add-on turned off;
- every way not to start: no drone, no controller (the file as it was too, the Drone's recording with it), settings the
  core can't fly by, and an error in each step of the start (until 25 December 2026 each left what came before it).
And what ended flights so: with an audio device that can't play the sound picked, and beside an object scaled to nothing
with auto scale to its mesh, the drone flies. So it does with an object selected that's disabled in viewports, before
the flight or during it (until 25 December 2026 an error), its size going on from what it was; and after a click on
another object, with such a one or a linked one selected before (until 27 December 2026 an error). Record turned on in
flight keys nothing, and landing doesn't say it did.
Prints a FLIGHT LIFE line a case, then FLIGHT LIFE PASS; an assertion fails otherwise."""
import contextlib
import gc
import os
import sys
import tempfile
from types import SimpleNamespace

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hand_flown  # noqa: E402
from hand_flown import airborne, controls, fly, flying, gamepad, land, landed, module, opened  # noqa: E402

background, copies, core_flight, flight, physics, registration, sound, takes, velocity = (
    module(name) for name in ("background", "copies", "core_flight", "flight", "physics", "registration", "sound",
                              "takes", "velocity"))
playing = []                 # the sounds playing
said = []                    # what a flight has said as it ended


def heard(method, text_of):
    """method of airborne.Flight's, what it says kept in said: Blender lets no one listen to an operator's report()"""
    real = getattr(airborne.Flight, method)

    def says(self, *args, **settings):
        result = real(self, *args, **settings)
        said.extend(text for text in (text_of(result, *args),) if text)
        return result
    setattr(airborne.Flight, method, says)


heard("_landed", lambda result: result)
heard("land", lambda _result, error=None: error)


class Sound(sound.PropellerSound):
    """The flight's sound, kept in playing while it is"""
    def __init__(self, report):
        super().__init__(report)
        playing.append(self)

    def stop(self):
        super().stop()
        if self in playing:
            playing.remove(self)


sound.PropellerSound = Sound


def left():
    """What a flight sets up, by name, as it is now"""
    scene, window_manager = bpy.context.scene, bpy.context.window_manager
    return {
        "the flight": airborne.current, "the core's drone": core_flight.current,
        "the physics": physics.is_flying(), "the recording under way": physics.recording, "its keys": len(takes.flown),
        "the handlers": {name: [handler.__name__ for handler in getattr(bpy.app.handlers, name)]
                         for name in dir(bpy.app.handlers) if isinstance(getattr(bpy.app.handlers, name), list)},
        "the collector's hold": len(gc.callbacks), "Sync Mode": scene.sync_mode, "SDL": list(opened),
        "the sound": len(playing),
        "playback": bpy.context.screen is not None and bpy.context.screen.is_animation_playing,
        "the panel's STOP": window_manager.er_fly_modal_running, "the velocity marker": velocity._shown,
    }


def new_file():
    """Blender's startup file with a drone, played by the audio's clock"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.ops.er.add_to_scene()
    bpy.context.scene.sync_mode = 'AUDIO_SYNC'
    bpy.ops.ed.undo_push(message="A drone")
    said.clear()


@contextlib.contextmanager
def nothing_left(case):
    """What the block's flight set up is gone after it, and the next one flies and lands as ever"""
    before = left()
    yield
    after = left()
    changed = {name: (before[name], after[name]) for name in before if after[name] != before[name]}
    print(f"FLIGHT LIFE {case}: {said[-1] if said else 'nothing said'}")
    assert not changed, f"{case}: left behind (before, after): {changed}"
    fly(2)
    land()
    assert left() == before, f"{case}: the next flight leaves something behind"
    said.clear()


@contextlib.contextmanager
def replaced(owner, name, value):
    """owner.name another value for a while"""
    kept = getattr(owner, name)
    setattr(owner, name, value)
    try:
        yield
    finally:
        setattr(owner, name, kept)


def fail(*_args, **_settings):
    raise RuntimeError("made to fail by the check")


def tick():
    return hand_flown.operator.modal(bpy.context, hand_flown.TIMER)


def error_said():
    return "after an error" in said[-1]


# ----- every way out -----

def another_scene():
    """Another scene shown in the window: on landing, it's the flown one that gets its Sync Mode back"""
    flown, other = bpy.context.scene, bpy.data.scenes.new("Another")
    other.sync_mode = 'FRAME_DROP'
    bpy.context.window.scene = other
    airborne.current.land()
    assert other.sync_mode == 'FRAME_DROP', f"another scene: it's played by {other.sync_mode}"
    bpy.context.window.scene = flown


new_file()
bpy.context.scene.flight_options.record = True
before = left()
fly(3)
same = {name for name, value in left().items() if value == before[name]}
land()
assert not same, f"looked at, but no different in a flight: {same}"
assert left() == before, f"left behind: {before}, {left()}"
bpy.context.scene.flight_options.record = False
with nothing_left("the button"):
    fly(3)
    land()
with nothing_left("Esc"):
    fly(3)
    # (its press ended a move or a menu, say)
    for event in (hand_flown.ESC_HELD, hand_flown.ESC_LET_GO):
        assert hand_flown.operator.modal(bpy.context, event) == {'PASS_THROUGH'} and flying(), f"{event} lands the drone"
    assert hand_flown.operator.modal(bpy.context, hand_flown.ESC) == {'CANCELLED'}
with nothing_left("an error in a tick"):
    fly(3)
    with replaced(flight.FlightFeatures, "settle_maps", fail):
        assert tick() == {'CANCELLED'} and error_said()
with nothing_left("an error in a frame"):
    fly(3)
    with replaced(core_flight.CoreDrone, "frame", fail):
        bpy.context.scene.frame_set(bpy.context.scene.frame_current + 1)
    assert tick() == {'CANCELLED'} and error_said()
for name, change in (("an undo", bpy.ops.ed.undo), ("a redo", bpy.ops.ed.redo)):
    # (a step to redo)
    bpy.ops.ed.undo_push(message="A step")
    bpy.ops.ed.undo()
    with nothing_left(name):
        fly(3)
        change()
        landed(name)
bpy.context.scene.flight_options.record = True
with nothing_left("an error in ending the recording"):
    fly(3)
    with replaced(physics.Recorder, "put", fail):
        airborne.current.land()
with nothing_left("its scene deleted, recorded"):
    before_it = len(bpy.data.actions)
    # (what's linked to a scene of its own: the settings, and the drone, which stays)
    bpy.ops.scene.new(type='LINK_COPY')
    fly(3)
    bpy.data.scenes.remove(bpy.context.scene)
    airborne.current.land()
    assert len(bpy.data.actions) == before_it + 1, "the recording is lost"
bpy.context.scene.flight_options.record = False
with nothing_left("another scene in the window"):
    fly(3)
    another_scene()
with nothing_left("Record turned on in flight"):
    fly(3)
    bpy.context.scene.flight_options.record = True
    at = bpy.context.scene.frame_current
    land()
    bpy.context.scene.flight_options.record = False
    assert bpy.context.scene.frame_current == at and said[-1] == "Landed.", f"Record turned on in flight: {said}"
for record in (False, True):
    with nothing_left(f"the drone deleted{', recorded' * record}"):
        bpy.context.scene.flight_options.record = record
        fly(3)
        for obj in (bpy.context.scene.drone_rig.camera, bpy.context.scene.drone_rig.drone):
            bpy.data.objects.remove(obj)
        assert tick() == {'CANCELLED'} and error_said()
        bpy.context.scene.flight_options.record = False
        bpy.ops.er.add_to_scene()
with tempfile.TemporaryDirectory() as folder:
    path = os.path.join(folder, "life.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    with nothing_left("another file"):
        fly(3)
        bpy.ops.wm.open_mainfile(filepath=path)
        assert not flying(), "another file leaves it flying"
with nothing_left("the add-on turned off"):
    fly(3)
    settings = bpy.context.scene.sync_mode
    registration.unregister()
    assert not flying(), "the add-on turned off leaves it flying"
    registration.register()
new_file()

# ----- every way not to start -----


def no_start(case):
    """Fly pressed, and it doesn't: it says why, as an error, which a script's call raises"""
    said.clear()
    try:
        result = bpy.ops.er.fly()
    except RuntimeError as error:
        said.append(str(error).strip().removeprefix("Error: "))
    else:
        raise AssertionError(f"{case}: no error: {result}")
    assert not flying(), f"{case}: it flies"


scene = bpy.context.scene
scene.flight_options.record = True
fly(5)
land()
scene.flight_options.record = False
action = scene.drone_rig.drone.animation_data.action
assert action is not None, "no recording to leave alone"
kept = scene.drone_rig.drone
with nothing_left("no drone"):
    scene.drone_rig.drone = None
    no_start("no drone")
    scene.drone_rig.drone = kept
kept.animation_data.action, kept.animation_data.action_slot = action, action.slots[0]
with nothing_left("no controller"):
    with replaced(controls, "get_controller", lambda _report: opened.append("SDL")):
        assert bpy.ops.er.fly() == {'CANCELLED'} and not flying(), "no controller: it flies"
    assert kept.animation_data.action == action, "no controller: the Drone's recording is taken off it"
with nothing_left("settings the core can't fly by"):
    refused = SimpleNamespace(error="refused by the check")
    with replaced(core_flight, "native", lambda: SimpleNamespace(Scene=lambda *_args, **_settings: refused)):
        no_start("settings the core can't fly by")
for owner, name in ((gamepad, "open_gamepad"), (physics, "take_over"), (copies, "adopt_all"),
                    (background, "hold_heap"), (flight, "set_flight_handlers"), (sound, "PropellerSound"),
                    (airborne, "start_playback")):
    with nothing_left(f"an error in {name}()"):
        with replaced(owner, name, fail):
            no_start(name)
        assert error_said()


# ----- what flies on -----

class NoDevice:
    """Blender's audio device where there's none: it can't be played on, nor its volume set"""
    volume = property(lambda self: float("nan"), fail)


def far(case, frames=60):
    """A flight gets somewhere"""
    camera = scene.drone_rig.camera
    before = camera.matrix_world.translation.copy()
    fly(frames)
    moved = (camera.matrix_world.translation - before).length
    land()
    assert moved > 0.1, f"{case}: the drone moved {moved}"


with nothing_left("no audio device"):
    scene.flight_options.drone_sound = 'propellers.wav'
    with replaced(sound, "aud", SimpleNamespace(error=RuntimeError, Device=NoDevice)):
        far("no audio device", 10)
    scene.flight_options.drone_sound = 'NONE'
cube, settings = bpy.data.objects["Cube"], scene.control_settings
settings.auto_scale = settings.auto_scale_mesh = True
for scale in ((1.0, 1.0, 0.0), (0.0, 0.0, 0.0)):
    with nothing_left(f"beside an object of scale {scale}"):
        cube.scale = scale
        cube.select_set(True)
        bpy.context.view_layer.objects.active = cube
        far(f"scale {scale}")


def disabled(obj, off):
    obj.hide_viewport = off


def collection_disabled(obj, off):
    obj.users_collection[0].hide_viewport = off


for case, disable in (("disabled in viewports", disabled), ("in a collection that is", collection_disabled)):
    new_file()
    scene, cube = bpy.context.scene, bpy.data.objects["Cube"]
    settings, drone, camera = scene.control_settings, scene.drone_rig.drone, scene.drone_rig.camera
    settings.auto_scale = settings.auto_scale_mesh = settings.stop_at_surface = True
    settings.auto_scale_max_at_start = False
    scene.drone_physics.gravity = 0.0
    bpy.context.view_layer.objects.active = cube
    with nothing_left(f"an object {case}, selected"):
        # In flight: still, 1 from the cube's side and 11 from its middle, what it's measured to while it's disabled
        cube.scale = (10.0, 10.0, 10.0)
        drone.matrix_world.translation += Vector((11.0, 0.0, 0.0)) - camera.matrix_world.translation
        bpy.context.view_layer.update()
        with replaced(controls, "read_axes", lambda _controller: [0.0] * 16):
            fly(2)
            for off in (True, False):
                disable(cube, off)
                hand_flown.play(2)
                size = drone.matrix_world.median_scale
                assert abs(size - 1.0) < 1e-3, f"{case} in flight ({off}): the drone is {size} times as big at once"
            land()
        disable(cube, True)
        far(f"{case} before the flight")


def clicked(case, first, then=lambda obj: None):
    """In flight, a click on another object while first is the active one, then() done to it: the flight goes on, with
    the other one selected (what the click hits is set by hand: Blender picks it in a window only)"""
    bpy.ops.mesh.primitive_uv_sphere_add(location=(5.0, 0.0, 0.0))
    ball, axis = bpy.context.object, int(bpy.context.scene.control_axes.click)

    def pick(_features, _context):
        for obj in bpy.context.selected_objects:
            obj.select_set(False)
        ball.select_set(True)
        bpy.context.view_layer.objects.active = ball

    def pressed(_controller):
        return [(1.0 if press[0] else -1.0) if k == axis else 0.0 for k in range(16)]

    press = [False]
    with nothing_left(f"a click after {case}"), replaced(flight.FlightFeatures, "select_center", pick), \
            replaced(controls, "read_axes", pressed):
        ball.select_set(False)
        bpy.context.view_layer.objects.active = first
        fly(2)
        then(first)
        press[0] = True
        hand_flown.play(2)
        assert flying(), f"{case}: a click ended the flight"
        now = bpy.context.view_layer.objects.active
        assert now == ball, f"{case}: a click selected {now}"
        land()


new_file()
clicked("one on an object since disabled", bpy.data.objects["Cube"], lambda obj: disabled(obj, True))
with tempfile.TemporaryDirectory() as folder:
    library = os.path.join(folder, "library.blend")
    bpy.data.objects["Cube"].name = "Theirs"
    bpy.data.libraries.write(library, {bpy.data.objects["Theirs"]})
    new_file()
    with bpy.data.libraries.load(library, link=True) as (_there, here):
        here.objects = ["Theirs"]
    bpy.context.scene.collection.objects.link(here.objects[0])
    clicked("one on a linked object", here.objects[0])
print("FLIGHT LIFE PASS")

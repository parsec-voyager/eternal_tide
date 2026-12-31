"""A recorded flight past the timeline's end, and flights and maps through undo and redo. 8 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/recorded_flight.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). Flown by
the real Fly operator (hand_flown.py):
- a flight five times as long as the timeline, recorded by Record, with a preview range too, from the timeline's last
  frame on, and by Record Camera: the timeline grows with it (until 25 December 2026 the flight went on recording over
  its own start);
- an undo after landing takes back the flight and nothing before it, and redo brings it back (until 25 December 2026
  the recording was gone for good, and what was done before the flight was taken back with it);
- an undo in flight, after a setting changed in flight, lands the drone and keeps the flight and the setting, and the
  next ones take them back; a redo in flight lands too (Blender crashed);
- a number changed in Adjust Last Operation, of an object added before the flight or in it, keeps the recording, which
  the next undo takes back as after the landing (until 27 December 2026 it was gone for good);
- a file saved in flight has the recording so far, and the flight goes on;
- a recording played on right after an undo is played from its own state there, and by the keys it has now (until 30
  December 2026 now and then from another recording's, or from what the edit taken back had made of it);
- a recording deleted stays deleted when that's undone and redone; an NLA strip on the Drone doesn't hold it in flight;
  Add Drone keeps the recording of the drone it replaces (until 27 December 2026 it was gone at the next opening);
- Record Camera onto a camera animated by a linked file's action, saved in flight too: it keeps what it was keyed outside
  the flight (until 28 December 2026 it lost it);
- a recorded dive's replay, the camera baked from it and the next flight have the lens clip the flight had on each frame
  (until 27 December 2026 the landing's: the replay started with nearly everything cut off);
- Tile Selected Object after a flight that's undone, and after a flight and another file: a whole map, its levels scaled
  about the camera the file has (until 25 December 2026 it failed: it took the flight's camera, which was gone, hid the
  object and left half a map);
- a flight over a map after one over it undone, or redone: it starts, and draws what it does in a file just opened
  (until 25 December 2026 it failed: it went on to draw in objects the undo had taken away);
- flights with Keep Drone at Origin on, recorded by Record, Bake Animation and Record Camera: nothing in the scene but
  the Drone or the camera has keys, the next flight doesn't jump, and Reset Locations puts everything back for good
  (until 25 December 2026 every object of the scene was left keys, which played on). A recording's keys as they were
  until then are played back the same, and taken off by the next flight or Reset Locations. An object linked from
  another file stays with the others (until 27 December 2026 not after an undo, or a save and opening).
Each time but with the maps, the recording's replay (the camera Record Camera keyed) is held to where the flight had
the camera on every frame.
Prints a RECORDED FLIGHT line a case, then RECORDED FLIGHT PASS; an assertion fails otherwise."""
import math
import os
import shutil
import sys
import tempfile

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hand_flown  # noqa: E402
from hand_flown import camera_at, controls, fly, land, landed, module, play, shown  # noqa: E402

flight, physics, takes, world_origin = (module(name) for name in ("flight", "physics", "takes", "world_origin"))


def step(name):
    """The file as it is made an undo step, as an operator of Blender's does"""
    bpy.ops.ed.undo_push(message=name)


def recorded(case, frames, camera=None):
    """The Drone's recording, or the camera's Record Camera keyed, is the flight just flown, frame for frame"""
    scene = bpy.context.scene
    if camera is None:
        take = physics.Recording.of(scene.drone_rig.drone)
        assert take is not None, f"{case}: no recording on the Drone"
        assert take.end_frame() - take.start_frame == frames, f"{case}: {take.start_frame} to {take.end_frame()}"
        camera = scene.drone_rig.camera
    assert len(shown) == frames, f"{case}: {frames} frames flown over {len(shown)} of the timeline's"
    worst = 0.0
    for frame, place in shown.items():
        scene.frame_set(frame)
        worst = max(worst, (camera_at(camera) - place).length)
    print(f"RECORDED FLIGHT {case}: {frames} frames, {worst:.1e} off, the timeline to {scene.frame_end}")
    assert worst < 1e-5, f"{case}: {worst} off"
    assert scene.frame_end >= max(shown), f"{case}: the timeline ends before the flight"


bpy.ops.er.add_to_scene()
scene = bpy.context.scene
options = scene.flight_options

options.record = True
scene.frame_end = 20
fly(100)
land()
recorded("past the end", 100)

scene.use_preview_range, scene.frame_preview_start, scene.frame_preview_end = True, 5, 25
scene.frame_end = 200
scene.frame_set(5)
fly(100)
land()
recorded("past a preview range", 100)
assert scene.frame_preview_end >= 105 and scene.frame_end == 200

scene.use_preview_range, scene.frame_end = False, 20
scene.frame_set(20)
fly(40)
land()
recorded("from the timeline's last frame", 40)

options.record, options.record_camera, options.record_obj = False, True, "Camera"
scene.frame_end = 20
scene.frame_set(1)
fly(100)
# (it's keyed at the ticks: one more, for the last frame)
hand_flown.operator.modal(bpy.context, hand_flown.TIMER)
land()
recorded("by Record Camera", 100, bpy.data.objects["Camera"])

options.record, options.record_camera = True, False
scene.frame_end = 20
scene.frame_set(1)
earlier = set(bpy.data.actions.keys())


def new_recording():
    return bool(set(bpy.data.actions.keys()) - earlier)


step("start")
bpy.data.objects["Cube"].location.x = 7.0
step("the cube moved")
fly(30)
land()
bpy.ops.ed.undo()
assert not new_recording() and bpy.context.scene.frame_end == 20, "an undo after landing leaves something of the flight"
assert bpy.data.objects["Cube"].location.x == 7.0, "an undo after landing took back what was before the flight"
bpy.ops.ed.redo()
recorded("undone and redone after landing", 30)

bpy.ops.ed.undo()
fly(15)
bpy.context.scene.control_settings.max_thrust = 20.0
step("a setting in flight")
play(15)
bpy.ops.ed.undo()
landed("an undo")
assert physics.recording is None and not physics.is_flying()
recorded("an undo in flight", 30)
assert bpy.context.scene.control_settings.max_thrust == 20.0
bpy.ops.ed.undo()
assert bpy.context.scene.control_settings.max_thrust == 20.0 and not new_recording()
bpy.ops.ed.undo()
assert bpy.context.scene.control_settings.max_thrust != 20.0 and not new_recording()
assert bpy.data.objects["Cube"].location.x == 7.0
bpy.ops.ed.redo()
bpy.ops.ed.redo()
recorded("an undo in flight, undone and redone", 30)

bpy.ops.ed.undo()
bpy.ops.ed.undo()
fly(30)
bpy.ops.ed.redo()
landed("a redo")
recorded("a redo in flight", 30)


def tiled(case):
    """Tile Selected Object, pressed on a new sphere"""
    bpy.ops.mesh.primitive_uv_sphere_add(radius=3.0, location=(20.0, 0.0, 0.0))
    ball = bpy.context.object
    bpy.context.view_layer.update()
    assert bpy.ops.er.tile_object(tiles=200) == {'FINISHED'}
    camera = bpy.context.scene.drone_rig.camera
    pushed = [obj for obj in bpy.context.object.children if "sub_push" in obj]
    drivers = [curve.driver for obj in pushed for curve in obj.animation_data.drivers]
    aimed = [variable.targets[0].id for driver in drivers for variable in driver.variables if variable.name in "xyz"]
    print(f"RECORDED FLIGHT a map after {case}: {len(pushed)} levels, {len(drivers)} drivers")
    assert ball.hide_get() and len(pushed) > 1 and len(drivers) == 6 * len(pushed), f"after {case}: half a map"
    assert len(aimed) == 9 * len(pushed) and set(aimed) == {camera}, f"after {case}: its levels follow another camera"
    assert all(driver.is_valid for driver in drivers), f"after {case}: a level's driver is off"


def replays(action, flown, case, camera=None):
    """The Drone given a recording again: it's the flight flown (shown, as it was then)"""
    animation = bpy.context.scene.drone_rig.drone.animation_data
    animation.action = action
    animation.action_slot = action.slots[0]
    shown.clear()
    shown.update(flown)
    recorded(case, len(flown), camera)


def keyed():
    return {obj.name for obj in bpy.context.scene.objects if obj.animation_data and obj.animation_data.action}


def fly_on(case):
    """A flight that isn't recorded, from the middle of a recording: no frame takes the drone much further than the last
    one did. And the timeline played after it moves nothing."""
    scene = bpy.context.scene
    scene.flight_options.record = scene.flight_options.record_camera = False
    scene.frame_set(60)
    fly(60)
    land()
    places = list(shown.values())
    steps = [(b - a).length for a, b in zip(places, places[1:])]
    worst = max(after / before for before, after in zip(steps, steps[1:]))
    camera, seen = scene.drone_rig.camera, set()
    for frame in (1, 40, 70, 100):
        scene.frame_set(frame)
        seen.add(tuple(camera_at(camera)))
    print(f"RECORDED FLIGHT {case}: a frame's move at most {worst:.2f} times the last one's")
    assert worst < 1.5, f"{case}: the world jumped: {max(steps)} in a frame, {min(steps)} in another"
    assert len(seen) == 1, f"{case}: the timeline moves the drone or the world: {seen}"


def as_until_25_december(scene, action):
    """The recording with its offset as it was keyed until then: on every object, on each frame the world moved and the
    one before"""
    curves = [action.layers[0].strips[0].channelbags[0].fcurves.find(world_origin.OFFSET_PATH, index=axis)
              for axis in range(3)]
    offsets = {frame: [curve.evaluate(frame) for curve in curves] for frame in range(1, 102)}
    objects = world_origin.world_objects(scene)
    own = {obj: obj.delta_location + Vector(scene.drone_rig.world_offset) for obj in objects}
    for frame in range(2, 102):
        if offsets[frame] != offsets[frame - 1]:
            for obj in objects:
                for at in (frame - 1, frame):
                    obj.delta_location = own[obj] - Vector(offsets[at])
                    obj.keyframe_insert(data_path="delta_location", frame=at)
    scene.drone_rig.world_offset = offsets[101]
    for curve in curves:
        action.layers[0].strips[0].channelbags[0].fcurves.remove(curve)


def moving_world():
    """Flights with Keep Drone at Origin on, far enough that it moves the world"""
    scene = bpy.context.scene
    settings, options, drone_rig = scene.control_settings, scene.flight_options, scene.drone_rig
    drone, cube, light, camera = drone_rig.drone, *(bpy.data.objects[name] for name in ("Cube", "Light", "Camera"))
    settings.keep_drone_at_origin, settings.max_thrust = True, 60.0
    drone_rig.camera.data.clip_start, scene.camera = 0.001, drone_rig.camera
    first = {obj.name: obj.matrix_world.translation.copy() for obj in (cube, light)}

    def reset(case):
        """Reset Locations, with no recording: the objects are where they were first, whatever the frame"""
        drone.animation_data.action = None
        assert bpy.ops.er.reset_locations() == {'FINISHED'}
        for frame in (1, 40, 100):
            scene.frame_set(frame)
            for name, place in first.items():
                off = (bpy.data.objects[name].matrix_world.translation - place).length
                assert off < 1e-5, f"{case}: {name} is {off} from where it was, on frame {frame}"

    def flight(case, recorder=None):
        options.record, options.record_camera = recorder is None, recorder is not None
        scene.frame_end = 20
        scene.frame_set(1)
        moved.clear()
        fly(100)
        hand_flown.operator.modal(bpy.context, hand_flown.TIMER)
        land()
        assert len(moved) > 2, f"{case}: the world was moved {len(moved)} times"
        recorded(case, 100, recorder)

    moved, move_to = [], world_origin.move_to
    world_origin.move_to = lambda *args: moved.append(args) or move_to(*args)
    flight("a moving world")
    assert keyed() == {"Drone"}, f"a moving world: {keyed()} have keys"
    flown, action = dict(shown), drone.animation_data.action
    fly_on("the next flight there")
    replays(action, flown, "a moving world's recording again")
    assert bpy.ops.er.bake_animation(start_frame=1, end_frame=101) == {'FINISHED'}
    baked = bpy.context.object
    reset("after a moving world")
    scene.camera = baked
    replays(action, flown, "a moving world, baked", baked)
    bpy.data.objects.remove(baked)

    scene.camera, options.record_obj, drone.animation_data.action = camera, "Camera", None
    flight("a moving world by Record Camera", camera)
    assert keyed() == {"Camera"}, f"by Record Camera: {keyed()} have keys"
    camera.animation_data_clear()
    scene.camera = drone_rig.camera

    # The keys an older version left, on an object with a delta location of its own too
    replays(action, flown, "a moving world once more")
    light.delta_location.x += 0.7
    first["Light"].x += 0.7
    as_until_25_december(scene, action)
    replays(action, flown, "a moving world, keyed as before")
    assert keyed() == {"Drone", "Cube", "Light"}, f"keyed as before: {keyed()} have keys"
    fly_on("the next flight after keys left")
    assert not keyed(), f"after keys left: {keyed()} still have keys"
    replays(action, flown, "a moving world, keyed as before, again")
    as_until_25_december(scene, action)
    reset("after keys left")
    world_origin.move_to = move_to


def linked():
    """An object linked from another file, and one parented to it, in a flight that moves the world: they stay with the
    Cube through the landing, undo, redo, a save and opening, and Reset Locations"""
    def new_file():
        bpy.ops.wm.read_homefile(use_factory_startup=True)
        bpy.ops.er.add_to_scene()

    def together(case, moved=True):
        bpy.context.view_layer.update()
        place = bpy.data.objects["Cube"].matrix_world.translation
        assert (place.length > 1.0) == moved, f"{case}: the Cube is at {place}"
        for name, there in (("Theirs", (6.0, 0.0, 0.0)), ("On Theirs", (6.0, 0.0, 2.0))):
            off = (bpy.data.objects[name].matrix_world.translation - place - Vector(there)).length
            assert off < 1e-4, f"{case}: {name} is {off} from its place beside the Cube"

    with tempfile.TemporaryDirectory() as folder:
        library, saved = os.path.join(folder, "library.blend"), os.path.join(folder, "flown.blend")
        new_file()
        theirs, on_it = bpy.data.objects["Cube"], bpy.data.objects.new("On Theirs", None)
        theirs.name, theirs.location, theirs.delta_location = "Theirs", (5.0, 0.0, 0.0), (1.0, 0.0, 0.0)
        on_it.parent, on_it.location = theirs, (0.0, 0.0, 2.0)
        bpy.context.view_layer.update()
        bpy.data.libraries.write(library, {theirs, on_it})
        new_file()
        with bpy.data.libraries.load(library, link=True) as (_there, here):
            here.objects = ["Theirs", "On Theirs"]
        for obj in here.objects:
            bpy.context.scene.collection.objects.link(obj)
        together("linked", moved=False)
        settings = bpy.context.scene.control_settings
        settings.keep_drone_at_origin, settings.max_thrust = True, 60.0
        bpy.context.scene.drone_rig.camera.data.clip_start = 0.001
        step("linked")
        fly(100)
        land()
        together("landed")
        bpy.ops.ed.undo()
        together("a flight undone", moved=False)
        bpy.ops.ed.redo()
        together("a flight redone")
        for again in range(2):
            bpy.ops.wm.save_as_mainfile(filepath=saved)
            bpy.ops.wm.open_mainfile(filepath=saved)
            together(f"saved and opened, {again}")
        first = bpy.context.scene
        bpy.ops.scene.new(type='LINK_COPY')
        world_origin.after_read()
        together("in a linked copy of the scene")
        bpy.data.scenes.remove(bpy.context.scene)
        bpy.context.window.scene = first
        # (a scene that's linked has its objects where its own file has moved them)
        shutil.copy(saved, library + "2")
        with bpy.data.libraries.load(library + "2", link=True) as (_there, here):
            here.scenes = [first.name]
        theirs = next(obj for obj in here.scenes[0].objects if obj.name == "Cube")
        assert max(abs(sum(pair)) for pair in zip(theirs.delta_location, first.drone_rig.world_offset)) < 1e-4, \
            f"a linked scene's objects are moved again, by {theirs.delta_location}"
        bpy.data.scenes.remove(here.scenes[0])
        assert bpy.ops.er.reset_locations() == {'FINISHED'}
        together("Reset Locations", moved=False)
    print("RECORDED FLIGHT a linked object in a moving world: it stays with the others")


def looked_after():
    """What has become of the recordings looked at, as Blender's window does right after an undo (none runs here)"""
    if bpy.app.timers.is_registered(takes.put_back):
        bpy.app.timers.unregister(takes.put_back)
        takes.put_back()


def adjusted(times=1):
    """A number changed in the panel Adjust Last Operation, of the cube added last"""
    window = bpy.context.window_manager.windows[0]
    area = next(area for area in window.screen.areas if area.type == 'VIEW_3D')
    region = next(region for region in area.regions if region.type == 'WINDOW')
    for _ in range(times):
        with bpy.context.temp_override(window=window, area=area, region=region):
            assert bpy.ops.ed.undo_redo('EXEC_DEFAULT', True) == {'FINISHED'}
        landed("an operation adjusted")


def cubes():
    return sum(obj.name.startswith("Cube") for obj in bpy.data.objects)


def adjusting():
    """Recordings whose undo steps Blender drops, as an operation before them is run again"""
    def recordings():
        return [action for action in bpy.data.actions if physics.is_recording(action)]

    bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 0.0))
    there = cubes()
    fly(100)
    land()
    for case, times in (("the object before it adjusted", 1), ("adjusted again", 1), ("adjusted twice at once", 2)):
        adjusted(times)
        assert not recordings() and cubes() == there, f"{case}: Blender keeps the steps after an operation run again"
        looked_after()
        recorded(case, 100)
    bpy.ops.ed.undo()
    looked_after()
    assert not recordings() and cubes() == there, "a flight taken back by an undo is put back"
    bpy.ops.ed.redo()
    looked_after()
    recorded("undone and redone after that", 100)
    bpy.ops.ed.undo()
    looked_after()
    bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 3.0))
    adjusted()
    looked_after()
    assert not recordings(), "a flight taken back comes back later"
    there = cubes()

    fly(50)
    bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(-3.0, 0.0, 0.0))
    play(50)
    adjusted()
    looked_after()
    assert cubes() == there + 1
    recorded("an object added in flight adjusted", 100)

    fly(50)
    with tempfile.TemporaryDirectory() as folder:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, "flying.blend"), copy=True)
        with bpy.data.libraries.load(os.path.join(folder, "flying.blend")) as (saved, wanted):
            wanted.actions = [name for name in saved.actions if name.startswith(physics.RECORDING_NAME)]
    lengths = [len(action.layers[0].strips[0].channelbags[0].fcurves.find("location").keyframe_points)
               for action in wanted.actions]
    assert 51 in lengths, f"a file saved in flight has recordings of {lengths} frames, none of the flight's 50"
    for action in wanted.actions:
        bpy.data.actions.remove(action)
    play(50)
    land()
    recorded("saved in flight", 100)

    for action in recordings():
        bpy.data.actions.remove(action)
    step("The recordings deleted")
    bpy.ops.ed.undo()
    bpy.ops.ed.redo()
    looked_after()
    assert not recordings(), "a deleted recording comes back as its deletion is redone"


def keys(obj, path="location", index=0):
    """One of the object's F-curves: {frame: (value, interpolation, right handle)}, {} if it has none"""
    fcurves = world_origin.fcurves_of(obj)
    fcurve = fcurves.find(path, index=index) if fcurves is not None else None
    points = fcurve.keyframe_points if fcurve is not None else ()
    return {point.co.x: (point.co.y, point.interpolation, *point.handle_right) for point in points}


def seen(camera):
    return camera_at(camera), camera.matrix_world.to_quaternion()


def off(one, other):
    """How far two cameras (seen()) are apart, and turned from each other (radians)"""
    turn = one[1].rotation_difference(other[1]).angle
    return max((one[0] - other[0]).length, min(turn, 2.0 * math.pi - turn))


def flown_as(camera, flown, case):
    """The camera is where the flight's was on every frame flown ({frame: seen()}), its angles going on from one to the
    next: a full circle between two would play as a spin"""
    scene = bpy.context.scene
    worst = 0.0
    for frame, there in flown.items():
        scene.frame_set(frame)
        worst = max(worst, off(seen(camera), there))
    path = physics.transform_path(camera)
    for index in range(len(getattr(camera, path))):
        angles = [key[0] for frame, key in sorted(keys(camera, path, index).items())]
        most = max(abs(b - a) for a, b in zip(angles, angles[1:]))
        # (keys of half an influence are twice as far apart)
        most *= camera.animation_data.action_influence
        assert most < math.pi, f"{case}: {path} {index} goes {most} from one frame to the next"
    print(f"RECORDED FLIGHT by Record Camera, {case}: {worst:.1e} off")
    assert worst < 2e-4, f"{case}: {worst} off"


def fly_seen(frames, flown):
    """The flight flown on, where its camera was gathered in flown"""
    scene = bpy.context.scene
    for _ in range(frames):
        play(1)
        flown[scene.frame_current] = seen(scene.drone_rig.camera)
        hand_flown.operator.modal(bpy.context, hand_flown.TIMER)
        bpy.context.view_layer.update()


def record_onto(camera, moving=False):
    """Record Camera on for one of a new file's cameras, moving: in a world that Keep Drone at Origin moves"""
    scene = bpy.context.scene
    scene.flight_options.record_camera, scene.flight_options.record_obj = True, camera
    if moving:
        scene.control_settings.keep_drone_at_origin, scene.control_settings.max_thrust = True, 60.0
        scene.drone_rig.camera.data.clip_start = 0.001


def by_record_camera():
    """Record Camera onto cameras of every rotation mode, on a turned rig in a world that Keep Drone at Origin moves, on
    vertices, and over the NLA's strips, the drone turning all the way round: on every frame each is where the flight's
    was, turned as it was, and so it is in flight. What it had keyed outside the flight stays, a file saved in flight has
    the recording so far, and an operation run again keeps it."""
    def plain(camera):
        # (keys of the user's: before the flight, in it and after it)
        for frame, x in ((2, 1.0), (30, 2.0), (300, 3.0)):
            camera.location.x = x
            camera.keyframe_insert("location", index=0, frame=frame)
        fcurve = world_origin.fcurves_of(camera).find("location", index=0)
        fcurve.keyframe_points[2].handle_right_type = 'FREE'
        fcurve.keyframe_points[2].handle_right = (310.0, 7.0)

    def turned_by(mode):
        return lambda camera: setattr(camera, "rotation_mode", mode)

    def on_a_rig(camera):
        rig = bpy.data.objects.new("Rig", None)
        bpy.context.scene.collection.objects.link(rig)
        rig.location, rig.rotation_euler, rig.scale = (3.0, 2.0, 1.0), (0.4, 0.2, 1.0), (2.0, 2.0, 2.0)
        camera.parent, camera.delta_location, camera.delta_rotation_euler = rig, (0.5, 0.0, 0.0), (0.0, 0.3, 0.0)
        record_onto("Camera", moving=True)

    def on_vertices(camera):
        cube = bpy.data.objects["Cube"]
        cube.rotation_euler = (0.2, 0.3, 0.4)
        camera.parent, camera.parent_type, camera.parent_vertices = cube, 'VERTEX_3', (0, 1, 2)

    def over_a_strip(camera):
        plain(camera)
        animation = camera.animation_data
        animation.nla_tracks.new().strips.new("Strip", 20, animation.action)
        animation.action = bpy.data.actions.new("Added")
        animation.action_slot, animation.action_blend_type = animation.action.slots.new('OBJECT', "Camera"), 'ADD'
        animation.action_influence = 0.5

    def in_a_strip(camera):
        plain(camera)
        animation = camera.animation_data
        strip = animation.nla_tracks.new().strips.new("Strip", 20, animation.action)
        animation.action = None
        strip.select, animation.nla_tracks.active = True, animation.nla_tracks[0]
        animation.use_tweak_mode = True

    def turning(controller):
        axes = steer(controller)
        axes[int(bpy.context.scene.control_axes.yaw)] = 0.6
        return axes

    steer, controls.read_axes = controls.read_axes, turning
    # (saved in flight, or an operation run again after it: Blender runs none again from before a save)
    for case, prepare, saving in (
            ("with keys", plain, False), ("with keys, saved in flight", plain, True),
            ("QUATERNION", turned_by('QUATERNION'), False), ("ZYX", turned_by('ZYX'), True),
            ("AXIS_ANGLE", turned_by('AXIS_ANGLE'), False), ("on a rig", on_a_rig, False),
            ("on a rig, saved in flight", on_a_rig, True), ("on vertices", on_vertices, False),
            ("added to a strip", over_a_strip, False), ("added to a strip, saved in flight", over_a_strip, True),
            ("in a strip that's edited", in_a_strip, False)):
        bpy.ops.wm.read_homefile(use_factory_startup=True)
        bpy.ops.er.add_to_scene()
        scene, camera, flown = bpy.context.scene, bpy.data.objects["Camera"], {}
        record_onto("Camera")
        prepare(camera)
        bpy.context.view_layer.update()
        step("a camera")
        bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 0.0))
        before = keys(camera)
        scene.frame_set(10)
        fly(0)
        for _ in range(80):
            fly_seen(1, flown)
            live = off(seen(camera), seen(scene.drone_rig.camera))
            assert live < 2e-4, f"{case}: in flight, on frame {scene.frame_current}, the camera is {live} off"
            if saving and len(flown) == 40:
                with tempfile.TemporaryDirectory() as folder:
                    path = os.path.join(folder, "flying.blend")
                    bpy.ops.wm.save_as_mainfile(filepath=path, copy=True)
                    with bpy.data.libraries.load(path) as (_there, here):
                        here.objects = ["Camera"]
                saved = here.objects[0]
                there = set(keys(saved))
                assert set(range(11, 51)) <= there, f"{case}: a file saved in flight has frames {sorted(there)}"
                for thing in (saved, saved.data):
                    bpy.data.actions.remove(thing.animation_data.action)
                bpy.data.cameras.remove(saved.data)
                assert keys(camera) == before, f"{case}: keys left in flight"
        land()
        assert any(scene.drone_rig.world_offset) == (prepare is on_a_rig), f"{case}: the world has moved, or not"
        flown_as(camera, flown, case)
        kept = keys(camera)
        # (an automatic handle is as long as the next key's near)
        assert prepare is not plain or (kept[2][:2], kept[300]) == (before[2][:2], before[300]), \
            f"{case}: {before} are now {kept}"
        if not saving:
            adjusted()
            looked_after()
            flown_as(bpy.data.objects["Camera"], flown, f"{case}, an object before it adjusted")
        bpy.ops.ed.undo()
        looked_after()
        now = keys(bpy.data.objects["Camera"])
        assert now == before, f"{case}: undone, it has keys on {sorted(now)}"
    controls.read_axes = steer


def onto_a_linked_action():
    """Record Camera onto a camera of the file's own whose animation, its lens's too, is another file's: what was keyed
    outside the flight stays, as with one of its own, and the other file's action is as it was. Until 28 December 2026 the
    camera had the flight's keys alone, and none of its own again after a file saved in flight"""
    with tempfile.TemporaryDirectory() as folder:
        library = os.path.join(folder, "library.blend")
        bpy.ops.wm.read_homefile(use_factory_startup=True)
        camera = bpy.data.objects["Camera"]
        for frame, x, lens in ((1, 1.0, 30.0), (30, 2.0, 40.0), (300, 3.0, 60.0)):
            camera.location.x, camera.data.lens = x, lens
            camera.keyframe_insert("location", index=0, frame=frame)
            camera.data.keyframe_insert("lens", frame=frame)
        names = [owner.animation_data.action.name for owner in (camera, camera.data)]
        bpy.data.libraries.write(library, {owner.animation_data.action for owner in (camera, camera.data)})
        for case, saving in (("a linked action", False), ("a linked action, saved in flight", True)):
            bpy.ops.wm.read_homefile(use_factory_startup=True)
            bpy.ops.er.add_to_scene()
            scene, camera, flown = bpy.context.scene, bpy.data.objects["Camera"], {}
            with bpy.data.libraries.load(library, link=True) as (_there, here):
                here.actions = list(names)
            for owner, action in zip((camera, camera.data), here.actions):
                assert not action.is_editable
                animation = owner.animation_data_create()
                animation.action = action
                animation.action_slot = next(slot for slot in action.slots if slot.target_id_type == owner.id_type)
            before = keys(camera), keys(camera.data, "lens")
            assert len(before[0]) == len(before[1]) == 3
            record_onto("Camera")
            step("a camera")
            bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 0.0))
            scene.frame_set(10)
            fly(0)
            fly_seen(20, flown)
            if saving:
                path = os.path.join(folder, "flying.blend")
                bpy.ops.wm.save_as_mainfile(filepath=path, copy=True)
                with bpy.data.libraries.load(path) as (_there, there):
                    there.objects = ["Camera"]
                saved = there.objects[0]
                for owner, path in ((saved, "location"), (saved.data, "lens")):
                    assert {1, *range(11, 31), 300} <= set(keys(owner, path)), \
                        f"{case}: the file saved has {path} on frames {sorted(keys(owner, path))}"
                    bpy.data.actions.remove(owner.animation_data.action)
                bpy.data.cameras.remove(saved.data)
                now = [owner.animation_data.action for owner in (camera, camera.data)]
                assert now == here.actions and all(owner.animation_data.action_slot for owner in (camera, camera.data)), \
                    f"{case}: the camera has {now} after it"
                assert [action.name for action in bpy.data.actions if action.is_editable] == [], \
                    f"{case}: {bpy.data.actions[:]} left in flight"
            fly_seen(20, flown)
            land()

            def told(case):
                camera = bpy.data.objects["Camera"]
                flown_as(camera, flown, case)
                for owner, path, had in ((camera, "location", before[0]), (camera.data, "lens", before[1])):
                    now = keys(owner, path)
                    assert owner.animation_data.action.is_editable and set(range(11, 51)) <= set(now), f"{case}: {path}"
                    assert all(now.get(frame, had[frame])[:2] == had[frame][:2] and frame in now for frame in (1, 300)), \
                        f"{case}: {path} was keyed on {sorted(had)}, and is on {sorted(now)}"

            told(case)
            for action in here.actions:
                assert len(action.layers[0].strips[0].channelbags[0].fcurves[0].keyframe_points) == 3
            if not saving:
                adjusted()
                looked_after()
                told(f"{case}, an object before it adjusted")
            bpy.ops.ed.undo()
            looked_after()
            camera = bpy.data.objects["Camera"]
            assert not camera.animation_data.action.is_editable and keys(camera) == before[0], f"{case}: undone"


def saved_and_adjusted():
    """Record Camera onto a camera with keys of its own, the file saved in flight, two cubes added in flight after that, and
    the second adjusted once it has landed: the flight's keys are there again, as with no save"""
    for saving in (False, True):
        bpy.ops.wm.read_homefile(use_factory_startup=True)
        bpy.ops.er.add_to_scene()
        scene, camera, flown = bpy.context.scene, bpy.data.objects["Camera"], {}
        camera.keyframe_insert("location", frame=300)
        record_onto("Camera")
        step("a key")
        fly(0)
        fly_seen(10, flown)
        if saving:
            with tempfile.TemporaryDirectory() as folder:
                bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, "flying.blend"), copy=True)
        for x in (3.0, 6.0):
            bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(x, 0.0, 0.0))
            fly_seen(5, flown)
        land()
        case = f"two cubes added in flight{' after a save' if saving else ''}, the second adjusted"
        before = set(keys(bpy.data.objects["Camera"]))
        adjusted()
        looked_after()
        now = set(keys(bpy.data.objects["Camera"]))
        print(f"RECORDED FLIGHT {case}: keys on {len(now)} frames, {len(before)} before")
        assert now == before and len(now) > 15, f"{case}: the camera is keyed on {sorted(now)}, and was on {sorted(before)}"


def by_record_camera_again():
    """Record Camera onto two cameras in one flight, and onto one in two flights: each has what was flown with it, also
    once an operation from before them has run again"""
    def new_file():
        bpy.ops.wm.read_homefile(use_factory_startup=True)
        bpy.ops.er.add_to_scene()
        step("a drone")
        return bpy.context.scene, bpy.data.objects["Camera"], {}

    def flight_onto(camera, frames, flown):
        record_onto(camera, moving=True)
        fly(0)
        fly_seen(frames, flown)
        land()

    def and_adjusted(name, flown, case):
        flown_as(bpy.data.objects[name], flown, case)
        adjusted()
        looked_after()
        # (the option is as it was too, and only the camera of the option or the scene moves the world)
        bpy.context.scene.camera = bpy.data.objects[name]
        flown_as(bpy.context.scene.camera, flown, f"{case}, adjusted")

    # (of one lens, so its keys are both cameras', in a file saved in flight)
    scene, first, flown = new_file()
    second, then = bpy.data.objects.new("Second", first.data), {}
    scene.collection.objects.link(second)
    record_onto("Camera", moving=True)
    fly(0)
    fly_seen(50, flown)
    record_onto("Second")
    fly_seen(50, then)
    with tempfile.TemporaryDirectory() as folder:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, "flying.blend"), copy=True)
    assert not bpy.data.actions, f"a file saved in flight leaves {bpy.data.actions[:]}"
    land()
    assert scene.drone_rig.world_offset[:] != (0.0, 0.0, 0.0), "the world hasn't moved"
    for camera, there in ((first, flown), (second, then)):
        scene.camera = camera
        flown_as(camera, there, f"{camera.name} of two in one flight")

    # From the middle of a flight, and on from a frame far after it: what's keyed between stays
    scene, camera, flown = new_file()
    camera.keyframe_insert("location", frame=150)
    step("a key")
    bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 0.0))
    scene.frame_set(1)
    flight_onto("Camera", 60, flown)
    scene.frame_set(30)
    fly(0)
    fly_seen(60, flown)
    scene.frame_set(200)
    fly_seen(20, flown)
    land()
    # (keyed at takeoff, and as the timeline was moved)
    flown.pop(30)
    and_adjusted("Camera", flown, "flown over from the middle")
    between = set(keys(bpy.data.objects["Camera"])) - set(flown)
    assert between == {1, 30, 150, 200}, f"it has keys on {sorted(between)} as well"

    # Onto a camera that's added again itself
    scene, _camera, flown = new_file()
    bpy.ops.object.camera_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 0.0))
    flight_onto(bpy.context.object.name, 50, flown)
    and_adjusted("Camera.001", flown, "added before the flight")

    # After a flight that moved the world with the camera in it, undone too
    scene, camera, flown = new_file()
    bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 0.0))
    flight_onto("", 50, {})
    assert camera.delta_location.length > 1.0, "the camera hasn't moved with the world"
    flight_onto("Camera", 50, flown)
    and_adjusted("Camera", flown, "in a world moved before")


def flight_after_flight():
    """Record Camera onto one camera again and again, each flight after the last on the timeline: a landed take has its own
    keys in memory, and none of those that were on the camera before it. Until 28 December 2026 it had them all, so twice
    as many flights had four times as much"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.ops.er.add_to_scene()
    scene, flown = bpy.context.scene, {}
    step("a drone")
    bpy.ops.mesh.primitive_cube_add('EXEC_DEFAULT', True, location=(3.0, 0.0, 0.0))
    record_onto("Camera")

    def arrays(value):
        """The bytes of numpy's arrays in a value, however deep"""
        if hasattr(value, "nbytes"):
            return value.nbytes
        inside = value.values() if isinstance(value, dict) else value if isinstance(value, (tuple, list)) else ()
        return sum(arrays(one) for one in inside)

    for flight in range(4):
        scene.frame_set(1 + 100 * flight)
        fly(0)
        fly_seen(50, flown)
        # (one saved in flight has them till it's taken out again)
        if flight == 2:
            with tempfile.TemporaryDirectory() as folder:
                bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, "flying.blend"), copy=True)
        land()
    takes = module("takes")
    held = [arrays(vars(take)) for take in takes.landed]
    print(f"RECORDED FLIGHT four flights onto one camera: {held} bytes of what was there before")
    assert len(held) >= 4 and not any(held), "landed takes keep the keys of those before them"
    flown_as(bpy.data.objects["Camera"], flown, "four flights onto one camera")
    adjusted()
    looked_after()
    bpy.context.scene.camera = bpy.data.objects["Camera"]
    flown_as(bpy.context.scene.camera, flown, "four flights onto one camera, adjusted")


def played_on():
    """A recording played on from the frame before by its own state there: not by another recording's that lay where it
    does in memory, nor by the one its keys gave before an undo. (Until 30 December 2026 by either, till the next jump.)"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.ops.er.add_to_scene()
    scene = bpy.context.scene
    scene.flight_options.record = True
    step("a drone")
    recordings = []
    for thrust in (10.0, 40.0):
        scene.control_settings.max_thrust = thrust
        scene.frame_set(1)
        fly(40)
        land()
        recordings.append(scene.drone_rig.drone.animation_data.action)
    first, second = recordings

    def off(at):
        """How far the frame played after the one shown is from where a jump to it has the camera"""
        scene = bpy.context.scene
        scene.frame_set(at)
        played = camera_at(scene.drone_rig.camera)
        scene.frame_set(at + 10)
        scene.frame_set(at)
        return (played - camera_at(scene.drone_rig.camera)).length

    def give(action):
        animation = bpy.context.scene.drone_rig.drone.animation_data
        animation.action, animation.action_slot = action, action.slots[0]

    # (as an undo now and then leaves them: the first gone, and a copy of the second in its place)
    give(first)
    for frame in range(1, 21):
        scene.frame_set(frame)
    place = first.as_pointer()
    bpy.data.actions.remove(first)
    copies = [second.copy()]
    while copies[-1].as_pointer() != place and len(copies) < 1000:
        copies.append(second.copy())
    there = copies[-1].as_pointer() == place
    give(copies[-1])
    one = off(21)
    # (where no copy came to lie there, this at least)
    assert physics._replayed[0][0] == copies[-1].session_uid, "a recording is told by something else than its session_uid"

    give(second)
    step("two recordings")
    thrust = second.layers[0].strips[0].channelbags[0].fcurves.find("drone_recording.thrust")
    for point in thrust.keyframe_points:
        point.co.y += 5.0
    step("one edited")
    for frame in range(1, 21):
        scene.frame_set(frame)
    bpy.ops.ed.undo()
    other = off(21)
    print(f"RECORDED FLIGHT played on: {one:.1e} off after another's {'' if there else '(not where it lay) '}and "
          f"{other:.1e} after an edit undone")
    assert max(one, other) < 1e-5, f"played on: {one} and {other} off"


def on_the_drone():
    """What else the Drone may have: a recording among its NLA strips, and another name"""
    scene = bpy.context.scene
    fly(20)
    land()
    drone = scene.drone_rig.drone
    animation = drone.animation_data
    animation.nla_tracks.new().strips.new("Recording", 1, animation.action)
    animation.action = None
    drone.name = "My Drone"
    fly(20)
    drone.scale = (0.5, 0.5, 0.5)
    play(20)
    assert round(drone.matrix_world.to_scale().x, 6) == 0.5, "an NLA strip holds the Drone while it's flown"
    land()
    recorded("over an NLA strip", 40)
    assert animation.use_nla, "the Drone's NLA strips are left out for good"
    action = animation.action
    drone.animation_data_clear()
    drone.animation_data_create().action = action
    assert drone.animation_data.action_slot is not None, "a recording assigned to the Drone again doesn't replay"

    # (as a recording was until 27 December 2026)
    name, action.use_fake_user = action.name, False
    bpy.ops.er.add_to_scene()
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "replaced.blend")
        bpy.ops.wm.save_as_mainfile(filepath=path)
        bpy.ops.wm.open_mainfile(filepath=path)
    assert name in bpy.data.actions, "Add Drone loses the recording on the drone it replaces"
    animation, action = bpy.context.scene.drone_rig.drone.animation_data_create(), bpy.data.actions[name]
    # (its slot goes by the name the other one had)
    animation.action, animation.action_slot = action, action.slots[0]
    recorded("on another drone", 40)


def dive():
    """A flight that shrinks the drone: its replay, the baked camera and the next flight have the lens clip of each
    frame, not the landing's"""
    def lens(camera):
        return camera.data.clip_start, camera.data.clip_end, camera.matrix_world.to_scale().z, camera.scale.z

    def same(case, camera, whole=True):
        """Every frame's as flown: with whole the camera's scale too, which a baked one hasn't"""
        for frame, was in flown.items():
            scene.frame_set(frame)
            off = max(abs(now / then - 1) for now, then in list(zip(lens(camera), was))[:None if whole else 2])
            assert off < 1e-5, f"{case}: a lens clip and scales of {lens(camera)} on frame {frame}, flown with {was}"
        print(f"RECORDED FLIGHT {case}: the lens clip from {flown[min(flown)][:2]} to {flown[max(flown)][:2]}")

    scene = bpy.context.scene
    drone, steer = scene.drone_rig.drone, controls.read_axes
    # (one of the user's own on the drone, which is the one that's flown)
    camera = bpy.data.objects["Camera"]
    camera.parent = drone
    assert drone.children[0] == camera != scene.drone_rig.camera
    camera.data.clip_start, camera.data.clip_end = 1.0, 100000.0
    bpy.context.view_layer.update()
    # (the camera's own scale changes too, by the axis that clicks)
    scale_stick, camera_stick = int(scene.control_axes.scale), int(scene.control_axes.click)
    scene.control_axes.camera, scene.control_axes.click = scene.control_axes.click, 'none'

    def shrinking(controller):
        axes = steer(controller)
        axes[scale_stick], axes[camera_stick] = 0.8, -0.5
        return axes

    controls.read_axes = shrinking
    start, flown = lens(camera), {}
    fly(0)
    for _ in range(80):
        play(1)
        flown[scene.frame_current] = lens(camera)
    land()
    controls.read_axes = steer
    assert flown[max(flown)][1] < start[1] / 50 and flown[max(flown)][3] != 1.0, f"no dive: {start} to {flown[max(flown)]}"
    assert max(abs(now / then - 1) for now, then in zip(lens(camera), start)) < 1e-5, f"landed with {lens(camera)}"
    same("a dive", camera)
    action = drone.animation_data.action
    assert bpy.ops.er.bake_animation(start_frame=min(flown), end_frame=max(flown)) == {'FINISHED'}
    same("a dive, baked", bpy.context.object, whole=False)

    # A recording made before it was keyed
    fcurves = action.layers[0].strips[0].channelbags[0].fcurves
    for curve in [curve for curve in fcurves if curve.group.name == "Drone Camera"]:
        fcurves.remove(curve)
    camera.data.clip_start, camera.data.clip_end = 0.5, 500.0
    scene.frame_set(max(flown))
    assert (camera.data.clip_start, camera.data.clip_end) == (0.5, 500.0), "a recording without a lens clip sets one"


def baked():
    """Bake Animation is a step of its own to undo, and can be adjusted"""
    def kept(case, there=True):
        found = [obj.name for obj in bpy.data.objects if obj.name.startswith("Baked")]
        assert found == ["Baked Drone Camera"][:there], f"{case}: {found}"
        assert not there or sorted(keys(bpy.data.objects[found[0]])) == list(range(2, 31)), f"{case}: other keys"
        assert physics.Recording.of(bpy.context.scene.drone_rig.drone) is not None, f"{case}: the recording is gone"

    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.ops.er.add_to_scene()
    bpy.context.scene.flight_options.record = True
    step("a drone")
    fly(40)
    land()
    assert bpy.ops.er.bake_animation('EXEC_DEFAULT', True, start_frame=2, end_frame=30) == {'FINISHED'}
    adjusted()
    looked_after()
    kept("adjusted")
    bpy.data.objects["Baked Drone Camera"].data.lens = 99.0
    step("a lens")
    bpy.ops.ed.undo()
    kept("the change after it undone")
    bpy.ops.ed.undo()
    kept("undone", there=False)
    bpy.ops.ed.redo()
    kept("redone")
    print("RECORDED FLIGHT baked, adjusted, undone and redone")


def undo_and_redo():
    """The last flight undone, Fly pressed where it gets the maps ready and stops, and redone"""
    bpy.ops.ed.undo()
    features = flight.FlightFeatures
    start, features.start_core_flight = features.start_core_flight, lambda self, context: False
    assert bpy.ops.er.fly() == {'CANCELLED'}
    features.start_core_flight = start
    bpy.ops.ed.redo()


def flown_again(case, back):
    """A flight started close to the map just made, as in a file just opened, taken back (back()), and another from the
    same place: it starts, and draws what the first did"""
    # A flight's start builds the frames for 4 ms at most (parts.BUILD_BUDGET), its ticks the rest: how many levels it
    # drew went by the machine
    module("parts").settle.__defaults__ = (60.0, None, False)
    step("a map")
    module("surface").forget()
    pictures = []
    for again in (False, True):
        bpy.context.scene.drone_rig.drone.matrix_world = Matrix.Translation((16.9, 0.0, 0.0))
        bpy.context.view_layer.update()
        before = set(bpy.data.objects.keys())
        fly(0)
        land()
        found = next(obj for obj in bpy.context.scene.objects if "surface_state" in obj)
        pictures.append(sorted(len(obj.data.vertices) for obj in found.children if len(obj.data.vertices)))
        if not again:
            assert set(bpy.data.objects.keys()) - before, f"{case}: a flight made no level of its own to take back"
            back()
    print(f"RECORDED FLIGHT {case}: {len(pictures[1])} levels and floors drawn")
    assert pictures[0] == pictures[1], f"{case}: drawn otherwise: {pictures}"


bpy.context.scene.flight_options.record = False
step("before the last flights")
fly(5)
land()
bpy.ops.ed.undo()
tiled("a flight undone")
flown_again("another flight after one by a map undone", bpy.ops.ed.undo)
bpy.ops.ed.undo()
flown_again("another flight after one redone", undo_and_redo)

fly(5)
land()
with tempfile.TemporaryDirectory() as folder:
    saved = os.path.join(folder, "flown.blend")
    bpy.ops.wm.save_as_mainfile(filepath=saved)
    bpy.ops.wm.open_mainfile(filepath=saved)
tiled("a flight and another file")

bpy.ops.wm.read_homefile(use_factory_startup=True)
bpy.ops.er.add_to_scene()
moving_world()
linked()

bpy.ops.wm.read_homefile(use_factory_startup=True)
bpy.ops.er.add_to_scene()
bpy.context.scene.flight_options.record = True
step("a drone")
adjusting()
on_the_drone()
by_record_camera()
onto_a_linked_action()
saved_and_adjusted()
by_record_camera_again()
flight_after_flight()
played_on()

bpy.ops.wm.read_homefile(use_factory_startup=True)
bpy.ops.er.add_to_scene()
bpy.context.scene.flight_options.record = True
dive()
baked()
print("RECORDED FLIGHT PASS")

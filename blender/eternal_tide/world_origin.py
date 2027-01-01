"""Keep Drone at Origin: the scene's objects moved under the drone, so that it stays where float32 is fine enough for
its scale, and how far they've been moved (scene.drone_rig.world_offset).

A recorded flight is flown in a world that moves, so its replay moves the world too. The offset is keyed with what's
recorded, on every frame of it (OFFSET_PATH): on the Drone with its inputs (Record, physics.Recording), on the camera
with its place (Record Camera), and on a baked one (Bake Animation). Played back, the scene's objects are put where
the offset of that frame has them (replay()), so a recording put aside, or another one assigned, leaves nothing of
itself on them. Until 25 December 2026 every object of the scene was given keyframes of its own instead, which nothing
took away: they played on in the flights after it, the world jumping under the drone, and after Reset Locations. A
file with such keys is put right by its next flight, or by Reset Locations (adopt_left_keys()).
"""
import collections

import bpy
import numpy as np
from bpy_extras import anim_utils

from . import takes

# The scene's offset as a recording keys it on an object, in physics.DroneRecording
OFFSET_PATH = "drone_recording.world_offset"


def recorded_camera(scene):
    """The camera Record Camera keys (Camera Object), if there's one of that name"""
    return scene.objects.get(scene.flight_options.record_obj)


def world_objects(scene):
    """The top-level objects that move, through delta_location: all but the Drone and the recording camera, which follow
    the Drone_Camera, and the cameras recorded or baked earlier, whose places are in the world as it was then (one
    recorded earlier in this flight, too, whose keys aren't in the file yet)."""
    apart = (scene.drone_rig.drone, recorded_camera(scene))
    return [obj for obj in scene.objects
            if not obj.parent and obj not in apart and offset_curves(obj) is None and not takes.recorded_on(obj)]


def move_to(scene, offset):
    """Move the scene so that offset is how far it's moved in all, and return by how much that is (a vector the scene
    moved by minus). Objects move through delta_location, which Blender adds on top of location, so their own transforms
    and animation are left alone. The Drone and the recording camera move through location instead, since setting their
    matrix_world (as flying and recording do) would cancel out a delta."""
    drone_rig = scene.drone_rig
    old_offset = drone_rig.world_offset[:]
    drone_rig.world_offset = offset

    # world_offset is float32, so move everything by the amount it actually changed after rounding, or the Drone would
    # hop relative to the objects around it. Python floats, since mathutils vectors are float32 too.
    shift = [new - old for new, old in zip(drone_rig.world_offset, old_offset)]
    if not any(shift):
        return shift

    for obj in world_objects(scene):
        if obj.library is None:
            obj.delta_location = [delta - s for delta, s in zip(obj.delta_location, shift)]
    move_linked()
    for obj in (drone_rig.drone, recorded_camera(scene)):
        if obj and not obj.parent:
            obj.location = [loc - s for loc, s in zip(obj.location, shift)]
    return shift


# Of each object linked from a library, by its session_uid: its delta location as the library has it, and as
# move_linked() has set it
_linked = {}


def move_linked():
    """The objects linked from a library put where the scenes' offsets have them (the sum, for one in several scenes, as
    it is for the file's own; but two alike count once, a linked copy of a scene has the other's). No file but theirs
    keeps where they are, and no undo step: they come as their library has them, whatever the offset that's kept with
    the scene. (Until 27 December 2026 a linked object stood as far from the others as they had been moved, in a file
    saved after a flight, and after an undo of one.)"""
    offsets = {}
    for scene in bpy.data.scenes:
        # (a linked scene's objects are where its own file has moved them)
        if scene.library is None and any(obj.library is not None for obj in scene.objects):
            for obj in world_objects(scene):
                if obj.library is not None:
                    offsets.setdefault(obj, set()).add(scene.drone_rig.world_offset[:])
    for obj, moved in offsets.items():
        own, was = _linked.get(obj.session_uid, (None, None))
        now = obj.delta_location[:]
        if now != was:
            # (as it's read, for the first time or again)
            own = now
        if any(map(any, moved)) or now != own:
            obj.delta_location = [delta - sum(offset) for delta, *offset in zip(own, *moved)]
            _linked[obj.session_uid] = own, obj.delta_location[:]


@bpy.app.handlers.persistent
def after_read(_file=None, _depsgraph=None):
    """The scenes read from a file, or taken back by an undo; or something linked into one"""
    move_linked()


HANDLERS = ("load_post", "undo_post", "redo_post", "blend_import_post")


def register():
    unregister()
    for name in HANDLERS:
        getattr(bpy.app.handlers, name).append(after_read)


def unregister():
    for name in HANDLERS:
        handlers = getattr(bpy.app.handlers, name)
        for handler in [handler for handler in handlers if getattr(handler, "__module__", "") == __name__]:
            handlers.remove(handler)


# ----- recorded and replayed -----

def fcurves_of(obj, make=False):
    """The F-curves of the object's own action (its slot's), or None if it has none; made if asked for"""
    animation = obj.animation_data
    if animation is None or animation.action is None or animation.action_slot is None:
        return None
    if make:
        return anim_utils.action_ensure_channelbag_for_slot(animation.action, animation.action_slot).fcurves
    channelbag = anim_utils.action_get_channelbag_for_slot(animation.action, animation.action_slot)
    return None if channelbag is None else channelbag.fcurves


def offset_curves(obj):
    """The offset's three F-curves among the object's, or None for one with nothing recorded, or recorded without"""
    fcurves = fcurves_of(obj) if obj is not None else None
    if fcurves is None:
        return None
    curves = [fcurves.find(OFFSET_PATH, index=axis) for axis in range(3)]
    return None if None in curves else curves


def replayed(scene):
    """What's replayed of the offset: that of the scene's camera, if it was recorded or baked, else the Drone's
    recording's, else the camera's that Record Camera keys. None for none."""
    for obj in (scene.camera, scene.drone_rig.drone, recorded_camera(scene)):
        curves = offset_curves(obj)
        if curves is not None:
            return curves
    return None


def replay(scene):
    """The scene moved to where it was on this frame of the recording that's played back, if there is one"""
    curves = replayed(scene)
    if curves is not None:
        move_to(scene, [curve.evaluate(scene.frame_current_final) for curve in curves])


def key_offsets(obj, offsets):
    """Key offsets ({frame: offset}) on obj, whose place on those frames is in a world so far moved"""
    fcurves = fcurves_of(obj, make=True)
    for axis in range(3):
        curve = fcurves.find(OFFSET_PATH, index=axis) or fcurves.new(OFFSET_PATH, index=axis, group_name="World Offset")
        for frame, offset in offsets.items():
            curve.keyframe_points.insert(frame, offset[axis], options={'FAST'}).interpolation = 'LINEAR'
        curve.update()


# ----- keys left by older versions -----

def left_keys(obj):
    """The object's delta location keys, {frame: (x, y, z)}, if they're like those a recorded flight gave every object
    until 25 December 2026: all three axes on the same frames, the first two frames in a row (the one before the
    world's move, and the move's). None otherwise."""
    fcurves = fcurves_of(obj) if obj.library is None else None
    curves = [fcurves.find("delta_location", index=axis) for axis in range(3)] if fcurves is not None else [None]
    if None in curves:
        return None
    axes = [{point.co.x: point.co.y for point in curve.keyframe_points} for curve in curves]
    frames = sorted(axes[0])
    if len(frames) < 2 or frames[1] != frames[0] + 1 or any(sorted(axis) != frames for axis in axes):
        return None
    return {frame: tuple(axis[frame] for axis in axes) for frame in frames}


def moved_alike(keys, others):
    """Whether keys (left_keys()) are of the same moves as others: on frames of theirs, as far from one to the next"""
    if not keys.keys() <= others.keys():
        return False
    apart = np.array([keys[frame] for frame in keys]) - np.array([others[frame] for frame in keys])
    most = max(abs(x) for value in others.values() for x in value)
    return bool(np.ptp(apart, axis=0).max() <= 4 * np.spacing(np.float32(most)))


def adopt_left_keys(scene):
    """The keys an older version's recorded flights left on the scene's objects taken off them, everything staying where
    it's seen now. What they said of the world's moves is keyed on what was recorded with them instead: the Drone's
    recording, and the cameras Record Camera keyed or Bake Animation made."""
    left = {obj: keys for obj in world_objects(scene) if (keys := left_keys(obj)) is not None}
    if not left:
        return
    # Most objects have no delta location of their own: the moves are theirs, the longest there are
    longest = max(len(keys) for keys in left.values())
    alike = collections.Counter(tuple(keys.items()) for keys in left.values() if len(keys) == longest)
    moves = dict(alike.most_common(1)[0][0])
    seen = next(obj for obj, keys in left.items() if keys == moves)
    scene.drone_rig.world_offset = [-x for x in seen.delta_location]
    left = [obj for obj, keys in left.items() if moved_alike(keys, moves)]
    for obj in left:
        fcurves = fcurves_of(obj)
        for axis in range(3):
            fcurves.remove(fcurves.find("delta_location", index=axis))
        if not len(fcurves):
            action, obj.animation_data.action = obj.animation_data.action, None
            if not action.users:
                bpy.data.actions.remove(action)

    offsets = {frame: [-x for x in value] for frame, value in moves.items()}
    for obj in scene.objects:
        fcurves = fcurves_of(obj) if obj == scene.drone_rig.drone or obj.type == 'CAMERA' else None
        if fcurves is not None and obj not in left and fcurves.find("location") and offset_curves(obj) is None:
            key_offsets(obj, offsets)

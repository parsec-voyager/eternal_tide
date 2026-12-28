"""Record Camera: a flight's camera keyed on an object of the user's own (Camera Object), a take like Record's (takes.py).

Every frame flown the object is put where the drone's camera is (CameraTake.key()), and its keys are gathered in memory:
its transform, how far Keep Drone at Origin has moved the world (world_origin.py), and a camera's lens and clip on its
data. They're put into the object's own action as the flight lands. What was keyed there before stays, but for the frames
flown. Until 27 December 2026 each frame's keys were put into the file at once, which got slower the longer the flight
was; an undo that Adjust Last Operation makes lost them for good; and a camera in Quaternion or Axis Angle rotation kept
its old angle, while a parented one was keyed as if it had no parent. Until 28 December 2026 a camera animated by an action
of a linked file's lost that animation: it had a new action in its place, and after a save in flight none.
"""
import array
import math
import secrets

import bpy
from bpy_extras import anim_utils
from mathutils import Quaternion

from . import physics
from . import takes
from . import world_origin

# On an action, the marks of the takes put into it
MARKS = "eternal_tide_takes"


def of(obj, scene):
    """The take in the air that's keyed on obj, a new one if there's none"""
    for take in takes.flown:
        if isinstance(take, CameraTake) and take.object_uid == obj.session_uid:
            return take
    take = CameraTake(obj, scene)
    take.start()
    return take


def land():
    """The flight's over: its takes put into the file"""
    for take in list(takes.flown):
        if isinstance(take, CameraTake):
            take.land()


def near(rotation, last):
    """A rotation as an object keeps it, Euler angles, a quaternion or an axis and angle, told so that it's nearest to
    the last one (None for the first): the same turn a full circle on, or the other way about, plays back as a spin
    between the two frames"""
    if last is None:
        return rotation
    if len(rotation) == 3:
        rotation.make_compatible(last)
    elif isinstance(rotation, Quaternion):
        if rotation.dot(last) < 0.0:
            rotation.negate()
    else:
        angle, axis = rotation[0], rotation[1:]
        if sum(a * b for a, b in zip(axis, last[1:])) < 0.0:
            angle, axis = -angle, [-a for a in axis]
        rotation = [angle + math.tau * round((last[0] - angle) / math.tau), *axis]
    return rotation


class CameraTake(takes.Take):
    """A flight being recorded on an object"""

    def __init__(self, obj, scene):
        self.object_uid, self.scene_uid = obj.session_uid, scene.session_uid
        # (what an object added again, by an operation run again, is found by, and whether the file has the take)
        self.name, self.mark = obj.name, secrets.randbits(31)
        self.object_track, self.data_track = takes.Track(), takes.Track()
        self.last_frame, self.rotation, self._written = scene.frame_current, None, None
        self.delta = obj.delta_location.copy()

    def key(self, obj, at, matrix, camera, offset):
        """obj put at matrix in the world, with camera's lens, and keyed at frame at, in a world that's moved by offset"""
        self.last_frame = max(self.last_frame, at)
        # Blender works out its own transforms from its parent, its delta transforms and its rotation mode. (On the
        # evaluated object: a parent's vertices are only there)
        path = physics.transform_path(obj)
        worked_out = obj.evaluated_get(bpy.context.view_layer.depsgraph)
        worked_out.matrix_world = matrix
        obj.location, obj.scale = worked_out.location, worked_out.scale
        rotation = getattr(worked_out, path)
        setattr(obj, path, rotation)
        self.rotation = near(rotation.copy() if hasattr(rotation, "copy") else list(rotation),
                             self.rotation if self.rotation is None or len(self.rotation) == len(rotation) else None)
        for data_path, values in (("location", obj.location), (path, self.rotation), ("scale", obj.scale)):
            for index, value in enumerate(values):
                self.object_track.key(data_path, index, at, value, "Object Transforms")
        for index, value in enumerate(offset):
            self.object_track.key(world_origin.OFFSET_PATH, index, at, value, "World Offset")
        if obj.type == 'CAMERA' and obj.data.is_editable:
            for name in ("lens", "clip_start", "clip_end"):
                setattr(obj.data, name, getattr(camera.data, name))
                self.data_track.key(name, 0, at, getattr(camera.data, name), "Camera")

    def put(self):
        """Into the object's own action. An object that's gone (deleted in flight, or added again under another name)
        leaves its take in the file in an action of its own, to assign by hand."""
        obj = takes.by_uid(bpy.data.objects, self.object_uid) or bpy.data.objects.get(self.name)
        data, self._written = None, []
        if obj is not None:
            self.object_uid = obj.session_uid
            data = obj.data if obj.type == 'CAMERA' and obj.data.is_editable else None
            # (an undo may have taken back a move of the world, which it was keyed over: it goes where it was flown)
            for index, moved in enumerate(self.delta - obj.delta_location):
                values = self.object_track.curves["location", index][1]
                values[:] = array.array("f", (value + moved for value in values))
            self.delta = obj.delta_location.copy()
        for datablock, kind, track in ((obj, 'OBJECT', self.object_track), (data, 'CAMERA', self.data_track)):
            if track.curves:
                animation = datablock.animation_data if datablock else None
                had = (animation.action, animation.action_slot) if animation else (None, None)
                action, made, fcurves, before = put_track(datablock, kind, self.name, track)
                self._written.append((track, action if made else None, fcurves, before, datablock, *had))
                if track is self.object_track:
                    # (those of the takes that an undo could still ask of)
                    marks = {take.mark for take in takes.landed if isinstance(take, CameraTake)}
                    action[MARKS] = [*marks.intersection(action.get(MARKS, ())), self.mark]
        if self not in takes.flown:
            # (landed, it's never taken out again: what was keyed there before was kept with each take, all of the ones
            # before it on that camera too, till another file was opened. 28 December 2026)
            self._written = None

    def take_out(self):
        for track, made, fcurves, before, datablock, action, slot in self._written or ():
            if made is not None:
                bpy.data.actions.remove(made)
                if action is not None:
                    datablock.animation_data.action, datablock.animation_data.action_slot = action, slot
            else:
                track.unwrite(fcurves, before)
        self._written = None
        # Nor does an action say it has the take. (One that was the camera's before did, from a file saved in flight on:
        # an undo to a step of the flight's then found the take in the file, which had none of its keys, and it was gone
        # for good, till 28 December 2026)
        for action in bpy.data.actions:
            if self.mark in action.get(MARKS, ()):
                action[MARKS] = [mark for mark in action[MARKS] if mark != self.mark]

    def in_file(self):
        return any(self.mark in action.get(MARKS, ()) for action in bpy.data.actions)

    def show(self):
        """The timeline long enough for it"""
        scene = takes.by_uid(bpy.data.scenes, self.scene_uid)
        if scene is not None:
            takes.make_room(scene, self.last_frame)


def put_track(datablock, kind, name, track):
    """The track put into the action that datablock has, or into a new one, a copy of what it has if that's a linked
    file's, which can't be keyed: (the action, whether it's new, its F-curves, what they held: Track.write()). kind: what
    the datablock is, name: what a new action is named by with no datablock (None)"""
    animation = datablock and (datablock.animation_data or datablock.animation_data_create())
    action = animation and animation.action
    slot = animation and animation.action_slot
    made = action is None or not action.is_editable
    if action is None:
        action = bpy.data.actions.new(f"{datablock.name if datablock else name}Action")
    elif made:
        action = action.copy()
        slot = slot and action.slots[slot.identifier]
    if slot is None:
        slot = action.slots.new(kind, datablock.name if datablock else name)
    if datablock is None:
        action.use_fake_user = True
    elif slot != animation.action_slot or made:
        animation.action = action
        animation.action_slot = slot
    fcurves = anim_utils.action_ensure_channelbag_for_slot(action, slot).fcurves
    if animation and blended(animation):
        return action, made, fcurves, key_blended(datablock, fcurves, track)
    return action, made, fcurves, track.write(fcurves)


def blended(animation):
    """Whether a key in the action isn't the value it plays as, for the NLA's strips below it, or on another frame, for
    being a strip itself that's edited in place"""
    return animation.use_tweak_mode or bool(
        animation.use_nla and animation.nla_tracks and animation.action_influence > 0.0
        and (animation.action_blend_type != 'REPLACE' or animation.action_influence < 1.0))


def key_blended(datablock, fcurves, track):
    """The track keyed by Blender's own operation a frame at a time, which works out what to key for it to play as
    recorded: slow for a long flight. Returns what the F-curves held."""
    before, paths = track.held(fcurves), {}
    for data_path, _index in track.curves:
        paths[data_path] = paths.get(data_path, 0) + 1
    for data_path, size in paths.items():
        owner, _dot, name = data_path.rpartition(".")
        owner = datablock.path_resolve(owner) if owner else datablock
        curves = [track.curves[data_path, index] for index in range(size)]
        for at, *values in zip(curves[0][0], *(curve[1] for curve in curves)):
            setattr(owner, name, values if size > 1 else values[0])
            datablock.keyframe_insert(data_path, frame=at, group=curves[0][2])
    return before

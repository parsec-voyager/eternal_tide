"""What a flight records, a take: its keys gathered in memory while it's flown (Track), put into the file's F-curves all
at once as it lands, and kept in memory after that as well.

At once, because a key inserted into an F-curve costs more the longer the curve is: a frame's keys took 0.6 ms after a
minute, and 7.8 ms after six (until 27 December 2026).

In memory as well, for what undo can do. A landed flight is in the undo step of its landing (airborne.Flight.land()),
and in none before it. A number changed in the panel Adjust Last Operation, of an object added before the flight say,
has Blender go back to before that object, add it again, and drop every step after it: until 27 December 2026 the
recording was gone for good. Such a take is put into the file again (put_back()), in an undo step again. One that a plain
undo took back isn't: a redo brings it back.
"""
import array

import bpy
import numpy as np

# The takes being flown; those landed since the file was opened, the first first; and those of them that were in the file
# before the undos put_back() hasn't looked at yet
flown, landed, _before = [], [], []


class Track:
    """The keys recorded for one datablock, by F-curve ((data path, index)): (frames, values, group, interpolation)"""

    def __init__(self):
        self.curves = {}

    def key(self, data_path, index, at, value, group, interpolation='LINEAR'):
        """value at frame at, in place of one just recorded there"""
        curve = self.curves.get((data_path, index))
        if curve is None:
            curve = self.curves[data_path, index] = array.array("f"), array.array("f"), group, interpolation
        frames, values = curve[:2]
        if frames and frames[-1] == at:
            values[-1] = value
        else:
            frames.append(at)
            values.append(value)

    def write(self, fcurves):
        """The keys as new F-curves of an action's (a channelbag's fcurves)"""
        linear = bpy.types.Keyframe.bl_rna.properties["interpolation"].enum_items
        for (data_path, index), (frames, values, group, interpolation) in self.curves.items():
            # In the frames' order, the last one recorded on a frame: the timeline may have been set back by hand
            at, last = np.unique(np.array(frames)[::-1], return_index=True)
            points = np.stack((at, np.array(values)[::-1][last]), axis=1)
            fcurve = fcurves.new(data_path, index=index, group_name=group)
            fcurve.keyframe_points.add(len(points))
            fcurve.keyframe_points.foreach_set("co", points.ravel())
            fcurve.keyframe_points.foreach_set("interpolation",
                                               np.full(len(points), linear[interpolation].value, dtype=np.int32))
            fcurve.update()


class Take:
    """A flight's recording, from its start (start()) to its landing (land())"""

    def put(self):
        """The take written into the file"""
        raise NotImplementedError

    def take_out(self):
        """And taken out of it again, the flight still in the air"""
        raise NotImplementedError

    def in_file(self):
        """Whether the file has it"""
        raise NotImplementedError

    def show(self):
        """The scene got ready to play it back"""

    def start(self):
        flown.append(self)

    def land(self):
        """The flight's over: the take put into the file"""
        flown.remove(self)
        landed.append(self)
        self.put()
        self.show()


def by_uid(datablocks, uid):
    """The one of datablocks (bpy.data.objects, ...) whose session_uid is uid, None if there's none: the same after an
    undo, and under another name"""
    return next((found for found in datablocks if found.session_uid == uid), None)


def make_room(scene, at):
    """The timeline goes on past frame at: its End, and the preview range's if that's on, are at least the frame after
    it"""
    after = at + 1
    if scene.frame_end < after:
        scene.frame_end = after
    if scene.use_preview_range and scene.frame_preview_end < after:
        scene.frame_preview_end = after


@bpy.app.handlers.persistent
def before_undo(_scene=None, _depsgraph=None):
    """(After airborne.land_before_undo(), which lands a flight that's in the air: registration.py's order)"""
    _before.extend(take for take in landed if take not in _before and take.in_file())


@bpy.app.handlers.persistent
def after_undo(_scene=None, _depsgraph=None):
    """What has become of the takes is looked at once Blender has done all it's doing: the operation run again comes after
    the undo, and is told to no one"""
    if _before and not bpy.app.timers.is_registered(put_back):
        bpy.app.timers.register(put_back)


def put_back():
    """The takes that an undo took out of the file put into it again, if nothing is left to redo that would bring them
    back: the operation before the flight was run again. The flight's step then comes after that operation's, and an undo
    takes it back as after the landing."""
    lost = [take for take in landed if take in _before and not take.in_file()]
    _before.clear()
    windows = bpy.context.window_manager.windows
    if not lost or not windows:
        return
    # (a timer has no window, and no undo or redo goes without)
    with bpy.context.temp_override(window=windows[0]):
        if bpy.ops.ed.redo.poll():
            return
        for take in lost:
            take.put()
        lost[-1].show()
        bpy.ops.ed.undo_push(message="Fly")


@bpy.app.handlers.persistent
def before_save(_path=None):
    """A file saved in flight has what's recorded so far"""
    for take in flown:
        take.put()


@bpy.app.handlers.persistent
def after_save(_path=None):
    """Its keys would hold the drone in place in the air"""
    for take in flown:
        take.take_out()


@bpy.app.handlers.persistent
def after_load(_path=None):
    """Another file's takes aren't this one's"""
    landed.clear()
    _before.clear()


# (none at a redo: what that takes out of the file was deleted)
HANDLERS = (("undo_pre", before_undo), ("undo_post", after_undo), ("save_pre", before_save), ("save_post", after_save),
            ("save_post_fail", after_save), ("load_post", after_load))


def register():
    for name, handler in HANDLERS:
        if handler not in getattr(bpy.app.handlers, name):
            getattr(bpy.app.handlers, name).append(handler)


def unregister():
    for name, handler in HANDLERS:
        if handler in getattr(bpy.app.handlers, name):
            getattr(bpy.app.handlers, name).remove(handler)
    if bpy.app.timers.is_registered(put_back):
        bpy.app.timers.unregister(put_back)
    after_load()

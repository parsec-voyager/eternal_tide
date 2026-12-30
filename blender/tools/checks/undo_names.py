"""Objects that name each other (constraints, parents, a collection's), in a file opened from disk: the last few deleted,
an undo step each, then undone and redone back and forth. Does each name what it did at that step? And does an undo keep
what Blender's own does: the 3D cursor, the tool settings, where each object is, Edit Mode's selection? 5 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/undo_names.py [-- blender]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>.) Until 5.4
Blender's own undo mixes them up here, or crashes: map_objects.before_undo() says why, and has it read the whole file.
With `-- blender` that's left out, to see the fault itself: in 12 of 12 runs on GitHub's Linux, and in 12 of 12 on its
Mac. (It hangs on what lies where in memory: in Blender as a Python module about half the runs go right.) In a new file
it's seldom: only what was read from a file, or by an undo, leaves a place that the next read can take.
Prints UNDO NAMES PASS, or what's named wrong."""
import os
import sys
import tempfile

import bmesh
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from hand_flown import module  # noqa: E402

map_objects = module("map_objects")
OBJECTS, DELETED, ROUNDS = 40, 12, 4


def named():
    """What each object names, and what each collection holds, by name"""
    found = {}
    for obj in bpy.data.objects:
        names = [constraint.target and constraint.target.name for constraint in obj.constraints]
        found[obj.name] = names + [obj.parent and obj.parent.name]
    for collection in (bpy.context.scene.collection, *bpy.data.collections):
        found[collection.name] = [[each.name for each in held] for held in (collection.children, collection.objects)]
    return found


def made(path):
    """The file: a drone, and objects that each have a constraint to every one after it by name, and are parented to one.
    (An undo reads them by name, so those that name a deleted one are read before it's there again)"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.ops.er.add_to_scene()
    held = bpy.data.collections.new("Held")
    bpy.context.scene.collection.children.link(held)
    objects = [bpy.data.objects.new(f"Object {k:02}", None) for k in range(OBJECTS)]
    for k, obj in enumerate(objects):
        held.objects.link(obj)
        for other in objects[k + 1:]:
            obj.constraints.new('COPY_ROTATION').target = other
        obj.parent = objects[-1 - k % DELETED] if k < OBJECTS - DELETED else None
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.wm.open_mainfile(filepath=path)


def wrong():
    """What was named wrong after an undo or a redo, back and forth over the deletes"""
    bpy.context.view_layer.update()
    bpy.ops.ed.undo_push(message="opened")
    states, found = [named()], []
    for k in range(DELETED):
        bpy.data.objects.remove(bpy.data.objects[f"Object {OBJECTS - 1 - k:02}"])
        bpy.context.view_layer.update()
        bpy.ops.ed.undo_push(message="deleted")
        states.append(named())
    for k in (*reversed(range(DELETED)), *range(1, DELETED + 1)) * ROUNDS:
        go = bpy.ops.ed.undo if named().keys() < states[k].keys() else bpy.ops.ed.redo
        assert go() == {'FINISHED'}
        bpy.context.view_layer.update()
        now = named()
        found += [f"{go.idname_py()}, {k} deleted: {name} names {was} where it named {is_now}"
                  for name, names in states[k].items() for is_now, was in zip(names, now[name]) if was != is_now]
    return found


def lost():
    """What an undo took back that makes no step of its own, or left without a place in the world. The cursor or a tool
    may have been set since the step, for the operation that's adjusted next"""
    scene = bpy.context.scene
    bpy.data.objects["Drone"].location.x += 1.0
    bpy.context.view_layer.update()
    bpy.ops.ed.undo_push(message="moved")
    cursor, tools = scene.cursor, scene.tool_settings
    cursor.location, cursor.rotation_mode, cursor.rotation_axis_angle = (1.0, 2.0, 3.0), 'AXIS_ANGLE', (1.0, 0.6, 0.0, 0.8)
    tools.use_snap = tools.use_keyframe_insert_auto = True
    tools.snap_elements, tools.transform_pivot_point = {'EDGE', 'FACE'}, 'CURSOR'
    tools.proportional_size, tools.sculpt.unified_paint_settings.size = 7.0, 77
    before = [map_objects.settings(each) for each in (cursor, tools)]
    places = {name: bpy.data.objects[name].matrix_world.copy() for name in ("Camera", "Light")}
    found = []

    def undone(*_):
        """(as the operation finds it that's adjusted: made again at once after the undo)"""
        found.extend(f"{name} is elsewhere" for name in places if bpy.data.objects[name].matrix_world != places[name])

    bpy.app.handlers.undo_post.append(undone)
    assert bpy.ops.ed.undo() == {'FINISHED'}
    scene = bpy.context.scene
    after = [map_objects.settings(each) for each in (scene.cursor, scene.tool_settings)]
    return found + [f"{a} was {b}" for a, b in zip(after, before) if a != b]


def edited():
    """What an undo in Edit Mode, of a change from vertices to faces, does to the vertices picked before it. (Which of
    them are picked is a tool setting, and a step of Edit Mode has its own)"""
    bpy.ops.mesh.primitive_uv_sphere_add()
    bpy.ops.ed.undo_push(message="a sphere")
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.ed.undo_push(message="edited")

    def picked():
        mesh = bmesh.from_edit_mesh(bpy.context.object.data)
        return mesh.select_mode, [vertex.index for vertex in mesh.verts if vertex.select]

    bpy.ops.mesh.select_all(action='DESELECT')
    mesh = bmesh.from_edit_mesh(bpy.context.object.data)
    for vertex in list(mesh.verts)[:25:3]:
        vertex.select = True
    bmesh.update_edit_mesh(bpy.context.object.data)
    bpy.ops.ed.undo_push(message="some picked")
    before = picked()
    bpy.ops.mesh.select_mode(type='FACE')
    bpy.ops.ed.undo_push(message="faces")
    assert picked() != before and bpy.ops.ed.undo() == {'FINISHED'}
    after = picked()
    bpy.ops.object.mode_set(mode='OBJECT')
    return [] if after == before else [f"picked in Edit Mode: {after}, not {before}"]


if sys.argv[-1] == "blender":
    for name in ("undo_pre", "redo_pre"):
        getattr(bpy.app.handlers, name).remove(map_objects.before_undo)
with tempfile.TemporaryDirectory() as folder:
    made(os.path.join(folder, "names.blend"))
    found = wrong()
    assert not found, f"{len(found)} named wrong: {found[0]}"
    found = lost() + edited()
    assert not found, f"{len(found)} not kept: {found[0]}"
print("UNDO NAMES PASS")

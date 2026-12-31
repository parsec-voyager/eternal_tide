"""The life of a map made by Tile Selected Object: made, renamed, appended, duplicated, saved, undone, deleted, removed.
Is it one whole map at each step, and is nothing of it left after? 45 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/map_life.py [-- <a case's function>]

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). Each case
starts from Blender's startup scene with a drone.
- One whole map (whole()): one floor, frames and levels drawn, all named for it, their drivers running.
- Nothing left (file()): the objects, meshes, collections and texts, what's hidden, and the selection as before.
Until 25 December 2026 a renamed or appended map had its old picture beside it for good, a deleted one left its frames
standing, unselectable, and a tiling that failed late left the object hidden and half a map; a file with a map in it
weighed some 30 MB; and with one of a map's own objects deleted in the Outliner no flight started till an undo.
Prints a MAP LIFE line a case, then MAP LIFE PASS; an assertion fails otherwise."""
import contextlib
import os
import sys
import tempfile
import time

import bpy
import numpy as np
from mathutils import Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hand_flown  # noqa: E402
from hand_flown import module  # noqa: E402

map_objects, parts, sphere, surface, tile_object = (module(name) for name in
                                                    ("map_objects", "parts", "sphere", "surface", "tile_object"))
FOLDER = tempfile.TemporaryDirectory()
# (all that's to be drawn is, however slow the machine)
parts.settle.__defaults__ = (60.0, None, False)


def new_file():
    """Blender's startup scene (its Cube selected) with a drone"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    bpy.ops.er.add_to_scene()
    bpy.data.objects["Drone"].location = (0.0, -10.0, 0.0)
    cube = select(bpy.data.objects["Cube"])
    bpy.ops.ed.undo_push(message="a new file")
    return cube


def select(*objects):
    for obj in bpy.context.view_layer.objects:
        obj.select_set(obj in objects)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.context.view_layer.update()
    return objects[0]


def tile(obj=None, **settings):
    """The selected object, or obj, tiled by the button: its map"""
    if obj is not None:
        select(obj)
    assert bpy.ops.er.tile_object('EXEC_DEFAULT', True, **{"tiles": 100, **settings}) == {'FINISHED'}
    return bpy.context.object


def settle(obj):
    """obj as a flight's start leaves it"""
    eye = bpy.data.objects["Drone_Camera"].matrix_world.translation
    surface.settle(obj, eye)
    parts.settle(obj, eye)
    bpy.context.view_layer.update()


def drawn():
    """What of any map is drawn, seen or not"""
    return [obj for obj in bpy.data.objects if map_objects.is_drawn(obj) and obj.users_collection
            and len(obj.data.vertices)]


def whole(obj, maps=1, collections=1):
    """Whether obj is one whole map, and the file has so many, and so many collections of the user's"""
    mine = {kind: [child for child in obj.children if kind in child] for kind in map_objects.KINDS}
    assert len(mine[map_objects.FLOOR]) == 1, f"{obj.name} has {len(mine[map_objects.FLOOR])} floors"
    seen = {kind: [child for child in found if len(child.data.vertices)] for kind, found in mine.items()}
    for kind in (map_objects.FLOOR, map_objects.DESIGN, map_objects.FRAMES):
        assert seen[kind], f"{obj.name}: nothing drawn of {kind}"
    count = parts.setting(obj[parts.PROPERTY], "count")
    assert len(mine[map_objects.FRAMES]) == count, f"{obj.name}: {len(mine[map_objects.FRAMES])} frames, not {count}"
    surface.flown_of(obj)
    for kind, found in mine.items():
        for child in found:
            assert child[kind] == obj.name and child.name.startswith(obj.name), \
                f"{child.name} is named for {child[kind]}, not {obj.name}"
            assert child["scaling_target"] == obj, child.name
            curves = child.animation_data.drivers if child.animation_data else ()
            assert all(curve.driver.is_valid for curve in curves), f"{child.name}'s drivers are off"
    pieces = {parts.pieces_instanced(child) for child in mine[map_objects.FRAMES]}
    assert len(pieces) == 1 and None not in pieces, f"{obj.name}'s frames instance {pieces}"
    groups = {child.modifiers[parts.MODIFIER].node_group for child in mine[map_objects.FRAMES]}
    assert groups == {parts.node_group()}, f"{obj.name}'s frames are instanced by {groups}"
    assert len(bpy.data.collections) == collections + maps, [c.name for c in bpy.data.collections]
    found = {child.parent for child in drawn()}
    assert len(found) == maps and obj in found, f"drawn: {found}"


def file():
    """The file, as far as a map changes it"""
    layer = bpy.context.view_layer
    return {"objects": {obj.name: (obj.hide_render, obj.hide_viewport, obj.name in layer.objects and obj.hide_get(),
                                   tuple(sorted(c.name for c in obj.users_collection)), obj.parent and obj.parent.name,
                                   tuple(round(x, 5) for x in obj.matrix_world.translation))
                        for obj in bpy.data.objects},
            "meshes": {mesh.name for mesh in bpy.data.meshes if mesh.users},
            "collections": {collection.name for collection in bpy.data.collections},
            "texts": {text.name for text in bpy.data.texts} - {"default_config"},
            "selected": ({obj.name for obj in bpy.context.selected_objects},
                         layer.objects.active.name if layer.objects.active else None)}


def same(before, but=()):
    after = file()
    for what in before:
        if what not in but:
            assert after[what] == before[what], f"{what}: {before[what]}\n  now {after[what]}"


def said(case):
    print(f"MAP LIFE {case}: as it should be")


def refused(**settings):
    """What Tile Selected Object says when it fails"""
    try:
        bpy.ops.er.tile_object('EXEC_DEFAULT', True, tiles=100, **settings)
    except RuntimeError as error:
        return str(error)
    raise AssertionError(f"{settings}: tiled")


@contextlib.contextmanager
def failing(owner, name, error):
    """owner's name raising error once it has done its work"""
    works = getattr(owner, name)

    def fails(*values, **named):
        works(*values, **named)
        raise error

    setattr(owner, name, fails)
    try:
        yield
    finally:
        setattr(owner, name, works)


def saved_and_opened(name="map.blend"):
    path = os.path.join(FOLDER.name, name)
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.wm.open_mainfile(filepath=path)
    return path


def undone(steps=1):
    for _ in range(steps):
        assert bpy.ops.ed.undo() == {'FINISHED'}
    bpy.context.view_layer.update()


def made_and_removed():
    new_file()
    before = file()
    obj = tile()
    whole(obj)
    assert bpy.data.objects["Cube"].hide_get() and bpy.data.objects["Cube"].hide_render
    # (picked by its floor, as a click in the view does)
    select(next(child for child in obj.children if map_objects.FLOOR in child))
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    same(before)
    undone()
    settle(bpy.data.objects["Cube Map"])
    whole(bpy.data.objects["Cube Map"])
    said("tiled, removed, and the removal undone")


def fails_halfway():
    for owner, name, error in ((surface, "settle", RuntimeError("made to fail by the check")),
                               (parts, "settle", ValueError("made to fail by the check")),
                               (tile_object, "show_map", RuntimeError("made to fail by the check"))):
        new_file()
        before = file()
        with failing(owner, name, error):
            assert "made to fail" in refused()
        same(before)
    # (the engine, before anything is in the scene)
    new_file()
    before = file()
    with failing(surface, "flown_of", ValueError("made to fail by the check")):
        assert "made to fail" in refused()
        assert "made to fail" in refused(factor=3), "made flat, it's refused too"
    same(before)
    whole(tile())
    said("a tiling that fails late")


def open_edges():
    """Smooth surfaces that the engine can't split so: flat faces in their place"""
    for shape in ("plane", "monkey"):
        for settings in ({"floor": "penrose"}, {"factor": 3}, {"factor": 5}):
            if shape == "monkey" and settings.get("factor") == 5:
                continue
            new_file()
            bpy.data.objects["Drone"].location = (0.0, -1.0, 3.0)
            if shape == "plane":
                bpy.ops.mesh.primitive_plane_add(size=4)
            else:
                bpy.ops.mesh.primitive_monkey_add(size=4)
            obj = tile(layout_kind='FACES' if shape == "monkey" else 'QUADS', tiles=900, **settings)
            assert obj[surface.PROPERTY]["chart"] == "bilinear", f"{shape}, {settings}: smooth"
            settle(obj)
            whole(obj)
            hand_flown.fly(10)
            hand_flown.land()
    said("open edges with a Penrose floor or Split 3")


def collections():
    """An object in two collections, the first of them one where a map would be hidden, or couldn't be selected"""
    for case in ("excluded", "hidden", "another scene's", "a hidden one's child"):
        cube = new_file()
        first = bpy.data.collections.new("A first")
        above = bpy.context.scene.collection
        if case == "another scene's":
            above = bpy.data.scenes.new("Other").collection
        elif case == "a hidden one's child":
            above = bpy.data.collections.new("Above")
            bpy.context.scene.collection.children.link(above)
        above.children.link(first)
        first.objects.link(cube)
        assert cube.users_collection[0] == first, "it isn't the first"
        layer = bpy.context.view_layer.layer_collection
        if case == "excluded":
            layer.children[first.name].exclude = True
        elif case == "hidden":
            layer.children[first.name].hide_viewport = True
        elif case == "a hidden one's child":
            above.hide_viewport = True
        select(cube)
        obj = tile()
        assert [c.name for c in obj.users_collection] == ["Collection"], f"{case}: in {obj.users_collection}"
        assert obj.visible_get() and obj.select_get(), case
    said("an object in a collection out of sight")

    cube = new_file()
    path = os.path.join(FOLDER.name, "library.blend")
    bpy.data.libraries.write(path, set(cube.users_collection))
    new_file()
    with bpy.data.libraries.load(path, link=True) as (_there, here):
        here.collections = ["Collection"]
    bpy.context.scene.collection.children.link(here.collections[0])
    linked = here.collections[0].objects["Cube"]
    obj = tile(linked)
    # (what's set on a linked object isn't saved: it renders, and the button says so)
    assert linked.library is not None and linked.hide_get() and not linked.hide_render
    assert obj.users_collection[0] == bpy.context.scene.collection
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'} and not linked.hide_get()
    said("an object of a linked library")


def renamed():
    new_file()
    obj = tile()
    obj.name = "Another"
    count = len(bpy.data.objects)
    settle(obj)
    whole(obj)
    assert len(bpy.data.objects) == count, f"{count} objects, now {len(bpy.data.objects)}"
    hand_flown.fly(20)
    obj.name = "A third"
    hand_flown.play(20)
    hand_flown.land()
    settle(obj)
    whole(obj)
    saved_and_opened()
    obj = bpy.data.objects["A third"]
    settle(obj)
    whole(obj)
    before = file()
    select(obj)
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    assert not drawn() and bpy.context.object.name == "Cube" and bpy.context.object.visible_get()
    assert not [text for text in before["texts"] if text in bpy.data.texts and "config" in text]
    said("renamed, in flight too, saved and opened")


def two_pictures():
    """A map as the add-on left one that was renamed, until 25 December 2026: the picture of its old name, and all of
    another of its new one, instancing pieces of their own"""
    new_file()
    obj = tile()
    old = [child for child in obj.children if map_objects.is_drawn(child)]
    pieces = parts.pieces_instanced(next(child for child in old if map_objects.FRAMES in child))
    collection = bpy.data.collections.new("Another.parts")
    for piece in pieces.objects:
        collection.objects.link(piece.copy())
    collection["stamp"] = pieces["stamp"]
    obj.name = "Another"
    for child in old:
        copy = child.copy()
        copy.data = child.data.copy()
        copy.name = obj.name + child.name.removeprefix("Cube Map")
        obj.users_collection[0].objects.link(copy)
        kind = next(kind for kind in map_objects.KINDS if kind in child)
        copy[kind] = obj.name
        if kind == map_objects.FRAMES:
            parts.instance_pieces(copy, collection)
    saved_and_opened()
    obj = bpy.data.objects["Another"]
    assert len([child for child in obj.children if map_objects.FLOOR in child]) == 2
    hand_flown.fly(5)
    hand_flown.land()
    whole(obj)
    said("a file with a renamed map's old picture in it")


def appended(older=False):
    """older: maps from before 25 December 2026, which don't name the objects they were made of"""
    def tiled():
        new_file()
        obj = tile()
        if older:
            del obj[map_objects.ORIGINAL]

    tiled()
    path = saved_and_opened("library.blend")
    tiled()
    with bpy.data.libraries.load(path, link=False) as (_there, here):
        here.collections = ["Collection"]
    bpy.context.scene.collection.children.link(here.collections[0])
    first = bpy.data.objects["Cube Map"]
    second = next(obj for obj in here.collections[0].objects if surface.is_surface(obj))
    for _ in range(2):
        for obj in (first, second):
            settle(obj)
    for obj in (first, second):
        whole(obj, maps=2, collections=2)
    select(second)
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    assert bpy.context.object.name == "Cube.001", bpy.context.object.name
    assert bpy.data.objects["Cube"].hide_get(), "the other map's Cube is shown"
    settle(first)
    whole(first, collections=2)
    if not older:
        appended(older=True)
        said("appended beside one of its name, and removed")
        by_the_menu(path)


def by_the_menu(path):
    """File > Append of the collection a map is in, which puts the collection of its frames' pieces into the scene too:
    they're drawn where the frames instance them, and nowhere else. And a file saved with them loose, opened"""
    def loose():
        return [obj.name for obj in bpy.context.scene.objects if ".parts.ref." in obj.name]

    def append():
        new_file()
        before = file()
        bpy.ops.wm.append(directory=path + "/Collection/", files=[{"name": "Collection"}])
        bpy.context.view_layer.update()
        return before, bpy.data.objects["Cube Map"]

    before, obj = append()
    assert not loose(), loose()
    settle(obj)
    whole(obj, collections=2)
    select(obj)
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    after = file()
    # (the drone of its file came with its drivers, into no scene)
    new = {obj.name for obj in bpy.context.scene.objects} - set(before["objects"])
    assert new == {"Cube.001", "Light.001", "Camera.001"}, new
    assert after["collections"] - before["collections"] == {"Collection.001"}, after["collections"]

    map_objects.unregister()
    try:
        append()
        assert loose()
        # (the user's own, of a property's name alike)
        bpy.data.collections["Collection"]["stamp"] = "mine"
        saved = os.path.join(FOLDER.name, "loose.blend")
        bpy.ops.wm.save_as_mainfile(filepath=saved)
    finally:
        map_objects.register()
    bpy.ops.wm.open_mainfile(filepath=saved)
    assert not loose(), loose()
    assert "Light" in bpy.context.scene.objects, "a collection of the user's is out of the scene"
    obj = bpy.data.objects["Cube Map"]
    settle(obj)
    whole(obj, collections=2)

    # (linked with them loose, and overridden: Blender lets no collection of the library's be changed)
    new_file()
    with bpy.data.libraries.load(saved, link=True) as (_there, here):
        here.collections = ["Collection.001"]
    here.collections[0].override_hierarchy_create(bpy.context.scene, bpy.context.view_layer)
    saved_and_opened("overridden.blend")
    assert bpy.app.timers.is_registered(map_objects.draw_left_out), "opening a file stopped halfway"
    said("appended by the menu, with its pieces")


def duplicated():
    """The map's object alone, and with all that's drawn of it"""
    for children in (False, True):
        new_file()
        first = tile()
        select(first, *(first.children if children else ()))
        for child in first.children if children else ():
            child.hide_select = False
            child.select_set(True)
        assert bpy.ops.object.duplicate() == {'FINISHED'}
        second = next(obj for obj in bpy.context.selected_objects if surface.is_surface(obj))
        assert second != first
        second.location.x += 5.0
        for obj in (first, second, first):
            settle(obj)
        # (two maps that instance the same pieces have one collection of them, till one's are changed)
        whole(first, maps=2, collections=0 if children else 1)
        first[parts.PROPERTY]["pieces"][0]["high"] *= 2.0
        map_objects.forget()
        for obj in (first, second):
            settle(obj)
        whole(first, maps=2)
        select(first)
        assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
        assert bpy.data.objects["Cube"].hide_get(), "the Cube's other map draws it still"
        assert second[map_objects.CONFIG] is not None, "the other map's config is gone"
        settle(second)
        whole(second)
        select(second)
        assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
        assert not drawn() and bpy.data.objects["Cube"].visible_get()
        assert not any(map_objects.SOURCE in obj or "Map" in obj.name for obj in bpy.data.objects)
    said("duplicated, and each removed")


def deleted():
    for case in ("the map", "everything", "it and its children"):
        new_file()
        before = file()
        obj = tile()
        lamp = bpy.data.objects["Light"]
        if case == "the map":
            # (the user's own, parented to the map: it stays where it is)
            obj.rotation_euler.z = 1.0
            lamp.parent = obj
            bpy.context.view_layer.update()
            place = lamp.matrix_world.translation.copy()
        bpy.ops.ed.undo_push(message="a map")
        select(obj)
        if case == "everything":
            bpy.ops.object.select_all(action='SELECT')
        elif case == "it and its children":
            for child in obj.children:
                child.hide_select = False
                child.select_set(True)
        assert bpy.ops.object.delete('EXEC_DEFAULT', True) == {'FINISHED'}
        bpy.context.view_layer.update()
        for again in range(2):
            assert not drawn(), f"{case}, {again}: {[obj.name for obj in drawn()]}"
            cube = bpy.data.objects["Cube"]
            assert cube.visible_get() and not cube.hide_render, f"{case}: the Cube is hidden"
            after = file()
            assert set(after["objects"]) <= set(before["objects"]), set(after["objects"]) - set(before["objects"])
            assert after["collections"] == before["collections"] and after["texts"] == before["texts"], after
            if case == "the map":
                lamp = bpy.data.objects["Light"]
                assert (lamp.matrix_world.translation - place).length < 1e-4 and lamp.parent is None, "the light moved"
            if again == 0:
                undone()
                obj = bpy.data.objects["Cube Map"]
                settle(obj)
                whole(obj)
                assert bpy.data.objects["Cube"].hide_get()
                assert bpy.ops.ed.redo() == {'FINISHED'}
                bpy.context.view_layer.update()
    said("deleted by hand, undone and redone")


def deleted_and_undone():
    """A map deleted by hand and taken back is the map it was, with all that's the user's about it: that which no undo
    step since has touched too, which Blender's undo leaves as the add-on made it"""
    preferences = bpy.context.preferences
    asked = preferences.view.show_developer_ui, preferences.experimental.use_undo_legacy, preferences.is_dirty
    read_whole = []

    @bpy.app.handlers.persistent
    def reading(*_):
        read_whole.append(preferences.view.show_developer_ui and preferences.experimental.use_undo_legacy)

    bpy.app.handlers.undo_pre.append(reading)

    def tied():
        """What the user has tied to the map: a constraint, a driver, a property"""
        camera = bpy.data.objects["Camera"]
        return (camera.constraints["Track To"].target, camera["the map"],
                camera.animation_data.drivers[0].driver.variables[0].targets[0].id)

    def worked_out():
        """The lamp's animation too. (Let go of by the map, it's where it stood until the next frame change, or until
        Blender happens to work its animation out: which of the two an undo ends with differs from run to run)"""
        bpy.context.scene.frame_set(bpy.context.scene.frame_current)

    for home in ("in a collection", "in the scene's own"):
        cube, scene, lamp = new_file(), bpy.context.scene, bpy.data.objects["Light"]
        if home == "in the scene's own":
            scene.collection.objects.link(cube)
            bpy.data.collections["Collection"].objects.unlink(cube)
        obj = tile()
        obj.rotation_euler.z, obj.location.x = 1.0, 3.0
        bpy.context.view_layer.update()
        select(lamp, obj)
        bpy.context.view_layer.objects.active = obj
        assert bpy.ops.object.parent_set('EXEC_DEFAULT', True, type='OBJECT') == {'FINISHED'}
        # (M in the view moves what's selected: the map's object, and none of what's drawn of it)
        other = bpy.data.collections.new("Other")
        scene.collection.children.link(other)
        for collection in obj.users_collection:
            collection.objects.unlink(obj)
        other.objects.link(obj)
        camera = bpy.data.objects["Camera"]
        camera.constraints.new('TRACK_TO').target = camera["the map"] = obj
        variable = camera.driver_add("scale", 0).driver.variables.new()
        variable.targets[0].id = obj
        # (and another animated)
        for frame in (1, 20):
            lamp.location.z = frame
            lamp.keyframe_insert("location", frame=frame)
        scene.frame_set(1)
        for step in ("a map with a lamp", "something else"):
            bpy.data.objects["Drone"].location.x += 1.0
            bpy.context.view_layer.update()
            bpy.ops.ed.undo_push(message=step)
        select(obj)
        bpy.ops.ed.undo_push(message="selected")
        before, seen = file(), {obj.name for obj in drawn()}
        assert bpy.ops.object.delete('EXEC_DEFAULT', True) == {'FINISHED'}
        bpy.context.view_layer.update()
        worked_out()
        deleted = file()
        assert tied() == (None, None, None)
        for _ in range(2):
            scene = bpy.context.scene
            scene.frame_set(2)
            scene.frame_set(1)
            undone()
            same(before)
            assert set(tied()) == {bpy.data.objects["Cube Map"]}, f"{home}: tied to {tied()}"
            assert {obj.name for obj in drawn()} == seen
            obj, lamp = bpy.data.objects["Cube Map"], bpy.data.objects["Light"]
            place = lamp.matrix_world.translation.copy()
            obj.location.x += 1.0
            bpy.context.view_layer.update()
            assert abs(lamp.matrix_world.translation.x - place.x - 1.0) < 1e-5, f"{home}: the lamp stays behind"
            obj.location.x -= 1.0
            bpy.context.view_layer.update()
            settle(obj)
            whole(obj, collections=2)
            assert bpy.ops.ed.redo() == {'FINISHED'}
            bpy.context.view_layer.update()
            worked_out()
            same(deleted)
        # From the Delete's step to any before it at once (Edit > Undo History), and on by one at a time
        # (Blender 5.2 may crash going on by more)
        states = [deleted]
        while bpy.ops.ed.undo.poll():
            undone()
            states.insert(0, file())
        for item in range(len(states) - 1):
            while bpy.ops.ed.redo.poll():
                assert bpy.ops.ed.redo() == {'FINISHED'}
                bpy.context.view_layer.update()
            worked_out()
            same(deleted)
            assert bpy.ops.ed.undo_history(item=item) == {'FINISHED'}
            bpy.context.view_layer.update()
            same(states[item])

    # The object a map is made of deleted (in the Outliner: it's hidden), and taken back
    cube = new_file()
    tile()
    for step in ("a map", "something else"):
        bpy.data.objects["Camera"].location.x += 1.0
        bpy.context.view_layer.update()
        bpy.ops.ed.undo_push(message=step)
    bpy.data.collections["Collection"].objects.unlink(cube)
    bpy.ops.ed.undo_push(message="the Cube deleted")
    bpy.context.view_layer.update()
    assert bpy.data.objects["Cube Map"].get(map_objects.ORIGINAL) is None
    undone()
    assert bpy.data.objects["Cube Map"][map_objects.ORIGINAL] == bpy.data.objects["Cube"], "it's a map of nothing"
    while bpy.ops.ed.undo.poll():
        undone()
    assert len(read_whole) > 20 and all(read_whole), f"undos that read all of the file: {read_whole}"
    # In another file an undo is Blender's own again, past what was made in it too, until something that came with the
    # file is deleted: before 5.4 one of its own then may crash Blender
    new_file()
    read_whole.clear()
    bpy.data.objects.new("Made", None)
    bpy.ops.ed.undo_push(message="made")
    bpy.data.objects.remove(bpy.data.objects["Made"])
    bpy.ops.ed.undo_push(message="deleted")
    undone(steps=2)
    bpy.data.objects.remove(bpy.data.objects["Cube"])
    for step in ("the Cube deleted", "a step after it"):
        bpy.ops.ed.undo_push(message=step)
    undone(steps=2)
    bpy.app.handlers.undo_pre.remove(reading)
    at_risk = bpy.app.version < map_objects.MENDED
    assert read_whole == [False, False, at_risk, at_risk], f"undos that read all of the file: {read_whole}"
    now = preferences.view.show_developer_ui, preferences.experimental.use_undo_legacy, preferences.is_dirty
    assert now == asked, f"the preferences are {now}, not {asked}"
    said("deleted by hand and undone, with what's the user's")


def freed():
    """A map whose object Blender frees at once. A copy never drawn, deleted after the first map: nothing of it is left,
    the Cube is shown, and Ctrl+Z takes it back. One deleted from the whole file: the Cube is shown, and what was drawn
    stays"""
    def tiled():
        cube = new_file()
        before = file()
        return cube, before, tile()

    def gone(before, case):
        bpy.context.view_layer.update()
        assert bpy.data.objects["Cube"].visible_get(), f"{case}: the Cube is hidden"
        same(before, but=("selected",))

    _, before, first = tiled()
    select(first)
    assert bpy.ops.object.duplicate() == {'FINISHED'}
    second = bpy.context.object
    assert second != first and not second.children
    for obj in (first, second):
        assert bpy.data.objects["Cube"].hide_get() and bpy.data.objects["Cube"].hide_render
        select(obj)
        bpy.ops.ed.undo_push(message="selected")
        there = file()
        assert bpy.ops.object.delete('EXEC_DEFAULT', True) == {'FINISHED'}
        bpy.context.view_layer.update()
    gone(before, "a copy never drawn")
    undone()
    same(there)
    assert bpy.ops.ed.redo() == {'FINISHED'}
    gone(before, "a copy never drawn, redone")

    # A file with such a map's leavings, from a Blender without the add-on: they go as it opens, and the Cube stays as
    # it is. So does the user's own object that's called and hidden as a map's mesh is
    _, before, first = tiled()
    own = bpy.data.objects.new("World Map Source", bpy.data.meshes.new("World"))
    bpy.context.scene.collection.objects.link(own)
    own.hide_viewport = own.hide_render = own.hide_select = True
    map_objects.unregister()
    try:
        map_objects.remove_drawn([child for child in first.children if map_objects.is_drawn(child)])
        bpy.data.objects.remove(first)
        path = os.path.join(FOLDER.name, "freed.blend")
        bpy.ops.wm.save_as_mainfile(filepath=path)
    finally:
        map_objects.register()
    bpy.ops.wm.open_mainfile(filepath=path)
    assert "Cube Map Source" not in bpy.data.objects and bpy.data.objects["Cube"].hide_get()
    assert "World Map Source" in bpy.data.objects, "the user's own object is deleted"

    for case in ("Delete Global", "a script"):
        _, before, obj = tiled()
        select(obj)
        if case == "a script":
            bpy.data.objects.remove(obj)
        else:
            assert bpy.ops.object.delete('EXEC_DEFAULT', True, use_global=True) == {'FINISHED'}
        bpy.context.view_layer.update()
        map_objects.remove_drawn([obj for obj in bpy.data.objects if map_objects.is_drawn(obj)])
        gone(before, case)

    # The user's own object has the map's config too
    cube, before, obj = tiled()
    config = bpy.data.objects["Light"][map_objects.CONFIG] = obj[map_objects.CONFIG]
    select(obj)
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    assert bpy.data.objects["Light"][map_objects.CONFIG] == config and "Cube Map Source" not in bpy.data.objects
    said("a copy never drawn deleted, and maps deleted from the whole file")


def held(obj, *more):
    """The Light parented to a map that's turned and scaled, itself parented to something moved, as are more; each is
    moved, turned and scaled on it. Where each is, by name"""
    rig = bpy.data.objects.new("Rig", None)
    bpy.context.scene.collection.objects.link(rig)
    rig.location, rig.rotation_euler = (5.0, 6.0, 7.0), (0.3, 0.0, 0.2)
    obj.parent, obj.rotation_euler, obj.scale = rig, (0.0, 0.0, 1.0), (1.5, 1.5, 1.5)
    things = bpy.data.objects["Light"], *more
    for place, thing in enumerate(things):
        thing.parent, thing.location = obj, (2.0, 3.0, place)
        thing.rotation_euler, thing.scale = (0.3, 0.2, 0.1), (2.0, 2.0, 2.0)
        thing.delta_location.x = 0.5
        thing.matrix_parent_inverse = Matrix.Translation((0.0, 1.0, 0.0))
    bpy.context.view_layer.update()
    return {thing.name: thing.matrix_world.copy() for thing in things}


def stay(places, case):
    """What was parented to a map (held()) is on nothing now, and where it was"""
    bpy.context.view_layer.update()
    for name, place in places.items():
        thing = bpy.data.objects[name]
        off = max(abs(a - b) for now, was in zip(thing.matrix_world, place) for a, b in zip(now, was))
        assert thing.parent is None and off < 1e-5, f"{case}: {name}, on {thing.parent}, is {off} off its place"


def out_of_view():
    """The user's own objects on a map, one in a collection left out of the view layer, one disabled in viewports, whose
    places Blender hasn't worked out since the file was opened: the map removed, they're where they were. And where the
    map has taken them since they were put out of view, a deleted map that a constraint holds elsewhere too"""
    def on_a_map():
        new_file()
        obj = tile()
        away = bpy.data.collections.new("Away")
        bpy.context.scene.collection.children.link(away)
        mine, off = (bpy.data.objects.new(name, None) for name in ("Mine", "Off"))
        away.objects.link(mine)
        bpy.context.scene.collection.objects.link(off)
        return obj, mine, off

    def out(hidden):
        bpy.context.view_layer.layer_collection.children["Away"].exclude = hidden
        bpy.data.objects["Off"].hide_viewport = hidden
        bpy.context.view_layer.update()

    places = held(*on_a_map())
    out(True)
    saved_and_opened("away.blend")
    bpy.context.view_layer.update()
    select(bpy.data.objects["Cube Map"])
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    out(False)
    stay(places, "out of view")

    obj, *mine = on_a_map()
    held(obj, *mine)
    obj.constraints.new('COPY_LOCATION').target = bpy.data.objects["Camera"]
    bpy.data.objects["Camera"].location = (-3.0, 4.0, 5.0)
    bpy.context.view_layer.update()
    places = {name: bpy.data.objects[name].matrix_world.copy() for name in ("Light", "Mine", "Off")}
    bpy.data.objects["Camera"].location = (0.0, 0.0, 0.0)
    out(True)
    bpy.data.objects["Camera"].location = (-3.0, 4.0, 5.0)
    bpy.context.view_layer.update()
    select(obj)
    assert bpy.ops.object.delete() == {'FINISHED'}
    bpy.context.view_layer.update()
    out(False)
    stay(places, "out of view, on a map that's held elsewhere")
    said("objects on a map, out of view")


def deleted_before():
    """A file saved after a map was deleted by hand, until 25 December 2026, or in a Blender without the add-on: its
    frames still stand, and the user's own object on it is where it was"""
    new_file()
    obj = tile()
    places = held(obj)
    map_objects.unregister()
    try:
        select(obj)
        bpy.ops.object.delete()
        path = os.path.join(FOLDER.name, "deleted.blend")
        bpy.ops.wm.save_as_mainfile(filepath=path)
        assert drawn()
    finally:
        map_objects.register()
    bpy.ops.wm.open_mainfile(filepath=path)
    bpy.context.view_layer.update()
    assert not drawn() and "Cube Map Source" not in bpy.data.objects
    assert bpy.data.objects["Cube"].hide_get(), "opening a file has shown an object"
    stay(places, "deleted before")
    said("a file with a deleted map's frames in it")


def made_before():
    """A map from before 25 December 2026, which doesn't name the object it was made of, its frames instanced by an
    older node group; and one whose object is gone"""
    new_file()
    obj = tile()
    del obj[map_objects.ORIGINAL]
    bpy.data.node_groups[parts.NODE_GROUP][parts.VERSION_KEY] = 1
    saved_and_opened()
    obj = bpy.data.objects["Cube Map"]
    obj.name = "Another"
    settle(obj)
    whole(obj)
    select(obj)
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    assert bpy.data.objects["Cube"].visible_get() and bpy.context.object.name == "Cube"

    new_file()
    obj = tile()
    cube = bpy.data.objects["Cube"]
    cube.hide_set(False)
    select(cube)
    bpy.ops.object.delete()
    bpy.context.view_layer.update()
    saved_and_opened()
    assert "Cube" not in bpy.data.objects, "the deleted Cube is saved with the map"
    obj = bpy.data.objects["Cube Map"]
    settle(obj)
    whole(obj)
    select(obj)
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'} and not drawn()
    said("an older map, and one whose object is gone")


def picture(obj):
    """What's drawn of the map: each object's points where they stand, and their colors"""
    bpy.context.view_layer.update()
    found = []
    for child in obj.children:
        if map_objects.is_drawn(child) and len(child.data.vertices):
            points = np.empty(3 * len(child.data.vertices), dtype=np.float32)
            child.data.vertices.foreach_get("co", points)
            colors = child.data.color_attributes.get("Col")
            shown = np.zeros(4 * len(colors.data) if colors else 0, dtype=np.float32)
            if colors:
                colors.data.foreach_get("color", shown)
            place = np.round(np.array(child.matrix_world), 6)
            found.append((child.data.name, [material.name for material in child.data.materials],
                          points.tobytes(), shown.tobytes(), place.tobytes()))
    return sorted(found)


def design(obj):
    """How many points are in the map's levels"""
    return sum(len(child.data.vertices) for child in obj.children if map_objects.DESIGN in child)


def saved():
    """A file holds a map without its levels' design, and the map is whole again once it's open"""
    def on_disk(path):
        return os.path.getsize(path) / 1e6

    new_file()
    bpy.data.objects["Drone"].location = (0.0, -1.5, 0.0)
    obj = tile()
    before, there, points = picture(obj), file(), design(obj)
    path = os.path.join(FOLDER.name, "saved.blend")
    for handlers in (True, False):
        # (without the add-on's part in it, the file as it was)
        if not handlers:
            map_objects.unregister()
        bpy.ops.wm.save_as_mainfile(filepath=path if handlers else path + "1", compress=False, copy=True)
        assert picture(obj) == before and file() == there, "saving changed what's in the open file"
        assert map_objects.LEFT_OUT not in obj
    map_objects.register()
    whole_file, small = on_disk(path + "1"), on_disk(path)
    assert small < 0.4 * whole_file, f"{small:.1f} MB, {whole_file:.1f} with all that's drawn"

    try:
        bpy.ops.wm.save_as_mainfile(filepath=FOLDER.name, copy=True)
    except RuntimeError:
        pass
    else:
        raise AssertionError("a folder was written over")
    assert picture(obj) == before and file() == there, "a save that fails changed what's in the open file"
    # (in flight, the levels go on where they were)
    hand_flown.fly(20)
    bpy.ops.wm.save_as_mainfile(filepath=path + "2", copy=True)
    hand_flown.play(20)
    hand_flown.land()
    settle(obj)
    whole(obj)

    # Opened: its floor and frames at once, and all of it by the timer (draw_left_out(), called here: without a window
    # Blender runs none), before a render, or as a flight starts
    for case in ("the timer", "a render", "a flight"):
        bpy.ops.wm.open_mainfile(filepath=path)
        obj = bpy.data.objects["Cube Map"]
        assert design(obj) == 0 and len(drawn()) > 1, f"{design(obj)} points of the design are in the file"
        assert bpy.app.timers.is_registered(map_objects.draw_left_out)
        if case == "the timer":
            map_objects.draw_left_out()
        elif case == "a render":
            render = bpy.context.scene.render
            render.engine, render.resolution_x, render.resolution_y = 'CYCLES', 16, 16
            bpy.context.scene.cycles.samples = 1
            bpy.ops.render.render()
        else:
            hand_flown.fly(5)
            hand_flown.land()
            settle(obj)
        if case != "a flight":
            assert picture(obj) == before, f"after {case} it isn't what was saved"
            assert map_objects.LEFT_OUT not in obj
        assert design(obj) >= 0.5 * points
        whole(obj)

    # Appended, to where another drone is: drawn as from there
    new_file()
    bpy.app.timers.unregister(map_objects.draw_left_out)
    bpy.data.objects["Drone"].location = (0.0, -1.1, 0.5)
    with bpy.data.libraries.load(path, link=False) as (_there, here):
        here.collections = ["Collection"]
    bpy.context.scene.collection.children.link(here.collections[0])
    assert bpy.app.timers.is_registered(map_objects.draw_left_out)
    map_objects.draw_left_out()
    obj = bpy.data.objects["Cube Map"]
    whole(obj, collections=2)
    there = picture(obj)
    map_objects.forget()
    settle(obj)
    assert picture(obj) == there, "it's drawn as from elsewhere"

    # With no drone there's no place to draw it from: all of it is in the file
    new_file()
    obj = tile()
    points = design(obj)
    for name in ("Drone_Camera", "Drone"):
        bpy.data.objects.remove(bpy.data.objects[name])
    saved_and_opened()
    assert design(bpy.data.objects["Cube Map"]) == points
    said(f"saved in {small:.1f} MB, not {whole_file:.1f}, and opened")


def one_deleted():
    """One of the map's own objects deleted in the Outliner: the map is drawn whole again by the next flight, or by the
    one that's on"""
    def shown(obj):
        """picture(), whichever object holds what"""
        return sorted(found[1:] for found in picture(obj))

    def delete(obj, kind):
        bpy.data.objects.remove(next(child for child in obj.children if kind in child and len(child.data.vertices)))
        bpy.context.view_layer.update()

    def there(obj):
        """The kinds of which something is drawn"""
        return [kind for kind in map_objects.KINDS
                if any(kind in child and len(child.data.vertices) for child in obj.children)]

    def round_one():
        """A sphere map with a tiled map's frames"""
        obj = tile()
        frames = obj[parts.PROPERTY].to_dict()
        map_objects.remove(obj)
        obj = bpy.data.objects.new("Sphere", None)
        bpy.context.scene.collection.objects.link(obj)
        obj[sphere.PROPERTY] = {"rho": 1.0, "motif": "sierpinski", "auto_resolution": False}
        obj[sphere.STATE] = "0 1 0 0"
        obj[parts.PROPERTY] = {**frames, "first_level": parts.DEFAULTS["first_level"]}
        return obj

    def bare():
        return tile(frames=False)

    for make, anchored, at, count in ((tile, surface, (0.0, -1.02, 0.0), 4), (bare, surface, (0.0, -1.02, 0.0), 2),
                                      (round_one, sphere, (0.02, 0.0, 0.0), 2)):
        new_file()
        bpy.data.objects["Drone"].location = at
        bpy.context.scene.drone_physics.gravity = 0.0
        bpy.context.view_layer.update()
        obj = make()
        # (so deep that its coarsest frames are giant)
        anchored.loop(obj, 8.0 ** 8, bpy.data.objects["Drone_Camera"].matrix_world.translation)
        bpy.context.view_layer.update()
        map_objects.forget()
        settle(obj)
        before = shown(obj)
        kinds = there(obj)
        assert len(kinds) == count, f"{obj.name}: drawn are {kinds}"
        for kind in kinds:
            delete(obj, kind)
            settle(obj)
            assert shown(obj) == before, f"{obj.name}, one with {kind} deleted: it isn't drawn as it was"
        hand_flown.fly(5)
        for kind in kinds:
            delete(obj, kind)
            # (built on the engine's threads, a few frames on)
            hand_flown.play(10)
            for _ in range(200):
                if there(obj) == kinds:
                    break
                time.sleep(0.01)
                hand_flown.play(1)
            assert there(obj) == kinds, f"{obj.name}, one with {kind} deleted in flight: drawn are {there(obj)}"
        hand_flown.land()
        # (another object selected: a flight then leaves the map alone from its start on)
        select(bpy.data.objects["Light"])
        settle(obj)
        for kind in kinds:
            hand_flown.fly(3)
            delete(obj, kind)
            hand_flown.play(3)
            hand_flown.land()
            settle(obj)
            found = shown(obj)
            map_objects.forget()
            settle(obj)
            assert found == shown(obj), f"{obj.name}, one with {kind} deleted as others fly: it isn't drawn anew"
    said("one of its own objects deleted, on the ground and in flight, a sphere's and one's without frames too")


def in_flight():
    new_file()
    obj = tile()
    hand_flown.fly(20)
    assert not bpy.ops.er.remove_map.poll() and not bpy.ops.er.tile_object.poll()
    # (as X leaves it while the timeline plays: the next frame is what Blender works it out in)
    for collection in obj.users_collection:
        collection.objects.unlink(obj)
    hand_flown.play(1)
    assert not drawn(), "still drawn after a frame"
    hand_flown.play(20)
    hand_flown.land()
    hand_flown.fly(5)
    hand_flown.land()
    said("deleted in flight")

    # A map the engine refuses, as a tiling that failed halfway left it, until 25 December 2026
    new_file()
    bpy.ops.mesh.primitive_plane_add(size=4)
    obj = tile()
    obj[surface.PROPERTY]["factor"] = 3
    try:
        bpy.ops.er.fly()
    except RuntimeError as error:
        assert "Plane Map" in str(error) and "Remove Map" in str(error), error
    else:
        raise AssertionError("it flies")
    select(obj)
    assert bpy.ops.er.remove_map('EXEC_DEFAULT', True) == {'FINISHED'}
    hand_flown.fly(5)
    hand_flown.land()
    said("a map that can't be flown")


CASES = (made_and_removed, fails_halfway, open_edges, collections, renamed, two_pictures, appended, duplicated, deleted,
         deleted_and_undone, freed, deleted_before, out_of_view, made_before, saved, one_deleted, in_flight)
with FOLDER:
    for case in [case for case in CASES if case.__name__ == sys.argv[-1]] or CASES:
        case()
print("MAP LIFE PASS")

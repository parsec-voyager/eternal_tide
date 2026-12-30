"""Random edits about tiled maps, some 14 a seed: objects tiled, maps removed, deleted, duplicated, renamed and moved,
objects parented to them or put in another collection, flights, the file saved and opened, undo and redo (seeds.py says how
to run it). After each: undo and redo give back what was seen, nothing of the user's is lost, moved or hidden, and nothing
of a map is left that's gone. Found two faults of undo on 27 December 2026 that no check had (a deleted map's object back
in renders, a copy of a map deleted with another's object)."""
import os
import sys
import tempfile

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import seeds  # noqa: E402
import hand_flown  # noqa: E402
from seeds import select, step  # noqa: E402

map_objects, parts, surface = (hand_flown.module(name) for name in ("map_objects", "parts", "surface"))
STEPS = 14
# What's the user's own is marked: a shape to tile, one tiled, or another object
MINE = "mine"
FOLDER = tempfile.TemporaryDirectory()
# (all that's to be drawn is, however slow the machine)
parts.settle.__defaults__ = (60.0, None, False)


def seen():
    """What the user sees of the file, by the objects' names: each one's place, parent and collections, whether it's hidden
    and whether it's a map. But for what the add-on draws, and the drone."""
    layer, found = bpy.context.view_layer, {}
    for obj in bpy.data.objects:
        drawn = map_objects.is_drawn(obj) or ".parts.ref." in obj.name
        if drawn or obj.library or obj.name.startswith("Drone") or obj.name == "clip_end":
            continue
        here = obj.name in layer.objects
        if not (obj.users_collection or here or map_objects.SOURCE in obj or obj.get(MINE)):
            continue
        found[obj.name] = {
            "parent": obj.parent.name if obj.parent else None, "in renders": not obj.hide_render,
            "disabled": obj.hide_viewport, "hidden": obj.hide_get() if here else None,
            "collections": tuple(sorted(collection.name for collection in obj.users_collection)),
            "place": tuple(round(x, 3) for x in obj.matrix_world.translation) if here else None,
            "map": surface.is_surface(obj)}
    return found


def changes(before, now):
    """What's different, by the objects' names: {what: (before, now)}, "gone" or "new" """
    found = {}
    for name in before.keys() | now.keys():
        a, b = before.get(name), now.get(name)
        if a != b:
            found[name] = "new" if a is None else "gone" if b is None else {
                what: (a[what], b[what]) for what in a if a[what] != b[what]}
    return found


def astray():
    """What a map draws without the map, and objects in renders with a map of them, or in none without"""
    found = [f"{obj.name} is drawn with no map" for obj in bpy.context.view_layer.objects
             if map_objects.is_drawn(obj) and len(obj.data.vertices)
             and (obj.parent is None or not obj.parent.users_collection)]
    tiled = {map_objects.original_of(obj) for obj in bpy.data.objects if surface.is_surface(obj) and obj.users_collection}
    for obj in bpy.data.objects:
        if obj.get(MINE) != "tiled" or obj.library or not obj.users_collection:
            continue
        if obj in tiled and not obj.hide_render:
            found.append(f"{obj.name} is in renders inside its map")
        kept = any("Map Source" in other.name and obj.name in other.name for other in bpy.data.objects)
        if obj not in tiled and obj.hide_render and not kept:
            found.append(f"{obj.name} is in no renders, with no map of it")
    return found


class Editor:
    """The user, who does one thing after another. An edit returns what it was done to, None if there was nothing"""

    def __init__(self, r, log):
        self.r, self.log, self.wrong, self.let_go = r, log, [], ()
        bpy.ops.wm.read_homefile(use_factory_startup=True)
        bpy.ops.er.add_to_scene()
        bpy.data.objects["Drone"].location = (0.0, -10.0, 0.0)
        bpy.data.objects["Cube"][MINE] = "shape"
        for name, place in (("Mine", (4.0, 0.0, 0.0)), ("Yours", (0.0, 4.0, 1.0))):
            empty = bpy.data.objects.new(name, None)
            empty.location, empty[MINE] = place, "own"
            bpy.context.scene.collection.objects.link(empty)
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1, location=(5.0, 5.0, 0.0))
        bpy.context.object[MINE] = "shape"
        bpy.context.view_layer.update()
        step("start")
        # (what was seen after each step that can be undone or redone, and which it's at)
        self.steps, self.at = [("start", seen())], 0
        # (a third of them in a file opened from disk: there Blender's own undo goes wrong far oftener)
        if r.random() < 1 / 3:
            self.log.append(f"save and open {self.save_and_open()}")

    def here(self, wanted):
        return [obj for obj in bpy.context.scene.objects
                if obj.library is None and obj.name in bpy.context.view_layer.objects and wanted(obj)]

    def maps(self):
        return self.here(surface.is_surface)

    def shapes(self):
        return self.here(lambda obj: obj.get(MINE) in ("shape", "tiled") and obj.type == 'MESH' and not obj.hide_get())

    def owns(self):
        return self.here(lambda obj: obj.get(MINE) == "own")

    def any_of(self, objects):
        return self.r.choice(objects) if objects else None

    def compare(self, what, before, now):
        if found := changes(before, now):
            self.wrong.append(f"{what}: {str(found)[:400]}")

    def tile(self):
        if obj := self.any_of(self.shapes()):
            select(obj)
            obj[MINE] = "tiled"
            bpy.ops.er.tile_object('EXEC_DEFAULT', True, layout_kind='FACES', smooth=False,
                                   floor=self.r.choice(("plain", "strapwork")), frames=self.r.random() < 0.3)
            return obj.name

    def remove(self):
        return self.to_a_map(lambda: bpy.ops.er.remove_map('EXEC_DEFAULT', True))

    def delete(self):
        return self.to_a_map(lambda: bpy.ops.object.delete('EXEC_DEFAULT', True))

    def to_a_map(self, operation):
        if obj := self.any_of(self.maps()):
            name = obj.name
            # (what hangs on a copy that nothing's drawn of yet, a moment after Shift+D, is as with any object deleted
            # in Blender: it goes to its own place without the parent)
            drawn = any(map(map_objects.is_drawn, obj.children))
            self.let_go = () if drawn else tuple(child.name for child in obj.children)
            select(obj)
            operation()
            return name

    def duplicate(self):
        if obj := self.any_of(self.maps()):
            name, children, linked = obj.name, self.r.random() < 0.5, self.r.random() < 0.4
            select(obj)
            for child in obj.children if children else ():
                child.hide_select = False
                child.select_set(True)
            bpy.ops.object.duplicate('EXEC_DEFAULT', True, linked=linked)
            return name + " with its children" * children + ", linked" * linked

    def rename(self):
        if obj := self.any_of(self.maps() + self.shapes() + self.owns()):
            name, obj.name = obj.name, self.r.choice(("A", "B", "Cube", "Mine", "Cube Map"))
            step("rename")
            return f"{name} to {obj.name}"

    def parent(self):
        parent, child = self.any_of(self.maps()), self.any_of(self.owns())
        if parent and child:
            select(parent, child)
            bpy.ops.object.parent_set('EXEC_DEFAULT', True, type='OBJECT', keep_transform=self.r.random() < 0.5)
            return f"{child.name} to {parent.name}"

    def move(self):
        if obj := self.any_of(self.maps() + self.owns()):
            obj.location.x += 1.0
            bpy.context.view_layer.update()
            step("move")
            return obj.name

    def put_in_a_collection(self):
        if obj := self.any_of(self.shapes() + self.owns()):
            other = bpy.data.collections.get("Other") or bpy.data.collections.new("Other")
            if other.name not in bpy.context.scene.collection.children:
                bpy.context.scene.collection.children.link(other)
            for collection in obj.users_collection:
                collection.objects.unlink(obj)
            other.objects.link(obj)
            bpy.context.view_layer.update()
            step("to another collection")
            return obj.name

    def fly(self):
        if self.maps():
            hand_flown.fly(3)
            hand_flown.land()
            bpy.context.view_layer.update()
            return "3 frames"

    def save_and_open(self):
        path, before = os.path.join(FOLDER.name, "random.blend"), seen()
        bpy.ops.wm.save_as_mainfile(filepath=path)
        bpy.ops.wm.open_mainfile(filepath=path)
        # (a timer's, a moment after)
        map_objects.draw_left_out()
        bpy.context.view_layer.update()
        step("opened")
        step("opened, again")
        self.compare("saved and opened", before, seen())
        self.steps, self.at = [("opened", seen()), ("opened, again", seen())], 1
        return "the file"

    def undo(self):
        back, on = self.r.randint(1, 3), self.r.randint(0, 2)
        for _ in range(min(back, self.at)):
            assert bpy.ops.ed.undo() == {'FINISHED'}
            self.at -= 1
            bpy.context.view_layer.update()
            self.compare(f"undo of {self.steps[self.at + 1][0]}", self.steps[self.at][1], seen())
        for _ in range(min(on, len(self.steps) - 1 - self.at)):
            assert bpy.ops.ed.redo() == {'FINISHED'}
            self.at += 1
            bpy.context.view_layer.update()
            self.compare(f"redo of {self.steps[self.at][0]}", self.steps[self.at][1], seen())
        return f"{back} steps, and {on} redone"

    EDITS = (tile,) * 4 + (remove,) + (delete,) * 2 + (duplicate,) + (rename,) * 2 + (parent,) * 2 + (
        move, put_in_a_collection, fly, save_and_open) + (undo,) * 3

    def edit(self):
        """One edit, and what's wrong after it"""
        edit, before = self.r.choice(self.EDITS), seen()
        if (done := edit(self)) is None:
            return
        bpy.context.view_layer.update()
        name = f"{edit.__name__.replace('_', ' ')} {done}"
        self.log.append(name)
        if edit not in (Editor.save_and_open, Editor.undo):
            now = seen()
            self.steps[self.at + 1:] = [(name, now)]
            self.at += 1
            for obj, was in before.items():
                if bpy.data.objects.get(obj) is None:
                    if not was["map"] and "Map Source" not in obj and edit is not Editor.rename:
                        self.wrong.append(f"{obj} is gone")
                elif edit in (Editor.remove, Editor.delete) and obj not in self.let_go \
                        and now.get(obj, was)["place"] != was["place"]:
                    self.wrong.append(f"{obj} has moved from {was['place']} to {now[obj]['place']}")
        self.wrong += astray()


def test(r, log):
    editor = Editor(r, log)
    for _ in range(STEPS):
        editor.edit()
        if editor.wrong:
            break
    return editor.wrong


seeds.run("edits", test)

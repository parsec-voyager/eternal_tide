"""Is a sphere map, a Mandelbrot floor or a copies map flown and drawn as the file has it now, whatever it was a moment
ago? A few seconds, no window:

    Blender -b --python-exit-code 1 --python tools/checks/which_map.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). The add-on
keeps each map's world as the engine has it. Here, in the open file:
- deleted and made again under the same name somewhere else, as a script over the live bridge does, the map is where it
  was made, and a loop goes on from there; a sphere's radius changed is the radius flown round; and an undo takes a loop
  back (a copies map, which came after, alike);
- a floor is found with its object renamed, in a whole copy of its scene, where each scene's floor loops by itself, and
  appended to another file. A scene without one isn't looked through again at every call;
- in a file of two scenes, each with its drone, a floor is worked out under its own scene's.
Until 25 December 2026 a map was known by its object's name: one made again went on as the old one, and the next loop
wrote that over it; a radius changed did nothing till the file was opened again; and a floor was gone once renamed.
Until 28 December 2026 a second scene's floor was worked out for where the first one's drone was.
Prints a WHICH MAP line a case, then WHICH MAP PASS; an assertion fails otherwise."""
import os
import sys
import tempfile

import bpy
import numpy as np

copies, mandelbrot, sphere = (next(found for key, found in sys.modules.items()
                                   if key.endswith("eternal_return." + name))
                              for name in ("copies", "mandelbrot", "sphere"))
MAPS = os.path.join(os.path.dirname(os.path.abspath(__file__)), *[os.pardir] * 3, "vectors", "maps")
CAMERA = (2.0, 0.3, 0.2)


def new_file():
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    return bpy.context.scene


def said(case):
    print(f"WHICH MAP {case}: as the file has it")


def make_sphere(state="0 1 0 0", rho=1.0):
    obj = bpy.data.objects.new("Sphere", None)
    bpy.context.scene.collection.objects.link(obj)
    obj[sphere.PROPERTY] = {"rho": rho, "motif": "sierpinski", "auto_resolution": False}
    obj[sphere.STATE] = state
    bpy.context.view_layer.update()
    return obj


def make_floor(center=complex(-0.75, 0.125), units=0.1, name="Mandelbrot"):
    obj = bpy.data.objects.new(name, bpy.data.meshes.new(name))
    bpy.context.scene.collection.objects.link(obj)
    mandelbrot.Mapping.write_new(obj, center, units)
    bpy.context.scene[mandelbrot.SCENE_KEY] = obj.name
    bpy.context.view_layer.update()
    return obj


def make_copies(name="sierpinski"):
    obj = bpy.data.objects.new("Copies", None)
    bpy.context.scene.collection.objects.link(obj)
    with open(os.path.join(MAPS, name + ".fractal.json")) as file:
        copies.set_map(obj, file.read())
    bpy.context.view_layer.update()
    return obj


def height(obj):
    return float(np.linalg.norm(sphere.surface_vector(obj, np.array(CAMERA))))


def loop(obj):
    if sphere.STATE in obj:
        assert sphere.loop(obj, 8.0, CAMERA) is not False
        return obj[sphere.STATE]
    if copies.is_copies(obj):
        copies.loop(obj, 8.0, CAMERA)
        return obj[copies.STATE]
    mandelbrot.loop(bpy.context.scene, 8.0, (0.5, 0.25))
    return obj[mandelbrot.SCALE]


# ----- made again, changed, undone -----

new_file()
old = make_sphere()
assert sphere.world_of(old).text() == "0 1 0 0"
bpy.data.objects.remove(old)
state = "6 40 3 5"
obj = make_sphere(state)
assert obj.name == "Sphere" and sphere.world_of(obj).text() == state, f"made again: {sphere.world_of(obj).text()}"
assert loop(obj).split()[0] == "9", f"a loop from {state} goes to {obj[sphere.STATE]}"
obj[sphere.STATE] = state
assert sphere.world_of(obj).text() == state, "a state written by hand"
said("a sphere made again under its name")

obj = make_sphere()
for rho in (1.0, 3.0, 0.5):
    obj[sphere.PROPERTY]["rho"] = rho
    # (its center is its radius toward -X from the map's origin)
    wanted = np.linalg.norm(np.array(CAMERA) + (rho, 0.0, 0.0)) - rho
    assert abs(height(obj) - wanted) < 1e-9, f"radius {rho}: {height(obj)} over it, not {wanted}"
said("a sphere's radius changed")

new_file()
old = make_floor()
mandelbrot.mapping_of(old)
bpy.data.objects.remove(old)
obj = make_floor(complex(0.25, 0.5), 2.0)
now = mandelbrot.mapping_of(obj).place.texts()
mandelbrot.forget()
assert obj.name == "Mandelbrot" and now == mandelbrot.mapping_of(obj).place.texts(), f"made again: {now}"
said("a floor made again under its name")

new_file()
places = []
for state in (None, "looped"):
    # (one that's its own copy eight times over, looped or not: the wall under the drone tells which)
    obj = make_copies()
    if state is not None:
        loop(obj)
    places.append((obj[copies.STATE], tuple(copies.surface_vector(obj, np.array(CAMERA)))))
    bpy.data.objects.remove(obj)
obj = make_copies()
assert obj.name == "Copies" and places[0] != places[1]
assert (obj[copies.STATE], tuple(copies.surface_vector(obj, np.array(CAMERA)))) == places[0]
said("a copies map made again under its name")

for make in (make_sphere, make_floor, make_copies):
    new_file()
    obj = make()
    before = [str(value) for value in obj.values()]
    bpy.ops.ed.undo_push(message="a map")
    name = obj.name
    loop(obj)
    bpy.ops.ed.undo_push(message="a loop")
    assert [str(value) for value in obj.values()] != before
    bpy.ops.ed.undo()
    obj = bpy.data.objects[name]
    if make is make_sphere:
        assert sphere.world_of(obj).text() == obj[sphere.STATE] == "0 1 0 0"
    elif make is make_floor:
        mapping = mandelbrot.mapping_of(obj)
        assert mapping.written == mandelbrot.written_as(obj) == mandelbrot.written_as(make_floor(name="Another"))
said("a loop undone")

# ----- found -----

scene = new_file()
obj = make_floor()
assert mandelbrot.floor_object(scene) == obj
for name in ("Another", "Another name"):
    obj.name = name
    assert mandelbrot.floor_object(scene) == obj, "renamed, it's gone"
units = obj[mandelbrot.SCALE]
loop(obj)
assert obj[mandelbrot.SCALE] != units, "renamed, it doesn't loop"
obj.hide_set(True)
assert mandelbrot.floor_object(scene) is None, "hidden, it's there"
obj.hide_set(False)
said("a floor renamed")

bpy.ops.scene.new(type='FULL_COPY')
copied = bpy.context.scene
bpy.context.view_layer.update()
copy = mandelbrot.floor_object(copied)
assert copied != scene and copy is not None and copy != obj, f"the copied scene's floor: {copy}"
units = obj[mandelbrot.SCALE]
loop(copy)
assert obj[mandelbrot.SCALE] == units != copy[mandelbrot.SCALE], "a loop in one scene is the other's too"
said("a floor in a scene copied whole")

with tempfile.TemporaryDirectory() as folder:
    path = os.path.join(folder, "floor.blend")
    bpy.data.libraries.write(path, {obj})
    scene = new_file()
    looks = []
    clock = type("Clock", (), {"perf_counter": staticmethod(lambda: float(len(looks) // 100))})
    held, mandelbrot.time = mandelbrot.time, clock
    assert mandelbrot.floor_object(scene) is None
    with bpy.data.libraries.load(path, link=False) as (_there, here):
        here.objects = ["Another name"]
    scene.collection.objects.link(here.objects[0])
    bpy.context.view_layer.update()
    # (looked for again LOOK_EVERY on, not at each call)
    for _ in range(100):
        assert mandelbrot.floor_object(scene) is None, "every call looks through the scene"
        looks.append(None)
    assert mandelbrot.floor_object(scene) == here.objects[0], "appended, it isn't there"
    mandelbrot.time = held
bpy.data.objects.remove(here.objects[0])
assert mandelbrot.floor_object(scene) is None
said("a floor appended, and deleted")

scenes = [new_file()]
bpy.ops.er.add_to_scene()
bpy.ops.scene.new(type='NEW')
scenes.append(bpy.context.scene)
bpy.ops.er.add_to_scene()
for place, scene in enumerate(scenes):
    bpy.context.window.scene = scene
    scene.drone_rig.drone.location = (3.0 + place, 0.0, 2.0)
    obj = make_floor(name=f"Floor {place}")
    # (a floor's own part of it, without its shaders: no window)
    floor, under = object.__new__(mandelbrot.Floor), []
    floor.last_update = None
    floor.reference = type("Reference", (), {"update": staticmethod(lambda _place, here, *_: under.append(here))})
    floor.update(scene, obj, mandelbrot.mapping_of(obj))
    camera = scene.drone_rig.camera.matrix_world.translation
    assert under == [(camera.x, camera.y)] and abs(camera.x - 3.0 - place) < 0.5, f"scene {place}: {under}, {camera}"
said("a floor in each of two scenes, under its own drone")
print("WHICH MAP PASS")

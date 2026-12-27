"""A map that's hidden or taken out of the view layer is left alone by flights: is each flown past as if it weren't in
the file, with nothing selected or with the map still the active object, as H leaves it? 30 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/hidden_map.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). A sphere,
a tiled cube and the Sierpinski, each dived into before, a globe that says how many meters a unit is, and a Mandelbrot
floor: hidden by the eye, by the screen and by their collection, the real Fly operator's flight (hand_flown.py) is the
same to the bit as in the file without them, with Select Nearest too, the map is where it was, and a click with nothing
but the map ahead takes nothing. With only the map's own object hidden, what's drawn of it still in view, the map is
flown as it is with nothing hidden. And of two spheres in a line, or two Sierpinskis, a click takes the nearer.
Until 25 December 2026 a hidden map pulled the drone back to it every few meters, was clicked (an error, out of the view
layer), and a hidden Mandelbrot floor was drawn; and of two spheres in a line a click took the first in the file.
Prints a HIDDEN MAP line a case, then HIDDEN MAP PASS; an assertion fails otherwise."""
import os
import sys
import tempfile

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hand_flown  # noqa: E402
from hand_flown import module  # noqa: E402

copies, core_flight, flight, mandelbrot, map_objects, parts, sphere, surface = (module(name) for name in (
    "copies", "core_flight", "flight", "mandelbrot", "map_objects", "parts", "sphere", "surface"))
MAPS = os.path.join(os.path.dirname(os.path.abspath(__file__)), *[os.pardir] * 3, "vectors", "maps")
FRAMES = 100
# (all that's to be drawn is, however slow the machine: two flights are alike)
parts.settle.__defaults__ = (60.0, None, False)


def new_file():
    """A drone in an empty scene, but for a collection for the map"""
    bpy.ops.wm.read_homefile(use_factory_startup=True)
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    bpy.ops.er.add_to_scene()
    bpy.context.scene.drone_physics.gravity = 0.0
    maps = bpy.data.collections.new("Maps")
    bpy.context.scene.collection.children.link(maps)
    bpy.context.view_layer.active_layer_collection = bpy.context.view_layer.layer_collection.children["Maps"]


def aim(place, at):
    """The drone put with its camera at place, looking at at"""
    drone, camera = bpy.data.objects["Drone"], bpy.data.objects["Drone_Camera"]
    bpy.context.view_layer.update()
    held = drone.matrix_world.inverted() @ camera.matrix_world
    turn = (Vector(at) - Vector(place)).to_track_quat('-Z', 'Y').to_matrix().to_4x4()
    drone.matrix_world = Matrix.Translation(place) @ turn @ held.inverted()
    bpy.context.view_layer.update()


def make_sphere(**settings):
    obj = bpy.data.objects.new("Sphere", None)
    bpy.data.collections["Maps"].objects.link(obj)
    obj[sphere.PROPERTY] = {"rho": 1.0, "motif": "sierpinski", "auto_resolution": False, **settings}
    obj[sphere.STATE] = "0 1 0 0"
    aim((3.0, 0.4, 0.8), (0.0, 0.0, 0.0))
    return obj


def make_globe():
    return make_sphere(planet="//no such folder")


def make_tiled():
    bpy.ops.mesh.primitive_cube_add()
    aim((0.0, -3.0, 0.4), (0.0, 0.0, 0.0))
    assert bpy.ops.er.tile_object('EXEC_DEFAULT', True, tiles=100) == {'FINISHED'}
    return bpy.context.object


def make_sierpinski():
    obj = bpy.data.objects.new("Sierpinski", None)
    bpy.data.collections["Maps"].objects.link(obj)
    with open(os.path.join(MAPS, "sierpinski.fractal.json")) as file:
        copies.set_map(obj, file.read())
    aim((1.5, -3.0, 2.0), (0.0, 0.0, 0.0))
    return obj


def make_mandelbrot():
    bpy.ops.mesh.primitive_plane_add(size=20000.0)
    floor = bpy.context.object
    mandelbrot.Mapping.write_new(floor, complex(-0.743643887037151, 0.13182590420533), 0.1)
    bpy.context.scene[mandelbrot.SCENE_KEY] = floor.name
    aim((0.0, -3.0, 2.0), (0.0, 0.0, 0.0))
    return floor


def dive(obj):
    """Four loops deep, where the map keeps the drone near its origin (at its top it doesn't), and low over it, looking
    along it. (By a solid fractal, whose origin isn't on it, as far off as it's to be brought back from.)"""
    anchored = flight.anchored_map(obj)
    if anchored is None:
        return
    camera = bpy.data.objects["Drone_Camera"].matrix_world.translation
    anchored.loop(obj, 8.0 ** 4, camera)
    bpy.context.view_layer.update()
    down = Vector(anchored.surface_vector(obj, camera)).normalized()
    low = obj.matrix_world.translation - (1.1 * copies.FAR if anchored is copies else 0.5) * down
    aim(low, low + down.orthogonal())


def state(obj):
    """Where the map is in its own world, and where its object is"""
    kept = (sphere.STATE, surface.STATE, copies.STATE, mandelbrot.CENTER, mandelbrot.ANCHOR, mandelbrot.SCALE)
    return [str(obj.get(name)) for name in kept] + [tuple(obj.matrix_world.translation)]


def by_eye(obj):
    for each in [obj, *obj.children]:
        each.hide_set(True)


def by_screen(obj):
    for each in [obj, *obj.children]:
        each.hide_viewport = True


def by_collection(_obj):
    bpy.context.view_layer.layer_collection.children["Maps"].exclude = True


def its_object_alone(obj):
    obj.hide_set(True)


def select_nothing():
    for each in bpy.context.selected_objects:
        each.select_set(False)
    bpy.context.view_layer.objects.active = None


def flown(make, hide=None, active=False, nearest=False):
    """The camera's path past the map hidden so, or the map gone (hide None); its unit in meters; the map. With Select
    Nearest, if nearest"""
    new_file()
    obj = make()
    dive(obj)
    if hide is None:
        if make is make_tiled:
            map_objects.remove(obj)
            # (what it was made of, which removing it shows again)
            bpy.data.objects["Cube"].hide_set(True)
        else:
            bpy.data.objects.remove(obj)
        obj = None
    else:
        hide(obj)
    select_nothing()
    if active:
        bpy.context.view_layer.objects.active = obj
    bpy.context.view_layer.update()
    bpy.context.scene.control_settings.select_nearest = nearest
    before = state(obj) if obj else None
    hand_flown.fly(FRAMES)
    unit = hand_flown.operator.get_unit_log2()
    path = [tuple(place) for place in hand_flown.shown.values()]
    hand_flown.land()
    return path, unit, before, obj


def click(obj):
    """What a click takes with the map before the drone, as flight.FlightFeatures.click() asks: the active object"""
    scene, camera = bpy.context.scene, bpy.data.objects["Drone_Camera"]
    # (0.5 under the surface of the spheres, whose origin is on it, their center toward -X)
    at = (obj.matrix_world.translation.copy() if obj.visible_get() else Vector()) - Vector((0.5, 0.0, 0.0))
    place = at + Vector((1.5, -3.0, 2.0))
    if copies.is_copies(obj):
        # (all holes: straight at the nearest wall)
        at = place + Vector(copies.surface_vector(obj, place))
    select_nothing()
    aim(place, at)
    mandelbrot.select_floor_if_looking_at_it(scene, camera)
    sphere.select_if_looking_at_it(scene, camera)
    copies.select_if_looking_at_it(scene, camera)
    return bpy.context.view_layer.objects.active


for make in (make_sphere, make_globe, make_tiled, make_sierpinski, make_mandelbrot):
    name = make.__name__[5:]
    for nearest in (False, True):
        alone, unit, _state, _obj = flown(make, nearest=nearest)
        for hide, active in ((by_eye, False), (by_eye, True), (by_screen, False), (by_collection, False)):
            path, its_unit, before, obj = flown(make, hide, active, nearest)
            case = (f"{name}, hidden {hide.__name__}{', the active object' if active else ''}"
                    f"{', with Select Nearest' if nearest else ''}")
            assert path == alone, f"{case}: it ends at {path[-1]}, not {alone[-1]}"
            assert its_unit == unit, f"{case}: its meters are the map's"
            assert state(obj) == before, f"{case}: it has moved"
            assert not map_objects.in_view(obj), f"{case}: what's made of it since is in view"
            assert click(obj) is None, f"{case}: a click takes it"
            assert mandelbrot.floor_object(bpy.context.scene) is None
    print(f"HIDDEN MAP {name}: flown past as if it weren't there")

    new_file()
    obj = make()
    assert click(obj) == (None if make is make_tiled else obj), f"{name}: a click doesn't take it"

# Two spheres in a line, the farther one the first in the file, whatever their scales
for scales in ((1.0, 1.0), (100.0, 0.01), (0.01, 100.0)):
    new_file()
    far, near = make_sphere(), make_sphere()
    far.scale, near.scale = ([scale] * 3 for scale in scales)
    near.location.y = -500.0
    assert sphere.shown_spheres(bpy.context.scene) == [far, near]
    # (each one's center is its radius toward -X from its origin: through both a little under their surface)
    aim((-0.005, -1000.0, 0.0), (-0.005, 0.0, 0.0))
    select_nothing()
    sphere.select_if_looking_at_it(bpy.context.scene, bpy.data.objects["Drone_Camera"])
    clicked = bpy.context.view_layer.objects.active
    assert clicked == near, f"two spheres of scales {scales} in a line: a click takes {clicked}"
# So with two Sierpinskis: the far one farther along the same line, which meets it where it meets the near one
for scales in ((1.0, 1.0), (10.0, 0.1), (0.1, 10.0)):
    new_file()
    far, near = make_sierpinski(), make_sierpinski()
    far.scale, near.scale = ([scale] * 3 for scale in scales)
    bpy.context.view_layer.update()
    place = Vector((1.5, -3.0, 2.0)) * scales[1]
    way = Vector(copies.surface_vector(near, place)).normalized()
    # (where the line starts from the far one, in its own units, is as far from its wall)
    far.location = place + 100.0 * way - Vector((1.5, -3.0, 2.0)) * scales[0]
    aim(place, place + way)
    for there in ([far, near], [far]):
        select_nothing()
        copies.select_if_looking_at_it(bpy.context.scene, bpy.data.objects["Drone_Camera"])
        clicked = bpy.context.view_layer.objects.active
        assert clicked == there[-1], f"two Sierpinskis of scales {scales} in a line: a click takes {clicked}"
        near.hide_set(True)
print("HIDDEN MAP two spheres in a line, and two Sierpinskis: a click takes the nearer")

for make in (make_sierpinski, make_tiled):
    shown, _unit, before, obj = flown(make, lambda _obj: None)
    after = state(obj)
    alone, _unit, _state, _obj = flown(make)
    assert after != before and shown != alone, f"{make.__name__[5:]}: in view, it isn't flown"
path, _unit, _before, obj = flown(make_tiled, its_object_alone)
assert path == shown and state(obj) == after, "with only its axes hidden the tiled map isn't flown as it was"
print("HIDDEN MAP a map whose object alone is hidden: flown")

# Its levels' design isn't in a saved file: drawn as one opens (map_objects.draw_left_out()), it's hidden still
for hide in (by_eye, by_screen, by_collection):
    new_file()
    obj = make_tiled()
    dive(obj)
    hide(obj)
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "hidden.blend")
        bpy.ops.wm.save_as_mainfile(filepath=path)
        bpy.ops.wm.open_mainfile(filepath=path)
    map_objects.draw_left_out()
    obj = bpy.data.objects["Cube Map"]
    levels = [child for child in obj.children if map_objects.DESIGN in child and len(child.data.vertices)]
    assert len(levels) > 4 and not map_objects.in_view(obj), f"{hide.__name__}: {len(levels)} levels"
print("HIDDEN MAP saved and opened: hidden, and whole")
print("HIDDEN MAP PASS")

"""A map the user changed, then built again (tools/map_builds/user_settings.py): is a change to the map itself found
and named, and a change to a setting carried over? 20 s, no window:

    Blender -b --python-exit-code 1 --python tools/checks/rebuilt_map.py

(the add-on installed by tools/install_test.sh <profile>, Blender run with BLENDER_USER_RESOURCES=<profile>). A small
made-up map with a bit of all that maps are made of: a tiled torus, a cube with modifiers, materials, a curve, a light,
a driver, a custom property, a scaling config with its file beside the map.
- One change to the map at a time, saved and opened again: each must be found and named (until 25 December 2026 a build
  only looked at objects' places, materials and visibility, so it silently lost a sculpted mesh or a recolored
  material).
- One setting at a time: found, no change to the map, and in the new build once it's applied there.
- Nothing changed, saved again or flown: no change to the map.
- user_changes() and record_build() as a build script calls them: a build stops at a changed map, at a changed config
  file and at a last build's snapshot that doesn't hold all of the map, with the user's files copied to backups;
  --overwrite-map-changes goes on, and settings are carried over without it.
Prints a REBUILT MAP line a case, then REBUILT MAP PASS or raises."""
import contextlib
import io
import json
import os
import sys
import tempfile
from types import SimpleNamespace

import bpy

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "map_builds"))
import user_settings  # noqa: E402

TIMER = SimpleNamespace(type='TIMER')
CONFIG = "made_up_config"
wrong = []


def judge(what, ok, found=""):
    print(f"REBUILT MAP {'ok' if ok else 'WRONG'}: {what}{'' if ok else f': {found}'}")
    if not ok:
        wrong.append(what)


# --- A build -----------------------------------------------------------------------------------------------------

def material(name):
    made = bpy.data.materials.new(name)
    made.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.8, 0.1, 0.1, 1.0)
    ramp = made.node_tree.nodes.new('ShaderNodeValToRGB')
    ramp.name = "Ramp"
    return made


def grid_nodes():
    """A geometry nodes group with one number to set"""
    tree = bpy.data.node_groups.new("Lift", 'GeometryNodeTree')
    tree.interface.new_socket("Geometry", in_out='INPUT', socket_type='NodeSocketGeometry')
    tree.interface.new_socket("Height", in_out='INPUT', socket_type='NodeSocketFloat')
    tree.interface.new_socket("Geometry", in_out='OUTPUT', socket_type='NodeSocketGeometry')
    start, end = tree.nodes.new('NodeGroupInput'), tree.nodes.new('NodeGroupOutput')
    tree.links.new(start.outputs[0], end.inputs[0])
    return tree


def build(path):
    """The made-up map, saved at path with its config beside it"""
    bpy.ops.wm.read_homefile(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new("World")
    bpy.ops.er.add_to_scene()
    bpy.ops.mesh.primitive_torus_add(major_radius=3)
    bpy.context.object.name = "Ring"
    bpy.context.view_layer.update()
    bpy.ops.er.tile_object('EXEC_DEFAULT', tiles=100)

    bpy.ops.mesh.primitive_cube_add(location=(20.0, 0.0, 0.0))
    block = bpy.context.object
    block.name = "Block"
    block.data.materials.append(material("Red"))
    block.data.color_attributes.new("Col", 'FLOAT_COLOR', 'CORNER')
    block["scaling_config"] = "made up"
    block.modifiers.new("Bevel", 'BEVEL').width = 0.1
    block.modifiers.new("Lift", 'NODES').node_group = grid_nodes()
    bpy.ops.mesh.primitive_uv_sphere_add(location=(30.0, 0.0, 0.0))
    bpy.context.object.name = "Ball"
    bpy.context.object.driver_add("scale", 0).driver.expression = "2 + 1"
    bpy.ops.curve.primitive_bezier_curve_add(location=(40.0, 0.0, 0.0))
    bpy.context.object.name = "Wire"
    bpy.ops.object.light_add(type='POINT', location=(0.0, 0.0, 30.0))
    bpy.context.object.name = "Lamp"

    bpy.ops.wm.save_as_mainfile(filepath=path)
    with open(os.path.join(os.path.dirname(path), CONFIG), "w") as f:
        f.write('{"min_scale": 0.1}\n')
    text = bpy.data.texts.new(CONFIG)
    text.write('{"min_scale": 0.1}\n')
    text.filepath = "//" + CONFIG
    bpy.context.view_layer.update()
    bpy.ops.wm.save_mainfile()


# --- What the user might change ------------------------------------------------------------------------------------

def obj(name):
    return bpy.data.objects[name]


def nodes(name):
    return bpy.data.materials[name].node_tree.nodes


def moved_vertex():
    obj("Block").data.vertices[3].co.z += 0.001


def turned_face():
    obj("Block").data.polygons[0].flip()


def painted_corner():
    obj("Block").data.color_attributes["Col"].data[5].color = (0.0, 1.0, 0.0, 1.0)


def geometry_input():
    inputs = obj("Block").modifiers["Lift"].properties.inputs
    getattr(inputs, next(name for name in inputs.bl_rna.properties.keys() if name != "rna_type"
                         and hasattr(getattr(inputs, name), "value"))).value = 2.5


def new_driver():
    obj("Ball").driver_add("location", 2).driver.expression = "5"


def recolored_ramp():
    nodes("Red")["Ramp"].color_ramp.elements[0].color = (0.0, 0.0, 1.0, 1.0)


def unlinked():
    tree = bpy.data.materials["Red"].node_tree
    tree.links.remove(tree.links[0])


def config_lines():
    bpy.data.texts[CONFIG].write("\n")


def new_object():
    bpy.context.scene.collection.objects.link(bpy.data.objects.new("Mark", None))


def bent_wire():
    obj("Wire").data.splines[0].bezier_points[0].co.y += 0.5


def new_shape_key():
    obj("Ball").shape_key_add(name="Basis")


# (what's done, how, what a line of the build's must hold)
MAP_CHANGES = (
    ("a vertex moved", moved_vertex, "mesh Cube: shape"),
    ("a face turned over", turned_face, "mesh Cube: shape"),
    ("a corner painted", painted_corner, "mesh Cube: shape"),
    ("a map's tile moved", lambda: setattr(obj("Ring").data.vertices[0].co, "x", 9.0), "mesh Torus: shape"),
    ("a curve's point moved", bent_wire, "curve "),
    ("a shape key", new_shape_key, "mesh Sphere: shape"),
    ("an object moved", lambda: setattr(obj("Block"), "location", (1.0, 2.0, 3.0)), "object Block: location[0] 20"),
    ("an object hidden", lambda: setattr(obj("Block"), "hide_render", True), "object Block: hide_render"),
    ("an object renamed", lambda: setattr(obj("Block"), "name", "Brick"), "added: object Brick"),
    ("an object deleted", lambda: bpy.data.objects.remove(obj("Block")), "removed: object Block"),
    ("an object added", new_object, "added: object Mark"),
    ("a modifier's setting", lambda: setattr(obj("Block").modifiers["Bevel"], "width", 0.2), '["Bevel"].width'),
    ("a modifier taken off", lambda: obj("Block").modifiers.remove(obj("Block").modifiers["Bevel"]),
     '["Bevel"] removed'),
    ("a geometry nodes input", geometry_input, '["Lift"].properties.inputs'),
    ("a constraint", lambda: obj("Block").constraints.new('COPY_LOCATION'), "constraints"),
    ("a driver's sum", lambda: setattr(obj("Ball").animation_data.drivers[0].driver, "expression", "4"),
     "driver scale[0]"),
    ("a driver added", new_driver, "driver location[2]"),
    ("a custom property", lambda: obj("Block").__setitem__("scaling_config", "another"), '["scaling_config"]'),
    ("a light's power", lambda: setattr(obj("Lamp").data, "energy", 77.0), "light Point: energy"),
    ("a material's color", lambda: nodes("Red")["Principled BSDF"].inputs["Base Color"].__setattr__(
        "default_value", (0.0, 0.0, 1.0, 1.0)), "nodes of the material Red"),
    ("a color ramp", recolored_ramp, "nodes of the material Red"),
    ("a node's link", unlinked, "nodes of the material Red: links"),
    ("a material's viewport color", lambda: setattr(bpy.data.materials["Red"], "diffuse_color", (0, 1, 0, 1)),
     "material Red: diffuse_color"),
    ("a config's lines", config_lines, f"text {CONFIG}"),
    ("a text added", lambda: bpy.data.texts.new("notes").write("mine"), "added: text notes"),
)


def scene_group(group, name, value):
    return lambda: setattr(getattr(bpy.context.scene, group), name, value)


SETTINGS = (
    ("the add-on's", scene_group("control_settings", "auto_scale", True)),
    ("the drone's weight", scene_group("drone_physics", "mass", 2.5)),
    ("a stick's axis", scene_group("control_axes", "throttle", "5")),
    ("the drone camera's lens", lambda: setattr(obj("Drone_Camera").data, "lens", 31.0)),
    ("the world's color", lambda: setattr(bpy.context.scene.world, "color", (0.1, 0.2, 0.3))),
    ("the exposure", lambda: setattr(bpy.context.scene.view_settings, "exposure", 0.5)),
    ("the sky's color", lambda: [setattr(space.shading, name, value) for _key, space in user_settings.views()
                                 for name, value in (("background_type", 'VIEWPORT'),
                                                     ("background_color", (0.3, 0.2, 0.1)))]),
)


def nothing():
    pass


def fly():
    """A few seconds flown by the real Fly operator with a made-up controller, the tiled torus in reach"""
    module = {name: next(found for key, found in sys.modules.items() if key.endswith("eternal_return." + name))
              for name in ("controls", "flight", "gamepad")}
    controls, flight, gamepad = module["controls"], module["flight"], module["gamepad"]
    flown = []

    def sticks(_controller):
        axes, mapped = [0.0] * 16, bpy.context.scene.control_axes
        axes[int(mapped.throttle)], axes[int(mapped.pitch)] = 0.8, 0.3
        return axes

    def start_flight(operator, context, controller, start=flight.FlightFeatures.start_flight):
        flown.append(operator)
        start(operator, context, controller)

    with contextlib.ExitStack() as after:
        for owner, name, stand_in in ((controls, "get_controller", lambda report: object()),
                                      (controls, "close_controller", lambda controller: None),
                                      (controls, "quit_sdl", lambda: None), (controls, "read_axes", sticks),
                                      (gamepad, "open_gamepad", lambda controller: None),
                                      (flight.FlightFeatures, "start_flight", start_flight)):
            after.callback(setattr, owner, name, getattr(owner, name))
            setattr(owner, name, stand_in)
        start = obj("Drone").location.copy()
        assert bpy.ops.er.fly() == {'RUNNING_MODAL'}
        for _ in range(300):
            flown[0].modal(bpy.context, TIMER)
            bpy.context.scene.frame_set(bpy.context.scene.frame_current + 1)
        assert bpy.ops.er.fly() == {'CANCELLED'}
        flown[0].modal(bpy.context, TIMER)
        assert (obj("Drone").location - start).length > 1.0, "the drone didn't fly"


# --- The cases -----------------------------------------------------------------------------------------------------

def held():
    """The open file's snapshot, as it's read back from a build's JSON"""
    return json.loads(json.dumps(user_settings.snapshot()))


def changed(path, change):
    """The snapshot of the map after a change, saved elsewhere in its folder and opened again"""
    bpy.ops.wm.open_mainfile(filepath=path)
    change()
    copy = os.path.join(os.path.dirname(path), "changed.blend")
    bpy.ops.wm.save_as_mainfile(filepath=copy)
    bpy.ops.wm.open_mainfile(filepath=copy)
    return held()


def single_changes(path):
    bpy.ops.wm.open_mainfile(filepath=path)
    before = held()
    for what, change in (("saved again", nothing), ("flown", fly)):
        lines = user_settings.map_differences(before["map"], changed(path, change)["map"])
        judge(f"{what}: the map's the same", not lines, lines)
    for what, change, line in MAP_CHANGES:
        lines = user_settings.map_differences(before["map"], changed(path, change)["map"])
        judge(f"{what}: found", any(line in found for found in lines), lines)
    for what, change in SETTINGS:
        after = changed(path, change)
        lines = user_settings.map_differences(before["map"], after["map"])
        found = user_settings.differences(before["settings"], after["settings"])
        bpy.ops.wm.open_mainfile(filepath=path)
        user_settings.apply_settings(found)
        judge(f"{what}: no change to the map, carried over",
              found and not lines and held()["settings"] == after["settings"], (lines, found))


def rebuild(path, **allowed):
    """What a build script asks before it builds path again: (the settings to carry over, None), or (None, why it
    stopped)"""
    with contextlib.redirect_stdout(io.StringIO()):
        try:
            return user_settings.user_changes(path, **allowed), None
        except RuntimeError as error:
            return None, str(error)


def saved_with(path, change):
    """The user's change to the map, saved over it a moment after its build"""
    bpy.ops.wm.open_mainfile(filepath=path)
    change()
    bpy.ops.wm.save_mainfile()
    os.utime(path, (os.path.getmtime(path) + 5,) * 2)


def whole_builds(path):
    """The same as a build script asks it, each time with the map in a Blender of its own"""
    folder, config = os.path.dirname(path), os.path.join(os.path.dirname(path), CONFIG)
    judge("no map there: nothing to keep", rebuild(os.path.join(folder, "none.blend")) == ({}, None))
    user_settings.record_build(path)
    judge("as it was built: nothing to keep, no backup",
          rebuild(path) == ({}, None) and not os.path.exists(os.path.join(folder, "backups")))

    with open(config, "a") as f:
        f.write("\n")
    kept, why = rebuild(path)
    judge("a config's file changed: stopped, and names it", why is not None and f"the file {CONFIG}" in why, why)
    backups = os.listdir(os.path.join(folder, "backups"))
    judge("the map and its config backed up", sorted(name.endswith(CONFIG) for name in backups) == [False, True],
          backups)

    build(path)
    user_settings.record_build(path)
    saved_with(path, scene_group("drone_physics", "mass", 2.5))
    kept, why = rebuild(path)
    judge("a setting changed: carried over, and no other", kept is not None and [
        (section, name, new) for section, values in kept.items() for name, (_old, new) in values.items()] == [
        ("scene|Scene|drone_physics", "mass", 2.5)], (kept, why))

    saved_with(path, moved_vertex)
    kept, why = rebuild(path)
    judge("a vertex moved: stopped, and names it", why is not None and "mesh Cube: shape" in why, why)
    kept, why = rebuild(path, allow_map_changes=True)
    judge("a vertex moved, --overwrite-map-changes: goes on, the settings carried over", why is None and kept, why)

    state = user_settings.state_path(path)
    with open(state) as f:
        built = json.load(f)
    # As a build before 25 December 2026 left it
    old = {"saved": built["saved"], "extra": {}, "settings": built["settings"], "objects": {}}
    with open(state, "w") as f:
        json.dump(old, f)
    kept, why = rebuild(path)
    judge("an old build's snapshot: stopped", why is not None and "holds all of the map" in why, why)
    kept, why = rebuild(path, allow_map_changes=True)
    judge("an old build's snapshot, --overwrite-map-changes: the settings carried over", why is None and kept, why)
    os.remove(state)
    kept, why = rebuild(path)
    judge("no snapshot: stopped", why is not None, kept)


def main():
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(os.path.realpath(folder), "map.blend")
        build(path)
        single_changes(path)
        os.remove(os.path.join(os.path.dirname(path), "changed.blend"))
        whole_builds(path)
    if wrong:
        raise SystemExit(f"REBUILT MAP FAIL: {len(wrong)}")
    print("REBUILT MAP PASS")


main()

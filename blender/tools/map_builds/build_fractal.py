"""Build a solid fractal's map for the add-on, from eternal_return.blend: the Sierpinski tetrahedron (--shape
sierpinski) or the Cantor cubes, the gem galaxy until 23 December 2026 (--shape gems: the files made before keep the old
name).

Usage:
    Blender -b eternal_return.blend --python build_fractal.py -- <output.blend> --shape sierpinski|gems
        [--seed N | --reseed] [--overwrite-map-changes]

Auto scale measures, in all three axes, the distance to the fractal itself: the closest point of its walls. Fly at any
face, edge or gap and you shrink into it forever; fly out into open space and you grow. Loops happen wherever you are,
and there's no biggest piece: the engine makes up what a piece is part of on the way out.

- Sierpinski tetrahedron: every tetrahedron is 4 half-size ones on its corners, with an octahedral chamber between them,
  whose 4 triangular windows open into the chambers around it. Its lattice is a cube's: the 4 kept cells of every
  2 x 2 x 2 are the alternate corners, each holding the tetrahedron on its cube's alternate corners.
- Cantor cubes: every cube is 8 cubes a third its size on its corners.

Each face is colored by which way it faces, the same at every size, so every wall of the fractal is one color and loops
don't change it. Which corner of its parent a piece is shades it, a little. With the fog (Earth's air, the template's),
things fade into the blue far away.

The map's object (Sierpinski / Gems, an empty at the world's origin, where the drone starts) holds the map as the game's
map files have it, where its origin is in it (the add-on's copies.py, which draws and flies it), and the scaling config.
It's drawn in the 3D views alone, not in a final render: there are no pictures of a build (iteration_log.py).
"""
import bpy
import colorsys
import importlib
import json
import os
import random
import sys
from fractions import Fraction

import numpy as np
from mathutils import Vector

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUTPUT_PATH = os.path.abspath(ARGS[0])
OUTPUT_DIR = os.path.dirname(OUTPUT_PATH)
MAP_NAME = os.path.splitext(os.path.basename(OUTPUT_PATH))[0]
SHAPE = ARGS[ARGS.index("--shape") + 1]
HERE = os.path.dirname(os.path.realpath(__file__))     # tools/map_builds, through a link to this script too
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path[:0] = [HERE, os.path.join(REPO, "tools")]

# The drone camera's clip at scale 1, the add-on's: the user's Default Clip Start (0.5 m since 2026-10-29) and 100,000
# times that
CLIP_START = 0.5
CLIP_END = 100000 * CLIP_START
# Each config's scale range is a little wider than its loop factor, so a loop doesn't land right on the other end and
# bounce straight back (see build_point_line_plane.py)
LOOP_MARGIN = 0.98

# KEPT: the cells of the lattice's factor x factor x factor that hold a copy. FACE_HUES: each face's hue, in the
# engine's order (crates/engine/src/copies/cells.rs, Shape::plane()). CORNER_VALUES: each kept cell's shade, linear.
# LEVELS: the piece the start is told in is FACTOR ** LEVELS m across, some 40,000 km: past all that's ever in sight.
if SHAPE == "sierpinski":
    NAME, WHOLE = "Sierpinski", "tetra"
    FACTOR, LEVELS = 2, 26
    KEPT = [(0, 0, 0), (1, 1, 0), (1, 0, 1), (0, 1, 1)]
    # (each opposite its corner: magenta, violet, cyan, gold)
    FACE_HUES = (0.92, 0.74, 0.52, 0.12)
    CORNER_VALUES = (1.0, 0.82, 0.92, 0.74)
elif SHAPE == "gems":
    NAME, WHOLE = "Gems", "cube"
    FACTOR, LEVELS = 3, 16
    KEPT = [(x, y, z) for x in (0, 2) for y in (0, 2) for z in (0, 2)]
    # (-x violet, +x magenta, -y orange, +y gold, -z blue, +z cyan)
    FACE_HUES = (0.74, 0.92, 0.05, 0.12, 0.62, 0.52)
    CORNER_VALUES = (1.0, 0.84, 0.92, 0.76, 0.96, 0.8, 0.88, 0.72)
else:
    raise SystemExit(f"--shape sierpinski or gems, not {SHAPE}")

START_DISTANCE = 8.0            # at scale 1, from the nearest wall: auto scale then keeps the drone 3.9 to 8 away
START_WITHIN = 500.0            # m, along each axis, from the wall the start is looked for around
PIXEL = 1.0e-3                  # radians: how fine the fractal is seen as the way to look is picked


# --- The map ------------------------------------------------------------------------------------------------------

def srgb(c):
    return 12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055


def map_text(rng, seed):
    """The map as a map file has it (spec/maps-and-hosts.md, .copies.json), a map unit a meter and its origin on a wall
    picked at random"""
    place = lambda digit: (Fraction(digit) + Fraction(1, 2)) / FACTOR - Fraction(1, 2)
    copies = [{"id": "".join(map(str, digits)), "kind": "cell", "position": [float(place(d)) for d in digits],
               "turn": [1.0, 0.0, 0.0, 0.0], "scale": 1.0 / FACTOR, "color": [srgb(value)] * 3}
              for digits, value in zip(KEPT, CORNER_VALUES)]
    colors = [list(colorsys.hsv_to_rgb(hue, 0.85, 1.0)) for hue in FACE_HUES]
    cell = {"whole": {"shape": WHOLE, "colors": colors}, "copies": copies}
    # A corner of the piece a meter across that these kept cells lead to
    digits = [rng.choice(KEPT) for _ in range(LEVELS)]
    corner = [sum(Fraction(d[axis], FACTOR ** (k + 1)) for k, d in enumerate(digits)) - Fraction(1, 2)
              for axis in range(3)]
    center = [f"{'-' if c < 0 else ''}0.{round(abs(c) * 10 ** 40):040d}" for c in corner]
    return json.dumps({"format": 1, "kind": "copies", "name": NAME, "unit": 1.0 / FACTOR ** LEVELS, "center": center,
                       "rules": {"kinds": {"cell": cell}, "home": "cell", "endless": True, "seed": seed % 2 ** 31}})


def endless_seed():
    """--seed N, or the last build's (from its snapshot) unless --reseed, or a new one"""
    if "--seed" in ARGS:
        return int(ARGS[ARGS.index("--seed") + 1])
    if "--reseed" not in ARGS:
        import user_settings
        seed = user_settings.build_record(OUTPUT_PATH).get("endless_seed")
        if seed is not None:
            return seed
    return random.randrange(2 ** 32)


def endless_start(world, state, rng):
    """A start: the state with the map's origin at a spot START_DISTANCE from the nearest wall, and the way to look from
    there, a random one that meets a wall between 30 and 300 of those away"""
    for _ in range(2000):
        spot = np.array([rng.uniform(-START_WITHIN, START_WITHIN) for _axis in range(3)])
        distance, way = world.measure(state, spot, 1.0e-3) or (0.0, None)
        if not 0.7 * START_DISTANCE <= distance <= 1.5 * START_DISTANCE:
            continue
        # From there along the way out from the nearest wall, until that's START_DISTANCE
        for _try in range(40):
            if abs(distance - START_DISTANCE) < 0.05:
                break
            spot = spot + (distance - START_DISTANCE) * np.array(way)
            distance, way = world.measure(state, spot, 1.0e-3)
        else:
            continue
        for _look in range(200):
            look = np.array([rng.gauss(0, 1) for _axis in range(3)])
            look /= np.linalg.norm(look)
            if (world.seen(state, spot, look, PIXEL, 300 * START_DISTANCE) or 0.0) > 30 * START_DISTANCE:
                return world.moved(state, spot), look
    raise RuntimeError("no start found")


# --- Configs, scene -----------------------------------------------------------------------------------------------

def json_number(value):
    value = float(value)
    return f"{value:.6f}" if 0 < abs(value) < 0.001 else repr(value)


def config_json(loop=False, loop_factor=10.0, auto_scale=False, auto_scale_mesh=False, min_scale=0.000001,
                max_scale=33000000.0):
    """A full scaling config, laid out like eternal_return/default_config.json, with wrap off and auto scale on all
    three axes"""
    b = lambda value: "true" if value else "false"
    return f"""{{
    "loop": {b(loop)},
    "loop_factor": {json_number(loop_factor)},

    "wrap": false,
    "wrap_config": {{
        "wrap_split_axes": false,
        "wrap_range": [-10.0, 10.0],

        "wrap_split_axes_x": true,
        "wrap_range_x": [-10.0, 10.0],

        "wrap_split_axes_y": true,
        "wrap_range_y": [-10.0, 10.0],

        "wrap_split_axes_z": true,
        "wrap_range_z": [-10.0, 10.0],

        "wrap_rotation": [0.0, 0.0, 0.0],
        "wrap_pivot": null
    }},

    "auto_scale": {b(auto_scale)},
    "auto_scale_config": {{
        "auto_scale_mesh": {b(auto_scale_mesh)},
        "auto_scale_split_axes": false,

        "auto_scale_x": true,
        "auto_scale_y": true,
        "auto_scale_z": true,

        "auto_scale_rotation": [0.0, 0.0, 0.0]
    }},

    "min_scale": {json_number(min_scale)},
    "max_scale": {json_number(max_scale)}
}}
"""


CONFIG_NAME = f"{SHAPE}_config"
CONFIGS = {
    # Text name: (file name, config)
    # Free flight: nothing selected, so only the scale limits matter
    "default_config": (f"default_config_{MAP_NAME}", config_json()),
    # Auto scale by the distance to the fractal's shapes (mesh mode, all three axes), and loop by one level whenever
    # the drone leaves the 1/factor to 1 band. No wrap: the add-on keeps the drone near the map's origin itself.
    CONFIG_NAME: (CONFIG_NAME, config_json(loop=True, loop_factor=FACTOR, auto_scale=True, auto_scale_mesh=True,
                                           min_scale=LOOP_MARGIN / FACTOR, max_scale=1.0)),
}


def write_configs():
    texts = {}
    for name, (file_name, content) in CONFIGS.items():
        with open(os.path.join(OUTPUT_DIR, file_name), "w") as f:
            f.write(content)
        text = bpy.data.texts.get(name) or bpy.data.texts.new(name)
        text.clear()
        text.write(content)
        texts[name] = text
    return texts


def aim_drone(location, target, scale=1.0):
    """Put the Drone so Drone_Camera is at location, looking at target with world Z up, at scale"""
    drone = bpy.data.objects["Drone"]
    camera = bpy.data.objects["Drone_Camera"]
    camera_in_drone = (camera.matrix_parent_inverse @ camera.matrix_basis).to_3x3().normalized()
    rotation = (Vector(target) - Vector(location)).to_track_quat('-Z', 'Y').to_matrix()
    drone.rotation_euler = (rotation @ camera_in_drone.inverted()).to_euler('XYZ')
    drone.scale = (scale, scale, scale)
    camera.data.clip_start, camera.data.clip_end = CLIP_START * scale, CLIP_END * scale
    bpy.context.view_layer.update()
    drone.location += Vector(location) - camera.matrix_world.translation
    bpy.context.view_layer.update()
    return camera


def set_viewport_shading():
    """Solid mode colored by the "Col" attribute (for meshes added to the map), in every 3D view and for Workbench
    renders, lit by the map's sun (tools/solid_sun.py), or a MatCap without one, then Rendered mode in the views for
    the fog. No outline around the selected object. The sky and world colors stay the template's, the user's."""
    shadings = [scene.display.shading for scene in bpy.data.scenes]
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == 'VIEW_3D':
                shadings.append(area.spaces[0].shading)
                area.spaces[0].overlay.show_outline_selected = False
    for shading in shadings:
        shading.type = 'SOLID'
        shading.light = 'MATCAP'
        shading.studio_light = 'basic_bright.exr'
        shading.color_type = 'VERTEX'
        shading.show_cavity = True
        shading.cavity_type = 'SCREEN'
        shading.show_object_outline = False
    import solid_sun
    if solid_sun.sun_object(bpy.context.scene):
        # Lit from the map's sun, fixed in the world, rather than by the MatCap, which turns with the view
        solid_sun.apply(bpy.context.scene)
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == 'VIEW_3D':
                area.spaces[0].shading.type = 'RENDERED'


def main():
    scene = bpy.context.scene
    import fog_look
    import user_settings
    # What the user changed in the map since the last build: settings are applied to the new one, changes to the map
    # stop the build (unless --overwrite-map-changes)
    kept = user_settings.user_changes(OUTPUT_PATH, allow_map_changes="--overwrite-map-changes" in ARGS)
    # (the add-on's working copy, beside the installed add-on)
    sys.path.insert(0, REPO)
    copies = importlib.import_module("eternal_return.copies")

    for name in ("TwistedTorus.002",):
        if name in bpy.data.objects:
            bpy.data.objects.remove(bpy.data.objects[name])
    for name in ("loop_config", "plane_config", "floor_config"):
        if name in bpy.data.texts:
            bpy.data.texts.remove(bpy.data.texts[name])

    texts = write_configs()
    fog_look.ensure_fog_look(scene, [], earth=True)
    collection = bpy.data.collections.new(NAME)
    scene.collection.children.link(collection)
    empty = bpy.data.objects.new(NAME, None)
    empty.empty_display_size = 0.0
    collection.objects.link(empty)
    empty["scaling_config"] = texts[CONFIG_NAME]

    for text in bpy.data.texts:
        if text.filepath.startswith("//"):
            text.filepath = bpy.path.abspath(text.filepath)

    set_viewport_shading()
    # The sky with its sun in both modes (tools/sky.py), after the fog, whose sky light it takes over
    import sky
    if sky.sun_object(scene):
        print(sky.apply(scene))
    scene.render.engine = 'BLENDER_EEVEE'
    scene.eevee.use_shadows = False
    scene.eevee.use_raytracing = False
    scene.eevee.taa_samples = 4
    scene.control_settings.default_clip_start = CLIP_START

    seed = endless_seed()
    rng = random.Random(seed)
    copies.set_map(empty, map_text(rng, seed))
    empty[copies.STATE], look = endless_start(copies.map_of(empty), empty[copies.STATE], rng)
    aim_drone((0.0, 0.0, 0.0), look)

    for line in user_settings.apply_settings(kept):
        print("KEPT the user's", line)
    bpy.context.view_layer.update()
    bpy.ops.wm.save_as_mainfile(filepath=OUTPUT_PATH)
    for name, text in texts.items():
        text.filepath = "//" + CONFIGS[name][0]
    bpy.ops.wm.save_mainfile()
    user_settings.record_build(OUTPUT_PATH, extra={"endless_seed": seed})
    print(f"ENDLESS seed {seed}: the drone starts at the map's origin, {START_DISTANCE:g} m from the nearest wall")
    print("SAVED", OUTPUT_PATH)


if __name__ == "__main__":
    main()
